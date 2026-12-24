//! IANA timezone clock helpers: render a character's advertised FPM timezone as live local time.

use chrono::{DateTime, Utc};

/// Format `now` in a character's IANA timezone as `HH:MM:SS`.
/// Returns `None` when the timezone name is unknown to the IANA database.
pub fn format_local_time(tz_name: &str, now: DateTime<Utc>) -> Option<String> {
    let tz: chrono_tz::Tz = tz_name.parse().ok()?;
    Some(now.with_timezone(&tz).format("%H:%M:%S").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_zones_and_rejects_unknown() {
        let now = Utc::now();
        // UTC is an identity mapping.
        assert_eq!(
            format_local_time("UTC", now),
            Some(now.format("%H:%M:%S").to_string())
        );
        // A real named zone resolves to a HH:MM:SS string.
        let ny = format_local_time("America/New_York", now).expect("known IANA zone");
        assert_eq!(ny.len(), 8);
        assert_eq!(ny.as_bytes()[2], b':');
        assert_eq!(ny.as_bytes()[5], b':');
        // Unknown zones return None.
        assert_eq!(format_local_time("Not/AZone", now), None);
        assert_eq!(format_local_time("", now), None);
    }
}
