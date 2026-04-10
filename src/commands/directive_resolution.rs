use crate::commands::{DataSource, DirectiveDecision};

#[derive(Clone)]
pub(crate) struct DirectiveResolution {
    pub(crate) issue: String,
    pub(crate) decision: DirectiveDecision,
    pub(crate) origin: DataSource,
}
