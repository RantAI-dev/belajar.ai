//! Comparing a presented secret with the stored hash without telling the caller where the first
//! byte differs. The length is not secret: every hash here is the same fixed SHA-256 length.

/// Byte equality in time proportional to the length, not to the position of the first difference.
#[must_use]
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right) {
        difference |= a ^ b;
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_bytes_match_and_every_difference_is_found() {
        assert!(constant_time_eq(b"same", b"same"));
        assert!(constant_time_eq(b"", b""));
        assert!(!constant_time_eq(b"same", b"samf"));
        assert!(!constant_time_eq(b"same", b"ame"));
        assert!(!constant_time_eq(b"", b"x"));
        assert!(!constant_time_eq(b"0123456789", b"0123456780"));
    }
}
