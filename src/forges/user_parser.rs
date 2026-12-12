use serde_json::Value;

use crate::forges::ForgeError;
use crate::identity::ExternalUserId;

/// Extracts an external account from a forge user object.
pub(crate) type UserParser = fn(&Value) -> Result<Option<ExternalUserId>, ForgeError>;
