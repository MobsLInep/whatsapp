//! Pure helpers: URL policy, title parsing, file names. No I/O except `unique_path`.
use std::path::{Path, PathBuf};

pub const HOME_URL: &str = "https://web.whatsapp.com/";
const HOME_ORIGIN: &str = "https://web.whatsapp.com";

/// `scheme://host[:port]` of a URL, or an empty string if it has no authority.
pub fn origin(url: &str) -> &str {
    let Some(start) = url.find("://").map(|i| i + 3) else {
        return "";
    };
    let end = url[start..]
        .find(['/', '?', '#', '\\'])
        .map_or(url.len(), |i| start + i);
    &url[..end]
}

/// True when `url` belongs to the page the app exists to show.
pub fn is_home(url: &str, home: &str) -> bool {
    let o = origin(url);
    !o.is_empty() && o.eq_ignore_ascii_case(origin(home))
}

/// Links the app may hand to the default browser. Everything else is dropped.
pub fn is_external_link(url: &str) -> bool {
    let scheme = url.split(':').next().unwrap_or("").to_ascii_lowercase();
    url.contains(':') && matches!(scheme.as_str(), "http" | "https" | "mailto" | "tel")
}

/// Unread count from the page title: `"(3) WhatsApp"` is 3, anything else is 0.
pub fn unread(title: &str) -> u32 {
    title
        .trim()
        .strip_prefix('(')
        .and_then(|r| r.split_once(')'))
        .and_then(|(n, _)| n.trim_end_matches('+').parse().ok())
        .unwrap_or(0)
}

#[derive(Clone, Copy)]
pub struct Key {
    /// Windows virtual key code; letters are their upper-case ASCII value.
    pub code: i32,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// Shortcuts that would reload the page or open Chromium's own UI (tabs, history,
/// DevTools, …). Editing, find and zoom keys, and WhatsApp's Ctrl+Alt ones, are not here.
pub fn is_browser_shortcut(k: Key) -> bool {
    const F5: i32 = 0x74;
    const F12: i32 = 0x7B;
    if matches!(k.code, F5 | F12) {
        return true;
    }
    let Some(c) = u8::try_from(k.code).ok().map(char::from) else {
        return false;
    };
    match (k.ctrl, k.shift, k.alt) {
        (true, false, false) => "TNWHJLKEOUDSR".contains(c),
        (true, true, false) => "TNWIJCBODAMPR".contains(c),
        (false, _, true) => "FED".contains(c),
        _ => false,
    }
}

/// Keep a server-supplied file name inside the download folder.
pub fn safe_file_name(name: &str) -> String {
    let n: String = name
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let n = n.trim().trim_start_matches('.').to_string();
    if n.is_empty() { "download".into() } else { n }
}

/// `name.ext`, then `name (1).ext`, … until the path is free.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (1..)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| !p.exists())
        .expect("unbounded range")
}

/// The page to load. Fixed in normal builds; tests may pass `--url=`.
pub fn home_url() -> String {
    #[cfg(feature = "test-url")]
    if let Some(u) = std::env::args().find_map(|a| a.strip_prefix("--url=").map(String::from)) {
        return u;
    }
    debug_assert!(HOME_URL.starts_with(HOME_ORIGIN));
    HOME_URL.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_policy() {
        assert!(is_home("https://web.whatsapp.com/", HOME_URL));
        assert!(is_home("https://web.whatsapp.com?x=1", HOME_URL));
        for bad in [
            "http://web.whatsapp.com/",
            "https://web.whatsapp.com.evil.test/",
            "https://web.whatsapp.com@evil.test/",
            "https://web.whatsapp.com:8443/",
            "https://evil.test/https://web.whatsapp.com/",
            "about:blank",
            "",
        ] {
            assert!(!is_home(bad, HOME_URL), "{bad}");
        }
    }

    #[test]
    fn external_links() {
        assert!(is_external_link("https://example.com"));
        assert!(is_external_link("mailto:a@example.com"));
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "smb://x",
            "--help",
            "",
            "http",
        ] {
            assert!(!is_external_link(bad), "{bad}");
        }
    }

    #[test]
    fn browser_shortcuts() {
        let key = |c: char, ctrl, shift, alt| Key {
            code: c as i32,
            ctrl,
            shift,
            alt,
        };
        assert!(is_browser_shortcut(key('T', true, false, false)));
        assert!(is_browser_shortcut(key('I', true, true, false)));
        assert!(is_browser_shortcut(key('R', true, false, false)));
        assert!(is_browser_shortcut(key('R', true, true, false)));
        assert!(is_browser_shortcut(key('\u{74}', false, false, false)));
        assert!(!is_browser_shortcut(key('T', false, false, false)));
        for c in ['A', 'B', 'C', 'F', 'I', 'P', 'V', 'X', 'Z'] {
            assert!(!is_browser_shortcut(key(c, true, false, false)), "{c}");
        }
        assert!(!is_browser_shortcut(key('V', true, true, false)));
        assert!(!is_browser_shortcut(key('N', true, false, true)));
    }

    #[test]
    fn unread_from_title() {
        assert_eq!(unread("WhatsApp"), 0);
        assert_eq!(unread("(3) WhatsApp"), 3);
        assert_eq!(unread("(99+) WhatsApp"), 99);
        assert_eq!(unread("(x) WhatsApp"), 0);
    }

    #[test]
    fn file_names_cannot_escape() {
        assert_eq!(safe_file_name("../../.bashrc"), "_.._.bashrc");
        assert_eq!(safe_file_name(".."), "download");
        assert_eq!(safe_file_name("photo 1.jpg"), "photo 1.jpg");
    }

    #[test]
    fn unique_names() {
        let d = std::env::temp_dir().join(format!("whatsapp-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(unique_path(&d, "a.txt"), d.join("a.txt"));
        std::fs::write(d.join("a.txt"), "").unwrap();
        assert_eq!(unique_path(&d, "a.txt"), d.join("a (1).txt"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
