//! External text from the clipboard and plain files uses the same newlines.
//! Work in the incoming allocation, including when every line uses CRLF.
pub fn normalize_newlines(input: String) -> String {
    let Some(first) = input.find('\r') else {
        return input;
    };
    let mut bytes = input.into_bytes();
    let mut read = first;
    let mut write = first;
    while read < bytes.len() {
        let b = bytes[read];
        read += 1;
        bytes[write] = if b == b'\r' {
            read += usize::from(bytes.get(read) == Some(&b'\n'));
            b'\n'
        } else {
            b
        };
        write += 1;
    }
    bytes.truncate(write);
    String::from_utf8(bytes).expect("replacing ASCII line endings preserves UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_newline_pairs_reuse_the_clipboard_allocation() {
        for (original, expected) in [
            ("", ""),
            ("texto áé\n𐐷", "texto áé\n𐐷"),
            ("a\r\r\nb\r", "a\n\nb\n"),
            ("\r\n🌃\r\ncafé\r\r", "\n🌃\ncafé\n\n"),
        ] {
            let text = original.to_owned();
            let allocation = text.as_ptr();
            let result = normalize_newlines(text);
            assert_eq!(result.as_ptr(), allocation);
            assert_eq!(result, expected);
        }
    }
}
