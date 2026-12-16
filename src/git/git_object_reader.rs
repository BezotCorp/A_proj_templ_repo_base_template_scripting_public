use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use crate::constants::{GIT_COMMAND, GIT_WORKTREE_ARG};

/// Reads multiple Git objects through a single cat-file process.
pub(crate) struct GitObjectReader {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl GitObjectReader {
    pub(crate) fn open(worktree: &str) -> Result<Self, String> {
        let mut child = Command::new(GIT_COMMAND)
            .args([GIT_WORKTREE_ARG, worktree, "cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("Failed to start Git object reader: {error}"))?;

        let Some(input) = child.stdin.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Missing Git object reader input.".to_string());
        };

        let Some(output) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Missing Git object reader output.".to_string());
        };

        Ok(Self {
            child,
            input,
            output: BufReader::new(output),
        })
    }

    pub(crate) fn manifest(&mut self, sha: &str, path: &str) -> Result<Option<String>, String> {
        if !matches!(sha.len(), 40 | 64) || !sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Invalid Git commit identifier.".to_string());
        }

        if path.starts_with('/')
            || path.contains(['\n', '\r', '\0'])
            || path.split('/').any(|part| matches!(part, "." | ".." | ""))
            || !matches!(path.rsplit('/').next(), Some("Cargo.toml" | "package.json"))
        {
            return Err("Invalid manifest path.".to_string());
        }

        let object = format!("{sha}:{path}");

        writeln!(self.input, "{object}")
            .map_err(|error| format!("Failed to request Git object: {error}"))?;

        self.input
            .flush()
            .map_err(|error| format!("Failed to flush Git object request: {error}"))?;

        let mut header = String::new();

        self.output
            .read_line(&mut header)
            .map_err(|error| format!("Failed to read Git object header: {error}"))?;

        let header = header
            .strip_suffix('\n')
            .ok_or_else(|| "Incomplete Git object header.".to_string())?;

        if header == format!("{object} missing") {
            return Ok(None);
        }

        let mut fields = header.split_ascii_whitespace();

        let oid = fields
            .next()
            .ok_or_else(|| "Missing Git object identifier.".to_string())?;

        let kind = fields
            .next()
            .ok_or_else(|| "Missing Git object type.".to_string())?;

        let size = fields
            .next()
            .ok_or_else(|| "Missing Git object size.".to_string())?
            .parse::<usize>()
            .map_err(|error| format!("Invalid Git object size: {error}"))?;

        if fields.next().is_some()
            || !matches!(oid.len(), 40 | 64)
            || !oid.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("Malformed Git object header.".to_string());
        }

        if kind != "blob" {
            return Err(format!("Expected a Git blob for {path}."));
        }

        let mut bytes = Vec::new();

        bytes
            .try_reserve_exact(size)
            .map_err(|error| format!("Cannot allocate Git object buffer: {error}"))?;

        bytes.resize(size, 0);

        self.output
            .read_exact(&mut bytes)
            .map_err(|error| format!("Failed to read Git object: {error}"))?;

        let mut separator = [0_u8; 1];

        self.output
            .read_exact(&mut separator)
            .map_err(|error| format!("Missing Git object separator: {error}"))?;

        if separator != [b'\n'] {
            return Err("Invalid Git object separator.".to_string());
        }

        String::from_utf8(bytes)
            .map(Some)
            .map_err(|error| format!("Invalid manifest encoding: {error}"))
    }
}

impl Drop for GitObjectReader {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
