use crate::decision_origin::DecisionOrigin;
use crate::directive_decision::DirectiveDecision;
pub(crate) struct DirectiveResolution {
    issue: String,
    decision: DirectiveDecision,
    origin: DecisionOrigin,
}

impl DirectiveResolution {
    pub(crate) fn new(issue: String, decision: DirectiveDecision, origin: DecisionOrigin) -> Self {
        Self {
            issue,
            decision,
            origin,
        }
    }

    pub(crate) fn issue(&self) -> &str {
        &self.issue
    }

    pub(crate) fn decision(&self) -> DirectiveDecision {
        self.decision
    }

    pub(crate) fn origin(&self) -> DecisionOrigin {
        self.origin
    }
}
