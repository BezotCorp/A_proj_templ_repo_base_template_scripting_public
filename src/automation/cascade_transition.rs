#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CascadeTransition {
    Preserve,
    Close,
    Reopen,
    Blocked,
}

impl CascadeTransition {
    pub(crate) fn resolve(
        open: bool,
        has_requirements: bool,
        complete: bool,
        blocked: bool,
        preserve_open: bool,
    ) -> Self {
        if blocked {
            return Self::Blocked;
        }

        if !has_requirements {
            return Self::Preserve;
        }

        if !open && !complete {
            return Self::Reopen;
        }

        if open && complete && !preserve_open {
            return Self::Close;
        }

        Self::Preserve
    }

    pub(crate) fn projected_open(self, current: bool) -> bool {
        match self {
            Self::Close => false,
            Self::Reopen => true,
            Self::Preserve | Self::Blocked => current,
        }
    }

    pub(crate) fn changes_state(self) -> bool {
        matches!(self, Self::Close | Self::Reopen)
    }
}
