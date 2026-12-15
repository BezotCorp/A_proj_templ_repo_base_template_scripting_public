#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NativeParent {
    None,
    Local(u64),
    External { repository: String, number: u64 },
}
