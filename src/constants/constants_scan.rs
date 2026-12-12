/// Format of the collected files. Bump it whenever the persisted shape changes.
pub(crate) const SCAN_SCHEMA_VERSION: u32 = 2;
/// Safety margin applied to the incremental `since` boundary, to absorb clock skew between
/// this machine and the forge and delays before an update becomes visible in listings.
pub(crate) const SINCE_OVERLAP_MINUTES: i64 = 10;
/// How many times a collection is recomputed when another writer updated the data branch.
pub(crate) const MAX_PUBLISH_ATTEMPTS: u32 = 5;
pub(crate) const SCAN_COMMIT_MESSAGE: &str = "chore(automation): update scan data";
