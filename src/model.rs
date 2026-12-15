use serde::{Deserialize, Serialize};
use std::path::Path;
use url::Url;

#[derive(Clone, Serialize, Deserialize, Default, PartialEq, Debug)]
pub struct Entry {
    pub url: String,
    pub title: String,
    pub keep: bool,
    #[serde(default)]
    pub group: u8,
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub history: Vec<Entry>,
    pub record: bool,
    pub restore: bool,
    pub light: bool,
    pub block: bool,
    pub passwords: bool,
    pub extensions: bool,
    pub updates: bool,
    pub tabs: Vec<Entry>,
    pub active: usize,
    pub idle: bool,
    pub delay: u64,
    pub limit: usize,
    pub bookmarks: Vec<Entry>,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            tabs: vec![Entry::default()],
            history: vec![],
            record: false,
            restore: true,
            light: false,
            block: true,
            passwords: false,
            extensions: false,
            updates: false,
            active: 0,
            idle: false,
            delay: 120,
            limit: 3,
            bookmarks: vec![],
        }
    }
}
pub fn web(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
pub fn destination(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() || s.len() > 16384 || s.chars().any(char::is_control) {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    // Never fall back to web search for paths, malformed web URLs or app links.
    if s.starts_with(['/', '\\'])
        || s.starts_with("~/")
        || s.starts_with("./")
        || s.starts_with("../")
        || s.starts_with(".\\")
        || s.starts_with("..\\")
        || (s.as_bytes().get(1) == Some(&b':') && s.as_bytes()[0].is_ascii_alphabetic())
    {
        return None;
    }
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return web(s).then(|| Url::parse(s).unwrap().to_string());
    }
    let authority = lower.split(['/', '?', '#']).next()?;
    let host = authority.split(':').next()?;
    let looks_local = host == "localhost"
        || host == "127.0.0.1"
        || authority == "[::1]"
        || authority.starts_with("[::1]:");
    if !s.contains(char::is_whitespace)
        && (looks_local || host.contains('.') || host.starts_with('['))
    {
        if authority.contains('@') {
            return None;
        }
        let scheme = if looks_local { "http" } else { "https" };
        let address = format!("{scheme}://{s}");
        return web(&address).then(|| Url::parse(&address).unwrap().to_string());
    }
    if s.contains("://") || s.contains('@') && !s.contains(char::is_whitespace) {
        return None;
    }
    if let Some((prefix, rest)) = lower.split_once(':')
        && !prefix.contains(char::is_whitespace)
        && (!rest.starts_with(char::is_whitespace)
            || matches!(
                prefix,
                "file" | "data" | "javascript" | "mailto" | "http" | "https" | "blob" | "about"
            ))
    {
        return None;
    }
    Some(
        Url::parse_with_params("https://www.google.com/search", &[("q", s)])
            .ok()?
            .into(),
    )
}
impl Session {
    pub fn load(path: &Path) -> std::io::Result<Self> {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let mut s: Self = serde_json::from_slice(&crate::privacy::protect(&bytes, false)?)?;
        s.history.retain(|e| web(&e.url));
        s.history.truncate(300);
        for t in &mut s.tabs {
            t.group = t.group.min(3);
            if !t.url.is_empty() && !web(&t.url) {
                *t = Entry::default()
            }
        }
        s.bookmarks.retain(|b| web(&b.url));
        if s.tabs.is_empty() {
            s.tabs.push(Entry::default())
        }
        s.active = s.active.min(s.tabs.len() - 1);
        if ![0, 5, 30, 120, 600].contains(&s.delay) {
            s.delay = 120
        }
        if !matches!(s.limit, 0 | 1 | 3 | 6 | 10) {
            s.limit = 3;
        }
        Ok(s)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("tmp");
        // Serialise a redacted snapshot without changing the open tabs.
        let data = if self.restore {
            serde_json::to_vec(self)?
        } else {
            let mut snapshot = serde_json::to_value(self)?;
            snapshot["tabs"] = serde_json::json!([Entry::default()]);
            snapshot["active"] = serde_json::json!(0);
            serde_json::to_vec(&snapshot)?
        };
        use std::io::Write;
        let encrypted = crate::privacy::protect(&data, true)?;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&encrypted)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(tmp, path)
    }
}
pub fn eligible(
    active: bool,
    keep: bool,
    delay: u64,
    age: u64,
    pressure: bool,
    manual: bool,
) -> bool {
    !active && !keep && (manual || (delay > 0 && (age >= delay || (pressure && age >= 10))))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fast_sleep_respects_grace_and_pins() {
        assert!(!eligible(false, false, 5, 4, true, false));
        assert!(eligible(false, false, 5, 5, false, false));
        assert!(!eligible(true, false, 5, 50, true, false));
        assert!(!eligible(false, true, 5, 50, true, false));
    }
    #[test]
    fn urls() {
        assert_eq!(
            destination(" example.com ").unwrap(),
            "https://example.com/"
        );
        assert!(destination("поиск rust").unwrap().contains("+rust"));
        assert!(!web("javascript:alert(1)"));
        assert!(!web("file:///C:/test"));
        assert!(destination("https://user:pass@host/").is_none());
    }
    #[test]
    fn local_paths_and_non_web_schemes_never_become_search_queries() {
        for value in [
            r"C:\My Documents\report.docx",
            r"\\server\share\secret",
            "MAILTO:me@example.com",
            "DaTa:text/plain,private",
            "about:blank",
            "blob:https://example.com/id",
            "custom:secret",
            "https://name:secret@example.com",
            "name:secret@example.com",
            "invalid.host:abc",
            "file:/local folder/test",
            "/home/user/private.txt",
            "a\nb",
        ] {
            assert_eq!(destination(value), None, "{value}");
        }
    }
    #[test]
    fn address_bar_handles_local_development() {
        assert_eq!(
            destination("localhost:8080/a").as_deref(),
            Some("http://localhost:8080/a")
        );
        assert_eq!(
            destination("[::1]:8000").as_deref(),
            Some("http://[::1]:8000/")
        );
        assert_eq!(
            destination("127.0.0.1").as_deref(),
            Some("http://127.0.0.1/")
        );
        assert_eq!(
            destination("example.org:8080/a").as_deref(),
            Some("https://example.org:8080/a")
        );
        assert!(
            destination("rust: примеры")
                .unwrap()
                .starts_with("https://www.google.com/search?")
        );
    }
    #[test]
    fn unloading_current_page_is_opt_in() {
        let session: Session = serde_json::from_str(r#"{"delay":5}"#).unwrap();
        assert!(!session.idle);
        let enabled = Session {
            idle: true,
            ..session
        };
        let saved = serde_json::to_string(&enabled).unwrap();
        assert!(serde_json::from_str::<Session>(&saved).unwrap().idle);
    }
    #[test]
    fn blank_tab_group_survives_restart() {
        let file = std::env::temp_dir().join(format!("lumen-{}-blank.bin", std::process::id()));
        let mut s = Session::default();
        s.tabs[0].group = 3;
        s.save(&file).unwrap();
        let loaded = Session::load(&file).unwrap();
        let _ = std::fs::remove_file(file);
        assert_eq!(loaded.tabs[0].group, 3);
    }
    #[test]
    fn opt_out_does_not_save_open_tabs() {
        let path = std::env::temp_dir().join(format!("lumen-{}-restore.bin", std::process::id()));
        let mut s = Session {
            restore: false,
            ..Default::default()
        };
        s.tabs[0].url = "https://example.com/?secret=sample".into();
        s.bookmarks.push(Entry {
            url: "https://example.org/".into(),
            ..Default::default()
        });
        s.save(&path).unwrap();
        let data = Session::load(&path).unwrap();
        let _ = std::fs::remove_file(path);
        assert!(data.tabs[0].url.is_empty());
        assert!(!data.restore);
        assert_eq!(s.bookmarks, data.bookmarks);
        assert!(!s.tabs[0].url.is_empty());
    }
    #[test]
    fn policy() {
        assert!(!eligible(true, false, 30, 90, true, true));
        assert!(!eligible(false, true, 30, 90, true, true));
        assert!(!eligible(false, false, 0, 500, true, false));
        assert!(!eligible(false, false, 120, 119, false, false));
        assert!(eligible(false, false, 120, 120, false, false));
        assert!(eligible(false, false, 120, 12, true, false));
        assert!(eligible(false, false, 0, 0, false, true));
    }
    #[test]
    fn session() {
        let file = std::env::temp_dir().join(format!("lumen-{}-test.json", std::process::id()));
        let mut s = Session::default();
        s.tabs.push(Entry {
            url: "https://example.org/".into(),
            keep: true,
            ..Default::default()
        });
        s.active = 1;
        s.save(&file).unwrap();
        s.save(&file).unwrap();
        let loaded = Session::load(&file).unwrap();
        assert_eq!(loaded.tabs, s.tabs);
        assert_eq!(loaded.active, 1);
        std::fs::write(&file, b"{").unwrap();
        assert!(Session::load(&file).is_err());
        let _ = std::fs::remove_file(file);
    }
}
