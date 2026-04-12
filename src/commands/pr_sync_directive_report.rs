use crate::commands::{
    DirectiveConflict, DirectiveResolution, PrSyncContext, PrSyncDirectiveBlock,
    PrSyncDirectiveBody, PrSyncDirectiveResolver,
};

pub(crate) struct PrSyncDirectiveReport {
    pub(crate) resolved: Vec<DirectiveResolution>,
    pub(crate) unresolved: Vec<DirectiveConflict>,
}

impl PrSyncDirectiveReport {
    pub(crate) fn build(context: &PrSyncContext) -> Result<Self, String> {
        let (resolved, unresolved) = PrSyncDirectiveResolver::resolve(context);

        Ok(Self {
            resolved,
            unresolved,
        })
    }

    pub(crate) fn update_body(&self, pr_body: &str) -> String {
        let conflict_block = PrSyncDirectiveBlock::render(&self.resolved, &self.unresolved);
        PrSyncDirectiveBody::update(pr_body, &self.resolved, &conflict_block)
    }
}
