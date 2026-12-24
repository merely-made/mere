use oxsdatatypes::{DateTime, Decimal, Integer, TimezoneOffset};

/// Milliseconds since 1970 began, of an XML Schema date and time. Without an offset it is UTC.
pub(super) fn milliseconds(text: &str) -> Option<i64> {
    let mut moment: DateTime = text.parse().ok()?;
    if moment.timezone_offset().is_none() {
        moment = moment.adjust(Some(TimezoneOffset::UTC))?;
    }
    let start: DateTime = "1970-01-01T00:00:00Z".parse().ok()?;
    let seconds = Decimal::from_be_bytes(moment.checked_sub(start)?.to_be_bytes());
    let whole = seconds.checked_mul(1000)?.checked_floor()?;
    Integer::try_from(whole).ok().map(i64::from)
}

pub(super) fn signed(now_ms: u64) -> i64 {
    i64::try_from(now_ms).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_fractions_and_missing_zones_are_read() {
        let cases = [
            ("1970-01-01T00:00:00Z", Some(0)),
            ("1970-01-01T00:00:01.2345Z", Some(1_234)),
            ("1969-12-31T23:59:59.9995Z", Some(-1)),
            ("1970-01-01T01:00:00+01:00", Some(0)),
            ("1970-01-01T00:00:10", Some(10_000)),
            ("2026-12-24T24:00:00Z", Some(1_798_156_800_000)),
            ("2026-12-25T00:00:00Z", Some(1_798_156_800_000)),
            ("2026-02-31T00:00:00Z", None),
            ("2026-12-24", None),
            ("tomorrow", None),
        ];
        for (text, expected) in cases {
            assert_eq!(milliseconds(text), expected, "{text}");
        }
    }
}
