//! File bytes -> text with LF line endings.

const LATIN1_WARNING: &str = "not valid UTF-8; decoded as Latin-1";

/// Returns the text and, when the bytes were not UTF-8 or UTF-16, a warning message.
pub fn decode(bytes: &[u8]) -> (String, Option<&'static str>) {
    let (text, warning) = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (String::from_utf8_lossy(rest).into_owned(), None)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        (utf16(rest, u16::from_le_bytes), None)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        (utf16(rest, u16::from_be_bytes), None)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(s) => (s.to_string(), None),
            Err(_) => (bytes.iter().map(|&b| b as char).collect(), Some(LATIN1_WARNING)),
        }
    };
    (text.replace("\r\n", "\n").replace('\r', "\n"), warning)
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|&c| unit(c));
    char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_cases() {
        assert_eq!(decode(b"a\r\nb\rc\n"), ("a\nb\nc\n".to_string(), None));
        assert_eq!(decode(b"\xEF\xBB\xBFhi"), ("hi".to_string(), None));
        assert_eq!(decode(&[0xFF, 0xFE, b'h', 0, b'i', 0]), ("hi".to_string(), None));
        assert_eq!(decode(&[0xFE, 0xFF, 0, b'h', 0, b'i']), ("hi".to_string(), None));
        assert_eq!(decode(b"caf\xE9"), ("caf\u{e9}".to_string(), Some("not valid UTF-8; decoded as Latin-1")));
    }
}
