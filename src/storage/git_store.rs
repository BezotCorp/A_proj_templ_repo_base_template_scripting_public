use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::constants::{
    GIT_ALLOWED_PROTOCOLS, GIT_AUTHOR_EMAIL, GIT_AUTHOR_NAME, GIT_COMMAND, GIT_FILE_MODE,
    GIT_REMOTE_NAME, GIT_SCRUBBED_ENV,
};
use crate::storage::BranchName;
use crate::storage::{GitRemote, PublishOutcome, Snapshot};

static STORE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Access to one branch of a remote repository through a private, temporary bare
/// repository. The user's working tree, index, branches and refs are never touched.
pub(crate) struct GitStore {
    git_dir: PathBuf,
    remote: GitRemote,
}

impl GitStore {
    pub(crate) fn open(remote: GitRemote) -> Result<Self, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let git_dir = env::temp_dir().join(format!(
            "automation-store-{}-{nanos}-{}",
            std::process::id(),
            STORE_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        Self::create_private_dir(&git_dir).map_err(|error| {
            format!(
                "Failed to create temporary store {}: {error}",
                git_dir.display()
            )
        })?;

        let store = Self { git_dir, remote };
        store.git(&["init", "--bare", "--quiet"], &[], None)?;
        store.git(
            &["remote", "add", GIT_REMOTE_NAME, store.remote.url()],
            &[],
            None,
        )?;
        Ok(store)
    }

    /// Fetch `branch` once and read every requested file from that single revision.
    ///
    /// A missing branch yields a snapshot without revision; a missing file yields no entry.
    /// Any Git failure is an error.
    pub(crate) fn snapshot(&self, branch: &str, paths: &[&str]) -> Result<Snapshot, String> {
        Self::check_branch(branch)?;
        let Some(revision) = self.fetch_branch(branch)? else {
            return Ok(Snapshot::new(None, BTreeMap::new()));
        };

        let mut files = BTreeMap::new();
        for path in paths {
            let listing = self.git(&["ls-tree", &revision, "--", path], &[], None)?;
            if listing.stdout.is_empty() {
                continue;
            }

            let object = format!("{revision}:{path}");
            let blob = self.git(&["cat-file", "blob", &object], &[], None)?;
            let content = String::from_utf8(blob.stdout)
                .map_err(|error| format!("{object} is not valid UTF-8: {error}"))?;
            files.insert((*path).to_string(), content);
        }

        Ok(Snapshot::new(Some(revision), files))
    }

    /// Commit `files` on top of `base` (all other files of `base` are preserved) and push
    /// the result as a fast-forward. Never forces.
    pub(crate) fn publish(
        &self,
        branch: &str,
        base: Option<&str>,
        files: &BTreeMap<String, String>,
        message: &str,
    ) -> Result<PublishOutcome, String> {
        Self::check_branch(branch)?;
        // The base commit must exist locally to be used as a parent. Fetching also tells
        // right away whether the branch moved since `base` was read.
        if self.fetch_branch(branch)?.as_deref() != base {
            return Ok(PublishOutcome::Conflict);
        }

        let index = self.git_dir.join("publish.index");
        let index_env = [("GIT_INDEX_FILE", index.to_string_lossy().into_owned())];
        let _ = fs::remove_file(&index);

        if let Some(base) = base {
            self.git(&["read-tree", base], &index_env, None)?;
        }

        for (path, content) in files {
            let blob = self.git(
                &["hash-object", "-w", "--stdin"],
                &[],
                Some(content.as_bytes()),
            )?;
            let oid = Self::text(&blob)?;
            let entry = format!("{GIT_FILE_MODE},{oid},{path}");
            self.git(
                &["update-index", "--add", "--cacheinfo", &entry],
                &index_env,
                None,
            )?;
        }

        let tree = Self::text(&self.git(&["write-tree"], &index_env, None)?)?;
        let _ = fs::remove_file(&index);

        if let Some(base) = base {
            let base_tree =
                Self::text(&self.git(&["rev-parse", &format!("{base}^{{tree}}")], &[], None)?)?;
            if base_tree == tree {
                return Ok(PublishOutcome::Unchanged);
            }
        }

        let mut commit_args = vec![
            "-c",
            "commit.gpgsign=false",
            "commit-tree",
            &tree,
            "-m",
            message,
        ];
        if let Some(base) = base {
            commit_args.extend(["-p", base]);
        }
        let identity = [
            ("GIT_AUTHOR_NAME", GIT_AUTHOR_NAME.to_string()),
            ("GIT_AUTHOR_EMAIL", GIT_AUTHOR_EMAIL.to_string()),
            ("GIT_COMMITTER_NAME", GIT_AUTHOR_NAME.to_string()),
            ("GIT_COMMITTER_EMAIL", GIT_AUTHOR_EMAIL.to_string()),
        ];
        let commit = Self::text(&self.git(&commit_args, &identity, None)?)?;

        let refspec = format!("{commit}:refs/heads/{branch}");
        let push = self.run(&["push", "--quiet", GIT_REMOTE_NAME, &refspec], &[], None)?;
        if push.status.success() {
            return Ok(PublishOutcome::Published(commit));
        }

        // Distinguish a concurrent update from any other failure: only the former is
        // recoverable by re-reading the branch.
        let remote_tip = self.remote_tip(branch)?;
        if remote_tip.as_deref() != base {
            return Ok(PublishOutcome::Conflict);
        }

        Err(format!(
            "git push to {} failed: {}",
            self.remote.url(),
            String::from_utf8_lossy(&push.stderr).trim()
        ))
    }

    /// A branch name goes into refspecs: refuse anything Git itself would not accept as a
    /// plain branch name, and anything that could be read as an option.
    fn check_branch(branch: &str) -> Result<(), String> {
        BranchName::validate(branch)
    }

    /// Only the current user may enter the store: it holds fetched data and the index.
    fn create_private_dir(path: &Path) -> std::io::Result<()> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(path)
    }

