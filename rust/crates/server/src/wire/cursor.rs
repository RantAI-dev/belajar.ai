//! The list cursor on the wire: base64url (no padding) of `<epoch microseconds>|<uuid>`, opaque
//! to the client and safe unencoded in a query string. Microsecond precision keeps the keyset
//! comparison exact for rows written within the same millisecond.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use belajar_ports::conversations::PageCursor;

use crate::api_error::FieldError;
use crate::wire::fields;

/// The wire form of a keyset cursor.
#[must_use]
pub fn encode(cursor: PageCursor) -> String {
    let plain = format!("{}|{}", cursor.at.timestamp_micros(), cursor.id);
    URL_SAFE_NO_PAD.encode(plain)
}

/// `None` when the text is not a cursor we ever issued: the caller answers 400, not 500.
#[must_use]
pub fn decode(text: &str) -> Option<PageCursor> {
    let plain = URL_SAFE_NO_PAD.decode(text).ok()?;
    let plain = String::from_utf8(plain).ok()?;
    let (at, id) = plain.split_once('|')?;
    let micros = at.parse::<i64>().ok()?;
    Some(PageCursor {
        at: chrono::DateTime::from_timestamp_micros(micros)?,
        id: uuid::Uuid::parse_str(id).ok()?,
    })
}

/// The shared `limit` rule: absent is the default, a non-number or one below 1 is `invalid_request`,
/// a larger number is lowered to the maximum.
pub fn parse_limit(raw: Option<&str>, default: u32, max: u32) -> Result<u32, FieldError> {
    let Some(raw) = raw else {
        return Ok(default);
    };
    let value: i64 = raw
        .trim()
        .parse()
        .map_err(|_| fields::invalid_format("limit", "a whole number"))?;
    if value < 1 {
        return Err(fields::out_of_count("limit", 1, None));
    }
    Ok(u32::try_from(value.min(i64::from(max))).unwrap_or(max))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
#[allow(clippy::indexing_slicing, reason = "tests")]
mod tests {
    use chrono::{TimeZone, Timelike, Utc};

    use super::*;

    #[test]
    fn the_cursor_round_trips_with_sub_millisecond_precision() {
        // The database keeps microseconds, so that is the precision a cursor must survive.
        let at = Utc
            .timestamp_opt(1_763_500_000, 0)
            .unwrap()
            .with_nanosecond(123_456_000)
            .unwrap();
        let cursor = PageCursor {
            at,
            id: "0193b2c4-7a1e-7c3f-9d2a-5e8f1b6c4d90".parse().unwrap(),
        };
        let wire = encode(cursor);
        assert!(!wire.contains(['+', '/', '=']));
        assert_eq!(
            decode(&wire),
            Some(cursor),
            "not a single microsecond is lost"
        );
    }

    #[test]
    fn anything_we_never_issued_decodes_to_none() {
        for text in [
            "",
            "!!!",
            "123|not-a-uuid",
            "aGk=",
            "only-one-part",
            "falsch",
        ] {
            assert_eq!(decode(text), None, "{text} is not a cursor");
        }
    }
}
