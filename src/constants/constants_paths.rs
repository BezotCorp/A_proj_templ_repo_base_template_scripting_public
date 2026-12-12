pub(crate) const PATH_LATEST: &str = "scan/latest.ron";
pub(crate) const PATH_ISSUES: &str = "scan/issues.ron";
pub(crate) const PATH_PRS: &str = "scan/prs.ron";
pub(crate) const PATH_COMMITS: &str = "scan/commits.ron";

pub(crate) const PATH_IDENTITY_USERS: &str = "identities/users.ron";
pub(crate) const PATH_IDENTITY_GITHUB: &str = "identities/github.ron";
pub(crate) const PATH_IDENTITY_GITEA: &str = "identities/gitea.ron";

pub(crate) const SCAN_PATHS: [&str; 4] = [PATH_ISSUES, PATH_PRS, PATH_COMMITS, PATH_LATEST];
