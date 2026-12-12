#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolutionMode {
    /// Unknown accounts get a new internal identity (normal collection).
    Discover,
    /// Unknown accounts abort the operation (migration): no identity is ever created.
    Strict,
}

impl ResolutionMode {
    pub(crate) fn from_strict_flag(strict: bool) -> Self {
        if strict { Self::Strict } else { Self::Discover }
    }

    /// Whether an unknown account may be given a new internal identity.
    pub(crate) fn creates_identities(self) -> bool {
        matches!(self, Self::Discover)
    }

    /// Strict mode must meet every contributor, historical ones included, so it never
    /// trusts previously collected data: everything is rebuilt from the forge.
    pub(crate) fn requires_full_rebuild(self) -> bool {
        matches!(self, Self::Strict)
    }
}