    /// Return the commits reachable from head but not from base.
    ///
    /// Both revisions are immutable object identifiers supplied by the forge.
    /// No working tree, branch checkout or local repository is involved.
    pub(crate) fn commit_range(&self, base: &str, head: &str) -> Result<Vec<String>, String> {
        Self::check_commit_id(base)?;
        Self::check_commit_id(head)?;

        if base.len() != head.len() {
            return Err("Inconsistent Git object identifier lengths.".to_string());
        }

        if base == head {
            return Ok(Vec::new());
        }

        self.fetch_history(&[base, head])?;

        let range = format!("{base}..{head}");

        let output = self.git(
            &["rev-list", "--topo-order", "--reverse", &range, "--"],
            &[],
            None,
        )?;

        let listing = Self::text(&output)?;

        listing
            .lines()
            .map(|sha| {
                Self::check_commit_id(sha)?;
                Ok(sha.to_string())
            })
            .collect()
    }

    /// Fetch and verify the immutable branch revisions required for pull
    /// request analysis.
    ///
    /// The repository is the private temporary bare store owned by this
    /// automation run. No developer worktree or Actions checkout is consulted.
    pub(crate) fn prepare_analysis(&self, branches: &[(&str, &str)]) -> Result<(), String> {
        if branches.is_empty() {
            return Err("Missing pull request branches for Git analysis.".to_string());
        }

        for (index, (branch, expected)) in branches.iter().enumerate() {
            Self::check_branch(branch)?;
            Self::check_commit_id(expected)?;

            let current = self
                .remote_tip(branch)?
                .ok_or_else(|| format!("Forge branch '{branch}' no longer exists."))?;

            if current != *expected {
                return Err(format!(
                    "Forge branch '{branch}' changed during pull request analysis."
                ));
            }

            let local_ref = format!("refs/automation-analysis/{index}");
            let refspec = format!("+refs/heads/{branch}:{local_ref}");

            self.git(
                &[
                    "fetch",
                    "--quiet",
                    "--no-tags",
                    "--no-write-fetch-head",
                    GIT_REMOTE_NAME,
                    &refspec,
                ],
                &[],
                None,
            )?;

            let fetched = Self::text(&self.git(&["rev-parse", &local_ref], &[], None)?)?;

            if fetched != *expected {
                return Err(format!(
                    "Fetched forge branch '{branch}' does not match its expected revision."
                ));
            }
        }

        Ok(())
    }

