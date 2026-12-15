use crate::constants::LABEL_REQUIRED_MISSING;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IssueEvent {
    Closed,
    Deleted,
    Transferred,
    Assigned,
    Unassigned,
    Labeled,
    Unlabeled,
}

impl IssueEvent {
    pub(crate) fn parse(value: &str) -> Result<Self, String> {
        match value {
            "closed" => Ok(Self::Closed),
            "deleted" => Ok(Self::Deleted),
            "transferred" => Ok(Self::Transferred),
            "assigned" => Ok(Self::Assigned),
            "unassigned" => Ok(Self::Unassigned),
            "labeled" => Ok(Self::Labeled),
            "unlabeled" => Ok(Self::Unlabeled),
            _ => Err(format!("Unsupported issue event: {value}.")),
        }
    }

    pub(crate) fn requires_scan(self, changed_label: Option<&str>) -> bool {
        match self {
            Self::Closed
            | Self::Deleted
            | Self::Transferred
            | Self::Assigned
            | Self::Unassigned => true,
            Self::Labeled | Self::Unlabeled => changed_label == Some(LABEL_REQUIRED_MISSING),
        }
    }

    pub(crate) fn requires_rebuild(self) -> bool {
        matches!(self, Self::Deleted | Self::Transferred)
    }

    pub(crate) fn refreshes_assignments(self) -> bool {
        matches!(
            self,
            Self::Assigned | Self::Unassigned | Self::Deleted | Self::Transferred
        )
    }

    pub(crate) fn refreshes_closures(self) -> bool {
        matches!(
            self,
            Self::Labeled | Self::Unlabeled | Self::Deleted | Self::Transferred
        )
    }
}
