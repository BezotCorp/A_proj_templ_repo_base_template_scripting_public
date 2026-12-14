use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

/// A pattern compiled on first use. Compilation can fail, which is reported by
/// [`compiled`] instead of aborting the process.
pub(crate) type LazyRegex = LazyLock<Result<Regex, regex::Error>>;

/// The compiled pattern, or an error naming it (`what`) when it failed to compile.
pub(crate) fn compiled<'a>(pattern: &'a LazyRegex, what: &str) -> Result<&'a Regex, String> {
    pattern
        .as_ref()
        .map_err(|error| format!("{what} regex failed: {error}"))
}

/// Every distinct number captured by `group` of `regex` in `text`.
pub(crate) fn captured_numbers(regex: &Regex, text: &str, group: usize) -> BTreeSet<u64> {
    regex
        .captures_iter(text)
        .filter_map(|capture| capture.get(group))
        .filter_map(|number| number.as_str().parse::<u64>().ok())
        .collect()
}

pub(crate) static ISSUE_REF_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?i)\b(closes|fixes)\b\s+(rejected\s+)?[^#\s]*#([0-9]+)"));

pub(crate) static REJECTED_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?i)\b(closes|fixes)\s+rejected\s+(#[0-9]+)\b"));

pub(crate) static CHECKBOX_REGEX: LazyRegex = LazyLock::new(|| Regex::new(r"- \[[ xX]\]"));

pub(crate) static DIRECTIVE_DECISION_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?im)^Directive Decision:\s*(#\d+)\s*=>\s*(close|reopen)\s*$"));

pub(crate) static ISSUE_DIRECTIVE_EVENT_REGEX: LazyRegex = LazyLock::new(|| {
    Regex::new(r"(?i)\b(cancel-closes|closes|fixes|reopen|reopens)\b\s+(rejected\s+)?(#\d+)")
});

pub(crate) static REOPEN_REF_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?i)\breopens?\b\s+(?:rejected\s+)?[^#\s]*#([0-9]+)"));

pub(crate) static SOURCE_BRANCH_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?m)^Merge pull request #[0-9]+ from [^/]+/(.+)$"));

pub(crate) static REFERENCE_IN_TEXT_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?:^|[^\w])#?(\d+)\b"));

pub(crate) static BREAKING_CHANGE_CHECKBOX_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?im)^\s*-\s*\[[xX]\]\s*breaking[\s_-]*change(?:\s|$)"));

pub(crate) static BREAKING_CHANGE_LABEL_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?im)^\s*breaking[\s_-]*change\s*:"));

pub(crate) static BREAKING_CHANGE_NEGATIVE_REGEX: LazyRegex = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:no|without|not\s+a|not\s+an)\s+breaking[\s_-]*changes?\b")
});

pub(crate) static BREAKING_CONVENTIONAL_COMMIT_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?i)^\s*[a-z][a-z0-9_-]*(?:\([a-z0-9_.,/\-]+\))?!:\s+"));

pub(crate) static BREAKING_SCOPE_SUBJECT_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?i)^[a-z][a-z0-9_-]*\(([a-z0-9_.,/\-]+)\)!?:\s+"));

pub(crate) static BREAKING_CHANGE_MARKER_REGEX: LazyRegex = LazyLock::new(|| {
    Regex::new(
        r"(?i)^\s*(?:\[breaking(?:[ _-]+change)?\](?:\s+.*)?|breaking(?:[ _-]+changes?)?(?:\s*$|\s*:\s*.+$))",
    )
});

pub(crate) static BREAKING_CHANGE_DISABLED_REGEX: LazyRegex = LazyLock::new(|| {
    Regex::new(
        r"(?i)^\s*(?:breaking[ _-]*changes?|breaking)\s*:\s*(?:no|none|false|n/a|0|not applicable)\s*[.!]?\s*$",
    )
});

pub(crate) static CLOSURE_REFERENCE_REGEX: LazyRegex = LazyLock::new(|| {
    Regex::new(r"(?i)(?:closes|fixes)[[:space:]]+(?:rejected[[:space:]]+)?(#[0-9]+)")
});