    /// Return the paths changed by one immutable commit fetched from the forge.
    pub(crate) fn commit_changed_files(&self, sha: &str) -> Result<Vec<String>, String> {
        Self::check_commit_id(sha)?;

        let output = self.git(
            &[
                "diff-tree",
                "--root",
                "--no-commit-id",
                "--name-only",
                "--no-renames",
                "-r",
                "-z",
                sha,
                "--",
            ],
            &[],
            None,
        )?;

        Self::parse_paths(&output.stdout)
    }

    /// Return Git numstat output for the pull request range.
    pub(crate) fn pull_request_numstat(&self, base: &str, head: &str) -> Result<Vec<u8>, String> {
        Self::check_commit_id(base)?;
        Self::check_commit_id(head)?;

        if base.len() != head.len() {
            return Err("Inconsistent Git object identifier lengths.".to_string());
        }

        if base == head {
            return Ok(Vec::new());
        }

        let range = format!("{base}...{head}");

        let output = self.git(
            &[
                "diff",
                "--numstat",
                "-z",
                "--find-renames",
                "--no-ext-diff",
                "--no-textconv",
                &range,
                "--",
            ],
            &[],
            None,
        )?;

        Ok(output.stdout)
    }

    pub(crate) fn pull_request_merge_base(&self, base: &str, head: &str) -> Result<String, String> {
        Self::check_commit_id(base)?;
        Self::check_commit_id(head)?;

        if base.len() != head.len() {
            return Err("Inconsistent Git object identifier lengths.".to_string());
        }

        if base == head {
            return Ok(base.to_string());
        }

        let output = self.git(&["merge-base", "--all", base, head], &[], None)?;

        let content = Self::text(&output)?;
        let mut candidates = content.lines().filter(|line| !line.is_empty());

        let ancestor = candidates
            .next()
            .ok_or_else(|| "No common Git ancestor found.".to_string())?;

        if candidates.next().is_some() {
            return Err(
                "Multiple Git merge bases prevent reliable component attribution.".to_string(),
            );
        }

        Self::check_commit_id(ancestor)?;

        if ancestor.len() != base.len() {
            return Err("Inconsistent Git merge base identifier length.".to_string());
        }

        Ok(ancestor.to_string())
    }

    pub(crate) fn deleted_paths(
        &self,
        ancestor: &str,
        head: &str,
    ) -> Result<std::collections::BTreeSet<String>, String> {
        Self::check_commit_id(ancestor)?;
        Self::check_commit_id(head)?;

        if ancestor.len() != head.len() {
            return Err("Inconsistent Git object identifier lengths.".to_string());
        }

        if ancestor == head {
            return Ok(std::collections::BTreeSet::new());
        }

        let output = self.git(
            &[
                "diff",
                "--name-only",
                "--diff-filter=D",
                "--find-renames",
                "--no-ext-diff",
                "--no-textconv",
                "-z",
                ancestor,
                head,
                "--",
            ],
            &[],
            None,
        )?;

        Ok(Self::parse_paths(&output.stdout)?.into_iter().collect())
    }

