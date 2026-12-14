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
    pub light: bool,
    pub block: bool,
    pub passwords: bool,
    pub extensions: bool,
    pub updates: bool,
    pub tabs: Vec<Entry>,
    pub active: usize,
    pub delay: u64,
    pub bookmarks: Vec<Entry>,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            tabs: vec![Entry::default()],
            history: vec![],
            record: false,
            light: false,
            block: true,
            passwords: false,
            extensions: false,
            updates: false,
            active: 0,
            delay: 120,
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
pub fn destination(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() || s.len() > 16384 {
        return None;
    }
    if s.contains("://") {
        return web(s).then(|| Url::parse(s).unwrap().to_string());
    }
    if !s.contains(char::is_whitespace)
        && (s.contains('.') || s.starts_with("localhost") || s.starts_with('['))
    {
        let scheme =
            if s.starts_with("localhost:") || s == "localhost" || s.starts_with("127.0.0.1:") {
                "http"
            } else {
                "https"
            };
        let address = format!("{scheme}://{s}");
        if web(&address) {
            return Some(Url::parse(&address).unwrap().to_string());
        }
    }
    if s.starts_with("file:")
        || s.starts_with("data:")
        || s.starts_with("javascript:")
        || s.contains('@') && !s.contains(char::is_whitespace)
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
        if !path.exists() {
            return Ok(Self::default());
        }
        let bytes = std::fs::read(path)?;
        let mut s: Self = serde_json::from_slice(&crate::privacy::protect(&bytes, false)?)?;
        s.history.retain(|e| web(&e.url));
        s.history.truncate(300);
        for t in &mut s.tabs {
            t.group = t.group.min(3);
            if !web(&t.url) {
                *t = Entry::default()
            }
        }
        s.bookmarks.retain(|b| web(&b.url));
        if s.tabs.is_empty() {
            s.tabs.push(Entry::default())
        }
        s.active = s.active.min(s.tabs.len() - 1);
        if ![0, 30, 120, 600].contains(&s.delay) {
            s.delay = 120
        }
        Ok(s)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tmp = path.with_extension("tmp");
        std::fs::write(
            &tmp,
            crate::privacy::protect(&serde_json::to_vec(self)?, true)?,
        )?;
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
