pub(crate) const IDENTITY_SCHEMA_VERSION: u32 = 2;
pub(crate) const FIRST_INTERNAL_ID: u64 = 1;
/// Concurrent writers each make progress on every conflict, so this only guards against
/// pathological contention.
pub(crate) const MAX_REGISTRY_ATTEMPTS: u32 = 20;
pub(crate) const REGISTRY_COMMIT_MESSAGE: &str = "chore(identities): update identity registry";
