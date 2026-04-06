/// Build a `(listfile)` from file names.
///
/// Internal files (`(listfile)`, `(attributes)`, etc.) are excluded per convention.
/// Lines are separated by `\r\n`.
pub fn build_listfile(names: &[&str]) -> Vec<u8> {
    let mut result = String::new();
    for name in names {
        if name.starts_with('(') && name.ends_with(')') {
            continue;
        }
        if !result.is_empty() {
            result.push_str("\r\n");
        }
        result.push_str(name);
    }
    if !result.is_empty() {
        result.push_str("\r\n");
    }
    result.into_bytes()
}

/// Parse a `(listfile)` contents into a list of file names.
/// The listfile is CR/LF (or LF) separated plain text.
pub fn parse_listfile(data: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(data);
    text.lines()
        .map(|line| line.trim_end_matches('\r').trim())
        .filter(|line| !line.is_empty())
        .map(|line| line.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_crlf() {
        let data = b"path\\to\\file1.txt\r\npath\\to\\file2.txt\r\n";
        let names = parse_listfile(data);
        assert_eq!(names, vec!["path\\to\\file1.txt", "path\\to\\file2.txt"]);
    }

    #[test]
    fn parse_lf() {
        let data = b"a.txt\nb.txt\n";
        let names = parse_listfile(data);
        assert_eq!(names, vec!["a.txt", "b.txt"]);
    }

    #[test]
    fn empty_lines_filtered() {
        let data = b"a.txt\n\n\nb.txt\n";
        let names = parse_listfile(data);
        assert_eq!(names, vec!["a.txt", "b.txt"]);
    }

    #[test]
    fn build_and_parse_roundtrip() {
        let names = vec![
            "path\\to\\file1.txt",
            "path\\to\\file2.txt",
            "(listfile)",
            "(attributes)",
        ];
        let data = build_listfile(&names);
        let parsed = parse_listfile(&data);
        assert_eq!(parsed, vec!["path\\to\\file1.txt", "path\\to\\file2.txt"]);
    }

    #[test]
    fn build_empty() {
        let data = build_listfile(&[]);
        assert!(data.is_empty());
    }
}
