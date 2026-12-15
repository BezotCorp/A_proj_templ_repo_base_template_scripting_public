use crate::forges::{ForgeError, NativeParent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeIssue {
    number: u64,
    node_id: String,
    parent: NativeParent,
    children: u64,
    completed_children: u64,
    open: bool,
}

impl NativeIssue {
    pub(crate) fn new(
        number: u64,
        node_id: String,
        parent: NativeParent,
        children: u64,
        completed_children: u64,
        open: bool,
    ) -> Result<Self, ForgeError> {
        if number == 0 {
            return Err(ForgeError::malformed("Invalid native issue number"));
        }

        if node_id.trim().is_empty() {
            return Err(ForgeError::malformed(
                "Missing native issue node identifier",
            ));
        }

        if completed_children > children {
            return Err(ForgeError::malformed(
                "Completed sub-issue count exceeds total sub-issue count",
            ));
        }

        match &parent {
            NativeParent::Local(0) => {
                return Err(ForgeError::malformed("Invalid native parent number"));
            }
            NativeParent::External { repository, number }
                if repository.trim().is_empty() || *number == 0 =>
            {
                return Err(ForgeError::malformed("Invalid external parent"));
            }
            _ => {}
        }

        Ok(Self {
            number,
            node_id,
            parent,
            children,
            completed_children,
            open,
        })
    }

    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    pub(crate) fn node_id(&self) -> &str {
        &self.node_id
    }

    pub(crate) fn parent(&self) -> &NativeParent {
        &self.parent
    }

    pub(crate) fn children(&self) -> u64 {
        self.children
    }

    pub(crate) fn completed_children(&self) -> u64 {
        self.completed_children
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }
}
