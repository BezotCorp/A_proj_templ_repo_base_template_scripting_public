pub(crate) const GIT_COMMAND: &str = "git";
pub(crate) const GIT_WORKTREE_ARG: &str = "-C";
pub(crate) const GIT_REMOTE_NAME: &str = "origin";
pub(crate) const GIT_FILE_MODE: &str = "100644";
pub(crate) const GIT_AUTHOR_NAME: &str = "automation-bot";
pub(crate) const GIT_AUTHOR_EMAIL: &str = "automation-bot@users.noreply.invalid";
pub(crate) const GIT_BASIC_AUTH_USER: &str = "x-access-token";
pub(crate) const GIT_ALLOWED_PROTOCOLS: &str = "https:http";
/// Variables that would redirect Git to a repository, index or object store other than ours.
pub(crate) const GIT_SCRUBBED_ENV: [&str; 9] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
    "GIT_QUARANTINE_PATH",
];
