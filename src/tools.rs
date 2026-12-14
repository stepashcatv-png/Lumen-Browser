use crate::{Action, Browser, Entry, Proxy, model::web, native};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use std::time::Duration;
pub(crate) fn confirm(message: &str) -> bool {
    MessageDialog::new()
        .set_title("Lumen")
        .set_description(message)
        .set_buttons(MessageButtons::YesNo)
        .show()
        == MessageDialogResult::Yes
}
pub fn check(tx: Proxy) {
    std::thread::spawn(move || {
        let result = (|| -> Option<String> {
            let config = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(12)))
                .max_redirects(0)
                .build();
            let mut reply = ureq::Agent::new_with_config(config)
                .get("https://api.github.com/repos/stepashcatv-png/Lumen-Browser/releases/latest")
                .header("User-Agent", "Lumen-Browser")
                .call()
                .ok()?;
            let text = reply
                .body_mut()
                .with_config()
                .limit(256 * 1024)
                .read_to_string()
                .ok()?;
            let data: serde_json::Value = serde_json::from_str(&text).ok()?;
            let next =
                semver::Version::parse(data["tag_name"].as_str()?.trim_start_matches('v')).ok()?;
            let current = semver::Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
            Some(if next > current {
                format!("Доступна версия {next}")
            } else {
                "Установлена последняя версия".into()
            })
        })();
        let _ = tx.send_event(Action::Update(
            result.unwrap_or_else(|| "Не удалось проверить GitHub".into()),
        ));
    });
}
impl Browser {
    pub fn tools(&mut self, cmd: &str, arg: &str) {
        let i = self.i();
        match cmd {
            "menu" => {
                if !["settings", "history", "tasks", ""].contains(&arg) {
                    return;
                }
                self.menu = arg.into();
                self.layout();
                if self.menu.is_empty() {
                    if let Some(v) = &self.slots[i].view {
                        let _ = v.focus();
                    }
                } else {
                    let _ = self.bar.focus();
                }
            }
            "private" if !self.private => {
                if let Ok(exe) = std::env::current_exe() {
                    let mut child = std::process::Command::new(exe);
                    child.arg("--private");
                    if self.testing {
                        child.arg("--test-profile");
                    }
                    if child.spawn().is_err() {
                        self.notice("Не удалось открыть приватное окно")
                    }
                }
            }
            "downloads" => {
                self.menu.clear();
                self.layout();
                if native::downloads(self.slots[i].view.as_ref().unwrap_or(&self.bar)).is_err() {
                    self.notice("Загрузки недоступны")
                }
            }
            "theme" => self.session.light = !self.session.light,
            "block" => {
                self.session.block = !self.session.block;
                self.filter.set(self.session.block)
            }
            "restore" if !self.private => self.session.restore = !self.session.restore,
            "record" if !self.private => self.session.record = !self.session.record,
            "clearhistory" => {
                self.session.history.clear();
                self.closed.clear();
            }
            "forget" => {
                if let Ok(n) = arg.parse::<usize>()
                    && n < self.session.history.len()
                {
                    self.session.history.remove(n);
                }
            }
            "passwords" if !self.private => {
                self.session.passwords = !self.session.passwords;
                for v in self.slots.iter().filter_map(|s| s.view.as_ref()) {
                    let _ = native::passwords(v, self.session.passwords);
                }
            }
            "extensions" if !self.private => {
                if self.session.extensions
                    || confirm(
                        "Расширения могут читать и менять данные сайтов. Включить поддержку со следующего запуска?",
                    )
                {
                    self.session.extensions = !self.session.extensions;
                    self.notice("Изменения вступят в силу после перезапуска")
                }
            }
            "install" if !self.private && self.ext_active && self.session.extensions => {
                if let Some(view) = self.slots[i].view.as_ref() {
                    if let Some(dir) = FileDialog::new()
                        .set_title("Выберите папку распакованного расширения")
                        .pick_folder()
                    {
                        if !dir.join("manifest.json").is_file() {
                            self.notice("В папке нет manifest.json")
                        } else if confirm(
                            "Установить это локальное расширение? Расширения могут получить доступ к содержимому сайтов и личным данным.",
                        ) && native::extension(view, &dir, self.proxy.clone()).is_err()
                        {
                            self.notice("Расширение не поддерживается")
                        }
                    }
                } else {
                    self.notice("Сначала откройте сайт в этой вкладке")
                }
            }
            "auto" if !self.private => {
                self.session.updates = !self.session.updates;
                if self.session.updates {
                    check(self.proxy.clone())
                }
            }
            "check" if !self.private => {
                self.update = "Проверяем GitHub…".into();
                check(self.proxy.clone())
            }
            "sync" if !self.private => self.merge(),
            "group" => {
                if let Ok(g @ 0..=3) = arg.parse::<u8>() {
                    self.session.tabs[i].group = g;
                }
            }
            "move" => {
                if let Some((a, b)) = arg.split_once(',')
                    && let (Ok(a), Ok(b)) = (a.parse::<usize>(), b.parse::<usize>())
                    && a < self.slots.len()
                    && b < self.slots.len()
                {
                    let slot = self.slots.remove(a);
                    self.slots.insert(b, slot);
                    let t = self.session.tabs.remove(a);
                    self.session.tabs.insert(b, t);
                    self.session.active = moved(i, a, b);
                }
            }
            _ => return,
        }
        self.sync();
        self.save();
    }
    fn merge(&mut self) {
        if !confirm(
            "Выберите общую папку для синхронизации закладок. Файл lumen-bookmarks.json содержит адреса и названия в открытом виде. Все, у кого есть доступ к папке, смогут их прочитать и изменить. Продолжить?",
        ) {
            return;
        }
        let Some(dir) = FileDialog::new().pick_folder() else {
            return;
        };
        let file = dir.join("lumen-bookmarks.json");
        let mut marks = self.session.bookmarks.clone();
        let result = (|| -> std::io::Result<()> {
            if file.exists() {
                if file.metadata()?.len() > 2_000_000 {
                    return Err(std::io::Error::other("size"));
                }
                let entries: Vec<Entry> = serde_json::from_slice(&std::fs::read(&file)?)?;
                for e in entries {
                    if web(&e.url) && !marks.iter().any(|b| b.url == e.url) {
                        marks.push(e)
                    }
                }
            }
            let data = serde_json::to_vec_pretty(&marks)?;
            if data.len() > 2_000_000 {
                return Err(std::io::Error::other("size"));
            }
            let tmp = dir.join(format!("lumen-bookmarks-{}.tmp", std::process::id()));
            use std::io::Write;
            let mut out = std::fs::File::create_new(&tmp)?;
            out.write_all(&data)?;
            out.sync_all()?;
            drop(out);
            std::fs::rename(tmp, file)
        })();
        if result.is_ok() {
            self.session.bookmarks = marks;
            self.notice("Закладки объединены")
        } else {
            self.notice("Не удалось объединить закладки")
        }
    }
}
fn moved(i: usize, a: usize, b: usize) -> usize {
    if i == a {
        b
    } else if a < i && i <= b {
        i - 1
    } else if b <= i && i < a {
        i + 1
    } else {
        i
    }
}
#[test]
fn moving_preserves_focus() {
    for i in 0..5 {
        for a in 0..5 {
            for b in 0..5 {
                let mut items = vec![0, 1, 2, 3, 4];
                let t = items.remove(a);
                items.insert(b, t);
                assert_eq!(items[moved(i, a, b)], i);
            }
        }
    }
}
