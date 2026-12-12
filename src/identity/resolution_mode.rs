#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolutionMode {
    /// Unknown accounts get a new internal identity (normal collection).
    Discover,
    /// Unknown accounts abort the operation (migration): no identity is ever created.
    Strict,
}
