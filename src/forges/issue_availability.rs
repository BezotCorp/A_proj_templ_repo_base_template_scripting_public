#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IssueAvailability {
    Present,
    Deleted,
    Unavailable,
    Unsupported,
}