    pub(crate) fn manifest(
        &self,
        revision: &str,
        manifest_path: &str,
    ) -> Result<Option<String>, String> {
        Self::check_commit_id(revision)?;

        if manifest_path.starts_with('/')
            || manifest_path.contains(['\n', '\r', '\0'])
            || manifest_path
                .split('/')
                .any(|part| matches!(part, "." | ".." | ""))
            || !matches!(
                manifest_path.rsplit('/').next(),
                Some("Cargo.toml" | "package.json")
            )
        {
            return Err("Invalid manifest path.".to_string());
        }

        let listing = self.git(&["ls-tree", revision, "--", manifest_path], &[], None)?;

        if listing.stdout.is_empty() {
            return Ok(None);
        }

        let object = format!("{revision}:{manifest_path}");
        let blob = self.git(&["cat-file", "blob", &object], &[], None)?;

        String::from_utf8(blob.stdout)
            .map(Some)
            .map_err(|error| format!("{object} is not valid UTF-8: {error}"))
    }

    fn parse_paths(bytes: &[u8]) -> Result<Vec<String>, String> {
        bytes
            .split(|byte| *byte == 0)
            .filter(|value| !value.is_empty())
            .map(|value| {
                String::from_utf8(value.to_vec())
                    .map_err(|error| format!("Invalid Git path encoding: {error}"))
            })
            .collect()
    }

    fn fetch_history(&self, revisions: &[&str]) -> Result<(), String> {
        if revisions.is_empty() {
            return Err("Missing Git revisions.".to_string());
        }

        for revision in revisions {
            Self::check_commit_id(revision)?;
        }

        let mut arguments = vec![
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-write-fetch-head",
            "--filter=tree:0",
            GIT_REMOTE_NAME,
        ];

        arguments.extend_from_slice(revisions);

        self.git(&arguments, &[], None)?;

        Ok(())
    }

    fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool, String> {
        Self::check_commit_id(ancestor)?;
        Self::check_commit_id(descendant)?;

        let output = self.run(
            &["merge-base", "--is-ancestor", ancestor, descendant],
            &[],
            None,
        )?;

        match output.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(format!(
                "Failed to compare Git ancestry: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )),
        }
    }

    /// Publish the source revision to a dedicated synchronization branch.
    ///
    /// The operation uses an ordinary Git push. Divergent history and
    /// concurrent non-fast-forward updates are rejected.
    pub(crate) fn synchronize_branch(
        &self,
        source: &str,
        target: &str,
        sync: &str,
    ) -> Result<crate::storage::BranchSyncOutcome, String> {
        use crate::storage::BranchSyncOutcome;

        Self::check_branch(source)?;
        Self::check_branch(target)?;
        Self::check_branch(sync)?;

        if source == target || source == sync || target == sync {
            return Err("Synchronization branches must be distinct.".to_string());
        }

        if !sync.starts_with("sync/") {
            return Err("Invalid technical synchronization branch.".to_string());
        }

        let source_sha = self
            .remote_tip(source)?
            .ok_or_else(|| format!("Source branch '{source}' does not exist."))?;

        let target_sha = self
            .remote_tip(target)?
            .ok_or_else(|| format!("Target branch '{target}' does not exist."))?;

        if source_sha == target_sha {
            return Ok(BranchSyncOutcome::AlreadyIntegrated);
        }

        let previous = self.remote_tip(sync)?;

        let mut revisions = vec![source_sha.as_str(), target_sha.as_str()];

        if let Some(previous) = previous.as_deref()
            && previous != source_sha
            && previous != target_sha
        {
            revisions.push(previous);
        }

        self.fetch_history(&revisions)?;

        if self.is_ancestor(&source_sha, &target_sha)? {
            return Ok(BranchSyncOutcome::AlreadyIntegrated);
        }

        if previous.as_deref() == Some(source_sha.as_str()) {
            return Ok(BranchSyncOutcome::Unchanged);
        }

        if let Some(previous) = previous.as_deref()
            && !self.is_ancestor(previous, &source_sha)?
        {
            return Err(format!(
                "Synchronization branch '{sync}' diverged from '{source}'."
            ));
        }

        if self.remote_tip(source)?.as_deref() != Some(source_sha.as_str()) {
            return Err(format!(
                "Source branch '{source}' changed during synchronization."
            ));
        }

        if self.remote_tip(sync)? != previous {
            return Err(format!(
                "Synchronization branch '{sync}' changed concurrently."
            ));
        }

        let refspec = format!("{source_sha}:refs/heads/{sync}");

        self.git(&["push", "--quiet", GIT_REMOTE_NAME, &refspec], &[], None)?;

        if self.remote_tip(sync)?.as_deref() != Some(source_sha.as_str()) {
            return Err(format!(
                "Published synchronization branch '{sync}' could not be verified."
            ));
        }

        if previous.is_some() {
            Ok(BranchSyncOutcome::Advanced)
        } else {
            Ok(BranchSyncOutcome::Created)
        }
    }

    fn check_commit_id(value: &str) -> Result<(), String> {
        if matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(());
        }

        Err("Invalid Git commit identifier.".to_string())
    }

