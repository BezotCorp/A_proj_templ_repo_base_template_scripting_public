#[derive(Clone)]
pub(crate) struct DirectiveConflict {
    pub(crate) issue: String,
    pub(crate) reason: &'static str,
}
