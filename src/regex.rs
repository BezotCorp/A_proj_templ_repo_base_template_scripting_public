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

pub(crate) static MANAGED_CLOSURE_REGEX: LazyRegex = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?P<prefix>^|[^\w-])(?P<keyword>closes)(?P<space>[ \t]+)(?P<rejected>rejected[ \t]+)?#(?P<number>[1-9][0-9]*)\b(?P<marker>[ \t]*<!-- automation-rejected:(?P<owner>[1-9][0-9]*) -->)?",
    )
});

pub(crate) static ISSUE_REF_REGEX: LazyRegex = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^\w-])(closes)\b[ \t]+(rejected[ \t]+)?[^#\s]*#([1-9][0-9]*)\b")
});

pub(crate) static REJECTED_REGEX: LazyRegex =
    LazyLock::new(|| Regex::new(r"(?i)\b(closes)[ \t]+rejected[ \t]+(#[1-9][0-9]*)\b"));

pub(crate) static CHECKBOX_REGEX: LazyRegex = LazyLock::new(|| Regex::new(r"- \[[ xX]\]"));

pub(crate) static DIRECTIVE_DECISION_REGEX: LazyRegex = LazyLock::new(|| {
    Regex::new(
        r"(?im)^Directive Decision:[ \t]*(#[1-9][0-9]*)[ \t]*=>[ \t]*(close|reopen)[ \t]*\r?$",
    )
});

pub(crate) static ISSUE_DIRECTIVE_EVENT_REGEX: LazyRegex = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^\w-])(closes|reopen)\b[ \t]+(rejected[ \t]+)?(#[1-9][0-9]*)\b")
});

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
    Regex::new(r"(?i)(?:^|[^\w-])closes[ \t]+(?:rejected[ \t]+)?(#[1-9][0-9]*)\b")
});