    fn fetch_branch(&self, branch: &str) -> Result<Option<String>, String> {
        if self.remote_tip(branch)?.is_none() {
            return Ok(None);
        }

        let local_ref = format!("refs/remotes/{GIT_REMOTE_NAME}/{branch}");
        let refspec = format!("+refs/heads/{branch}:{local_ref}");
        self.git(
            &[
                "fetch",
                "--quiet",
                "--no-tags",
                "--depth",
                "1",
                GIT_REMOTE_NAME,
                &refspec,
            ],
            &[],
            None,
        )?;

        Ok(Some(Self::text(&self.git(
            &["rev-parse", &local_ref],
            &[],
            None,
        )?)?))
    }

    fn remote_tip(&self, branch: &str) -> Result<Option<String>, String> {
        let reference = format!("refs/heads/{branch}");
        let output = self.git(
            &["ls-remote", "--heads", GIT_REMOTE_NAME, &reference],
            &[],
            None,
        )?;
        let listing = Self::text(&output)?;

        Ok(listing
            .lines()
            .find_map(|line| line.split_once('\t'))
            .filter(|(_, name)| *name == reference)
            .map(|(sha, _)| sha.to_string()))
    }

    fn git(
        &self,
        args: &[&str],
        envs: &[(&str, String)],
        stdin: Option<&[u8]>,
    ) -> Result<Output, String> {
        let output = self.run(args, envs, stdin)?;
        if output.status.success() {
            return Ok(output);
        }

        Err(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or_default(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }

    fn run(
        &self,
        args: &[&str],
        envs: &[(&str, String)],
        stdin: Option<&[u8]>,
    ) -> Result<Output, String> {
        // The URL-scoped header can only reach the remote it was meant for, and redirects
        // are not followed, so the credentials never leave that host.
        let header_key = format!("http.{}.extraHeader", self.remote.url());
        let mut command = Command::new(GIT_COMMAND);
        for variable in GIT_SCRUBBED_ENV {
            command.env_remove(variable);
        }
        command
            .arg("--git-dir")
            .arg(&self.git_dir)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_ALLOW_PROTOCOL", GIT_ALLOWED_PROTOCOLS)
            .env("GIT_CONFIG_COUNT", "2")
            .env("GIT_CONFIG_KEY_0", header_key)
            .env("GIT_CONFIG_VALUE_0", self.remote.authorization_header())
            .env("GIT_CONFIG_KEY_1", "http.followRedirects")
            .env("GIT_CONFIG_VALUE_1", "false")
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in envs {
            command.env(key, value);
        }

        let mut child = command
            .spawn()
            .map_err(|error| format!("Failed to spawn git {}: {error}", args.join(" ")))?;
        if let (Some(input), Some(mut pipe)) = (stdin, child.stdin.take()) {
            pipe.write_all(input)
                .map_err(|error| format!("Failed to write to git {}: {error}", args.join(" ")))?;
        }

        child
            .wait_with_output()
            .map_err(|error| format!("Failed to run git {}: {error}", args.join(" ")))
    }

    fn text(output: &Output) -> Result<String, String> {
        String::from_utf8(output.stdout.clone())
            .map(|text| text.trim().to_string())
            .map_err(|error| format!("Git produced non UTF-8 output: {error}"))
    }
}

impl Drop for GitStore {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.git_dir);
    }
}
