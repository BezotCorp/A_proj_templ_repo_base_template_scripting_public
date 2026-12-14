use serde_json::Value;

use crate::forges::{ForgeError, Transport};

/// Provider-specific details required to synchronize managed comments.
pub(crate) trait ManagedCommentClient {
    fn comment_transport(&self) -> &Transport;

    fn comment_listing(&self, repo: &str, number: u64) -> String;

    fn owns_comment(&self, author: &Value) -> Result<bool, ForgeError>;
}
