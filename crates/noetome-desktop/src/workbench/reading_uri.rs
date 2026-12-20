use std::path::Path;

const PREFIX: &str = "obsidian://open?path=";
const HEX: &[u8; 16] = b"0123456789ABCDEF";

pub(super) fn note_uri(entry: &Path) -> Result<String, String> {
    let raw = entry
        .to_str()
        .ok_or_else(|| "笔记路径包含无法识别的字符".to_string())?;
    let raw = crate::external_path::normalize(raw)?;
    let mut uri = String::with_capacity(PREFIX.len() + raw.len() * 3);
    uri.push_str(PREFIX);
    for &byte in raw.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            uri.push(byte as char);
        } else {
            uri.push('%');
            uri.push(HEX[(byte >> 4) as usize] as char);
            uri.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    Ok(uri)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_windows_drive_path() {
        let raw = r"C:\笔记\My Note.md";
        let uri = note_uri(Path::new(raw)).unwrap();
        assert_eq!(
            uri,
            "obsidian://open?path=C%3A%5C%E7%AC%94%E8%AE%B0%5CMy%20Note.md"
        );
        let slash = note_uri(Path::new("C:/笔记/a.md")).unwrap();
        assert_eq!(
            slash,
            "obsidian://open?path=C%3A%2F%E7%AC%94%E8%AE%B0%2Fa.md"
        );
    }

    #[test]
    fn encodes_unc_path() {
        let raw = r"\\server\share\子目录\note (1).md";
        let uri = note_uri(Path::new(raw)).unwrap();
        assert_eq!(
            uri,
            "obsidian://open?path=%5C%5Cserver%5Cshare%5C%E5%AD%90%E7%9B%AE%E5%BD%95%5Cnote%20%281%29.md"
        );
    }

    #[test]
    fn encodes_linux_path_and_keeps_unreserved() {
        let raw = "/home/user/Note_1-2.3~x.md";
        let uri = note_uri(Path::new(raw)).unwrap();
        assert_eq!(uri, "obsidian://open?path=%2Fhome%2Fuser%2FNote_1-2.3~x.md");
    }

    #[test]
    fn escapes_query_delimiters_and_unicode() {
        let raw = "/tmp/笔记/?#&%.md";
        let uri = note_uri(Path::new(raw)).unwrap();
        assert_eq!(
            uri,
            "obsidian://open?path=%2Ftmp%2F%E7%AC%94%E8%AE%B0%2F%3F%23%26%25.md"
        );
    }

    #[test]
    fn rejects_relative_or_incomplete_paths() {
        for raw in [
            "",
            ".",
            "..",
            "note.md",
            "notes/笔记.md",
            r"notes\note.md",
            r"\root.md",
            r"C:notes.md",
            r"\\server",
            r"\\",
        ] {
            assert!(note_uri(Path::new(raw)).is_err(), "应拒绝：{}", raw);
        }
    }

    #[test]
    fn rejects_nul_byte() {
        assert!(note_uri(Path::new("/tmp/a\0b.md")).is_err());
        assert!(note_uri(Path::new("C:\\a\0b.md")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_non_unicode_path_unix() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let bad = OsStr::from_bytes(b"/tmp/\xFF.md");
        assert!(note_uri(Path::new(bad)).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn rejects_non_unicode_path_windows() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        let mut wide: Vec<u16> = r"C:\笔记\".encode_utf16().collect();
        wide.push(0xD800);
        let bad = OsString::from_wide(&wide);
        assert!(note_uri(Path::new(&bad)).is_err());
    }
}
