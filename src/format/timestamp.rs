use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime, UtcOffset};

/// RFC 3339 timestamps, always normalized to UTC with second precision
/// (`YYYY-MM-DDTHH:MM:SSZ`) so that lexicographic order is chronological order.
pub(crate) struct Timestamp;

impl Timestamp {
    pub(crate) fn normalize(raw: &str) -> Result<String, String> {
        Self::format(Self::parse(raw)?)
    }

    pub(crate) fn now() -> Result<String, String> {
        Self::format(OffsetDateTime::now_utc())
    }

    pub(crate) fn minus_minutes(normalized: &str, minutes: i64) -> Result<String, String> {
        Self::format(Self::parse(normalized)? - Duration::minutes(minutes))
    }

    fn parse(raw: &str) -> Result<OffsetDateTime, String> {
        OffsetDateTime::parse(raw, &Rfc3339)
            .map_err(|error| format!("Invalid RFC 3339 timestamp '{raw}': {error}"))
    }

    fn format(value: OffsetDateTime) -> Result<String, String> {
        value
            .to_offset(UtcOffset::UTC)
            .replace_nanosecond(0)
            .map_err(|error| format!("Failed to truncate timestamp: {error}"))?
            .format(&Rfc3339)
            .map_err(|error| format!("Failed to format timestamp: {error}"))
    }
}
