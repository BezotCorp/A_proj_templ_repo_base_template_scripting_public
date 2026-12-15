use crate::defaults::{DEFAULT_BRANCH, DEFAULT_DEVELOPMENT_BRANCH, SYNC_MAIN_INTO_DEV};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ReconciliationMode {
    Ignore,
    Report,
    Development,
    DevelopmentMerge,
}

impl ReconciliationMode {
    pub(crate) fn resolve(
        base: &str,
        head: &str,
        open: bool,
        merged: bool,
    ) -> Result<Self, String> {
        if base.is_empty() || head.is_empty() {
            return Err("Missing pull request branch information.".to_string());
        }

        if open && merged {
            return Err("A merged pull request cannot still be open.".to_string());
        }

        if head == SYNC_MAIN_INTO_DEV {
            return Ok(Self::Ignore);
        }

        if !open && !merged {
            return Ok(Self::Ignore);
        }

        match (base, merged) {
            (DEFAULT_DEVELOPMENT_BRANCH, true) => Ok(Self::DevelopmentMerge),
            (DEFAULT_DEVELOPMENT_BRANCH, false) => Ok(Self::Development),
            (DEFAULT_BRANCH, false) => Ok(Self::Report),
            _ => Ok(Self::Ignore),
        }
    }

    pub(crate) fn writes_description(self) -> bool {
        matches!(self, Self::Development | Self::Report)
    }

    pub(crate) fn reopens_issues(self) -> bool {
        matches!(self, Self::Development | Self::DevelopmentMerge)
    }

    pub(crate) fn marks_development_status(self) -> bool {
        self == Self::DevelopmentMerge
    }
}
