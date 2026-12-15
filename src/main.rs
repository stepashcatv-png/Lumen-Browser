#![windows_subsystem = "windows"]
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};

mod model;
mod native;
mod privacy;
#[cfg(feature = "smoke")]
mod stress;
mod tools;
use model::*;
use serde_json::json;
use std::{
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
    time::{Duration, Instant},
};
use tao::{
    dpi::{LogicalSize, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Window, WindowBuilder},
};
use wry::{
    MemoryUsageLevel, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize as Size},
};
const INPUT_GUARD: &str = include_str!("input_guard.js");
type Proxy = EventLoopProxy<Action>;
mod idle;
use idle::Reason;
enum Action {
    Notice(&'static str),
    Update(String),
    Cmd(String),
    Title(u64, String),
    Address(u64, String),
    Popup(u64, String),
    Checked(u64, u64, bool, Reason),
    Loaded(u64, bool),
}
fn bounds(w: u32, h: u32, top: u32, edge: u32) -> Rect {
    Rect {
        position: PhysicalPosition::new(edge as i32, (top + edge) as i32).into(),
        size: Size::new(w.max(1), h.max(1)).into(),
    }
}
struct Slot {
    view: Option<WebView>,
    id: u64,
    since: Instant,
    ticket: u64,
    busy: bool,
    blocked: bool,
    last_check: Option<Instant>,
}
impl Default for Slot {
    fn default() -> Self {
        Self {
            view: None,
            id: 0,
            since: Instant::now(),
            ticket: 0,
            busy: false,
            blocked: false,
            last_check: None,
        }
    }
}
struct Browser {
    testing: bool,
    private: bool,
    menu: String,
    filter: std::rc::Rc<std::cell::Cell<bool>>,
    ext_active: bool,
    update: String,
    site_ctx: WebContext,
    session: Session,
    path: PathBuf,
    slots: Vec<Slot>,
    closed: Vec<Entry>,
    counter: u64,
    minimized: Option<Instant>,
    panel: bool,
    bar: WebView,
    proxy: Proxy,
    win: Window,
}
impl Browser {
    fn i(&self) -> usize {
        self.session.active
    }
    fn rects(&self) -> (Rect, Rect) {
        let PhysicalSize {
            width: w,
            height: h,
        } = self.win.inner_size();
        // Leave the native resize border outside both WebView child windows.
        let edge = if self.win.is_maximized() {
            0
        } else {
            (4. * self.win.scale_factor()).round() as u32
        };
        let (w, h) = (w.saturating_sub(2 * edge), h.saturating_sub(2 * edge));
        let y = ((if self.panel { 146.0 } else { 94.0 }) * self.win.scale_factor()).round() as u32;
        let home = self.session.tabs[self.i()].url.is_empty();
        (
            bounds(
                w,
                if home || self.slots[self.i()].view.is_none() || !self.menu.is_empty() {
                    h
                } else {
                    y
                },
                0,
                edge,
            ),
            bounds(w, h.saturating_sub(y), y, edge),
        )
    }
    fn layout(&self) {
        if self.win.is_minimized() {
            return;
        }
        let (a, b) = self.rects();
        let _ = self.bar.set_bounds(a);
        if let Some(v) = &self.slots[self.i()].view {
            let _ = v.set_visible(self.menu.is_empty());
            let _ = v.set_bounds(b);
        }
    }
    fn sync(&self) {
        let i = self.i();
        let tasks = if self.menu == "tasks" {
            let mut rows = native::processes(&self.bar);
            if self.ext_active
                && let Some(view) = self.slots.iter().find_map(|s| s.view.as_ref())
            {
                rows.extend(
                    native::processes(view)
                        .into_iter()
                        .filter(|r| r.0 != std::process::id() as i32),
                );
            }
            rows
        } else {
            vec![]
        };
        let info = json!({
            "tasks":tasks,
            "menu":self.menu,
            "light":self.session.light,
            "private":self.private,
            "block":self.session.block,
            "passwords":self.session.passwords,
            "extensions":self.session.extensions,
            "ext_active":self.ext_active,
            "updates":self.session.updates,
            "update":self.update,
            "version":env!("CARGO_PKG_VERSION"),
            "record":self.session.record,
            "restore":self.session.restore,
            "history":if self.menu=="history"{&self.session.history[..]}else{&[]},
            "tabs":self.session.tabs,
            "active":i,
            "idle":self.session.idle,
            "delay":self.session.delay,
            "limit":self.session.limit, "maximized":self.win.is_maximized(),
            "marks":self.session.bookmarks,
            "panel":self.panel,
            "live":self.slots.iter().map(|s|s.view.is_some()).collect::<Vec<_>>(),
            "busy":self.slots.iter().map(|s|s.busy).collect::<Vec<_>>(),
            "blocked":self.slots.iter().map(|s|s.blocked).collect::<Vec<_>>()
        });
        let _ = self
            .bar
            .evaluate_script(&format!("window.render?.({info})"));
        let t = &self.session.tabs[i];
        let title = if t.title.is_empty() {
            if t.url.is_empty() {
                "Новая вкладка"
            } else {
                &t.url
            }
        } else {
            &t.title
        };
        let mode = if self.private {
            " · Инкогнито"
        } else {
            ""
        };
        self.win.set_title(&format!("{title} — Lumen{mode}"));
        #[cfg(feature = "smoke")]
        if std::env::args().any(|a| a == "--load-test" || a == "--stress" || a == "--bench") {
            self.win.set_title(&format!(
                "Lumen test {}/{}",
                self.slots.iter().filter(|s| s.view.is_some()).count(),
                self.slots.len()
            ));
        }
    }
    fn save(&self) {
        if !self.private && self.session.save(&self.path).is_err() {
            self.notice("Не удалось сохранить сессию")
        }
    }
    fn notice(&self, msg: &str) {
        let _ = self
            .bar
            .evaluate_script(&format!("window.notice?.({})", json!(msg)));
    }
    fn focus_url(&self) {
        let _ = self.bar.focus();
        let _ = self.bar.evaluate_script("window.focusUrl?.()");
    }
    fn make(&mut self) -> wry::Result<()> {
        let i = self.i();
        let url = self.session.tabs[i].url.clone();
        if url.is_empty() {
            return Ok(());
        }
        self.counter += 1;
        let id = self.counter;
        let title = self.proxy.clone();
        let popup = self.proxy.clone();
        let load = self.proxy.clone();
        let bounds = self.rects().1;
        let builder = if self.ext_active {
            WebViewBuilder::new_with_web_context(&mut self.site_ctx)
                .with_browser_extensions_enabled(true)
                .with_additional_browser_args("")
        } else {
            WebViewBuilder::new().with_environment(self.bar.environment())
        };
        let web = builder
            .with_incognito(self.private)
            .with_general_autofill_enabled(false)
            .with_bounds(bounds)
            .with_navigation_handler(|u| web(&u))
            .with_new_window_req_handler(move |u, _| {
                if web(&u) {
                    let _ = popup.send_event(Action::Popup(id, u));
                }
                wry::NewWindowResponse::Deny
            })
            .with_document_title_changed_handler(move |t| {
                let _ = title.send_event(Action::Title(id, t));
            })
            .with_on_page_load_handler(move |e, _| {
                let _ = load.send_event(Action::Loaded(
                    id,
                    matches!(e, wry::PageLoadEvent::Finished),
                ));
            })
            .with_initialization_script(INPUT_GUARD)
            .build_as_child(&self.win)?;
        if self.private && !native::inprivate(&web) {
            return Err(wry::Error::Io(std::io::Error::other(
                "InPrivate unavailable",
            )));
        }
        native::passwords(&web, !self.private && self.session.passwords)
            .map_err(std::io::Error::other)?;
        native::harden(&web).map_err(std::io::Error::other)?;
        native::filter(&web, self.filter.clone()).map_err(std::io::Error::other)?;
        native::wire(&web, self.proxy.clone(), Some(id)).map_err(std::io::Error::other)?;
        web.load_url(&url)?;
        self.slots[i] = Slot {
            view: Some(web),
            id,
            busy: true,
            ..Default::default()
        };
        Ok(())
    }
    fn hide(&mut self) {
        let i = self.i();
        let s = &mut self.slots[i];
        s.since = Instant::now();
        s.ticket += 1;
        if let Some(v) = &s.view {
            let _ = v.set_visible(false);
            let _ = v.set_memory_usage_level(MemoryUsageLevel::Low);
        }
    }
    fn show(&mut self, i: usize) {
        self.menu.clear();
        self.session.active = i;
        self.slots[i].ticket += 1;
        self.slots[i].blocked = false;
        self.slots[i].last_check = None;
        if self.slots[i].view.is_none() && self.make().is_err() {
            self.notice("Не удалось открыть страницу")
        }
        self.layout();
        if let Some(v) = &self.slots[i].view {
            let _ = v.set_memory_usage_level(self.memory_target());
            if self.win.is_minimized() {
                let _ = v.set_visible(false);
            } else {
                let _ = v.focus();
            }
        }
        self.sync();
        if self.session.tabs[i].url.is_empty() {
            self.focus_url()
        }
        self.save();
    }
    fn open(&mut self, t: Entry) {
        self.hide();
        let idx = self.slots.len();
        self.slots.push(Slot::default());
        self.session.tabs.push(t);
        self.show(idx);
    }
    fn close(&mut self, n: usize) {
        if n >= self.slots.len() {
            return;
        }
        let i = self.i();
        self.slots.remove(n);
        let old = self.session.tabs.remove(n);
        if !old.url.is_empty() {
            if self.closed.len() == 20 {
                self.closed.remove(0);
            }
            self.closed.push(old);
        }
        if self.slots.is_empty() {
            self.slots.push(Slot::default());
            self.session.tabs.push(Entry::default());
        }
        if n != i {
            self.session.active = i - usize::from(n < i);
            self.sync();
            self.save();
        } else {
            self.show(i.min(self.slots.len() - 1))
        }
    }
    fn navigate(&mut self, url: String) {
        let i = self.i();
        if let Some(v) = &self.slots[i].view {
            if v.load_url(&url).is_err() {
                self.notice("Не удалось открыть адрес");
                return;
            }
            let _ = v.focus();
        } else {
            self.session.tabs[i].url = url;
            self.show(i)
        }
    }
    fn sweep(&mut self, manual: bool) {
        let count = self.slots.iter().filter(|s| s.view.is_some()).count();
        let i = self.i();
        let mut checked = false;
        if !manual
            && (self.session.delay == 0 || count == usize::from(self.slots[i].view.is_some()))
        {
            return;
        }
        let mut budget = if self.session.limit == 0 {
            0
        } else {
            count.saturating_sub(self.session.limit)
        };
        let mut order: Vec<_> = (0..self.slots.len()).collect();
        order.sort_by_key(|&n| self.slots[n].since);
        for n in order {
            let s = &mut self.slots[n];
            let Some(v) = &s.view else { continue };
            if !eligible(
                i == n,
                self.session.tabs[n].keep,
                self.session.delay,
                s.since.elapsed().as_secs(),
                budget > 0,
                manual,
            ) {
                continue;
            }
            // Avoid waking a protected background renderer every five seconds.
            if s.busy
                || (!manual
                    && s.blocked
                    && s.last_check
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(60)))
            {
                continue;
            }
            s.last_check = Some(Instant::now());
            checked = true;
            if native::audio(v) {
                s.blocked = true;
                continue;
            }
            // The timeout is independent of the soft limit. Avoid discarding
            // recent pages once enough old ones have been scheduled.
            budget = budget.saturating_sub(1);
            s.ticket += 1;
            let ticket = s.ticket;
            let id = s.id;
            let tx = self.proxy.clone();
            if v.evaluate_script_with_callback(include_str!("can_sleep.js"), move |res| {
                let _ = tx.send_event(Action::Checked(
                    id,
                    ticket,
                    res == "true",
                    Reason::Background,
                ));
            })
            .is_err()
            {
                s.blocked = true;
            }
        }
        if manual {
            self.notice(if checked {
                "Проверка фоновых вкладок…"
            } else {
                "Нет вкладок для выгрузки"
            })
        }
        if checked {
            self.sync()
        }
    }
    fn find(&self, id: u64) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.id == id && s.view.is_some())
    }
    fn action(&mut self, a: Action) {
        match a {
            Action::Notice(msg) => self.notice(msg),
            Action::Update(msg) => {
                self.update = msg;
                self.sync()
            }
            Action::Cmd(c) => self.command(&c),
            Action::Title(id, t) => {
                if let Some(n) = self.find(id) {
                    let title: String = t.chars().take(180).collect();
                    if self.session.tabs[n].title == title {
                        return;
                    }
                    self.session.tabs[n].title = title;
                    self.sync()
                }
            }
            Action::Address(id, u) => {
                if let Some(n) = self.find(id)
                    && web(&u)
                {
                    self.session.tabs[n].url = u;
                    self.slots[n].ticket += 1;
                    self.sync();
                    self.save();
                }
            }
            Action::Loaded(id, done) => {
                if let Some(n) = self.find(id) {
                    self.slots[n].busy = !done;
                    if !done {
                        self.slots[n].ticket += 1;
                        self.slots[n].blocked = false;
                    }
                    self.sync();
                    if done {
                        if self.session.record && !self.private {
                            let entry = self.session.tabs[n].clone();
                            if web(&entry.url) {
                                self.session.history.retain(|t| t.url != entry.url);
                                self.session.history.insert(0, entry);
                                self.session.history.truncate(300);
                            }
                        }
                        self.save()
                    }
                }
            }
            Action::Popup(id, u) => {
                if self.find(id) == Some(self.i()) {
                    self.open(Entry {
                        url: u,
                        ..Default::default()
                    })
                }
            }
            Action::Checked(id, ticket, ok, reason) => {
                if let Some(n) = self.find(id)
                    && match reason {
                        Reason::Background => n != self.i(),
                        Reason::Current => n == self.i(),
                        Reason::Minimized => {
                            n == self.i() && self.session.idle && self.win.is_minimized()
                        }
                    }
                    && self.slots[n].ticket == ticket
                    && !self.slots[n].busy
                    && !self.session.tabs[n].keep
                {
                    let s = &mut self.slots[n];
                    if ok && !native::audio(s.view.as_ref().unwrap()) {
                        *s = Slot::default();
                        if n == self.i() {
                            self.layout()
                        }
                    } else {
                        s.blocked = true;
                        if reason == Reason::Current {
                            self.notice("Страница защищена от выгрузки")
                        }
                    }
                    self.sync()
                }
            }
        }
    }
    fn command(&mut self, c: &str) {
        let i = self.i();
        let len = self.slots.len();
        let (cmd, arg) = c.split_once(':').unwrap_or((c, ""));
        let n = arg.parse::<usize>().unwrap_or(usize::MAX);
        if !self.menu.is_empty()
            && matches!(
                cmd,
                "focus" | "go" | "tab" | "back" | "forward" | "refresh" | "home" | "panel"
            )
        {
            self.menu.clear();
            self.layout();
            self.sync();
        }
        match cmd {
            #[cfg(feature = "smoke")]
            "test-restore" => self.win.set_minimized(false),
            #[cfg(feature = "smoke")]
            "test-finish" => {
                let _ = self.proxy.send_event(Action::Cmd(format!(
                    "smoke:live={} minimized={} busy={} title={}",
                    self.slots[i].view.is_some(),
                    self.win.is_minimized(),
                    self.slots[i].busy,
                    self.session.tabs[i].title
                )));
            }
            #[cfg(feature = "smoke")]
            "start-smoke" => {
                if self.testing && std::env::args().any(|a| a == "--load-test") {
                    self.command("idle:on");
                    self.navigate(format!("http://127.0.0.1:{}/load", stress::serve()));
                    let tx = self.proxy.clone();
                    std::thread::spawn(move || {
                        for (delay, cmd) in [
                            (12, "minimize"),
                            (44, "test-restore"),
                            (3, "refresh"),
                            (5, "test-finish"),
                        ] {
                            std::thread::sleep(Duration::from_secs(delay));
                            let _ = tx.send_event(Action::Cmd(cmd.into()));
                        }
                    });
                    return;
                }
                if std::env::args().any(|a| a == "--stress") {
                    let _ = self.bar.evaluate_script(&stress::script());
                    return;
                }
                let script = if std::env::args().any(|a| a == "--sites") {
                    include_str!("sites.js")
                } else if std::env::args().any(|a| a == "--bench") {
                    include_str!("bench.js")
                } else {
                    include_str!("smoke.js")
                };
                let _ = self.bar.evaluate_script(script);
            }
            #[cfg(feature = "smoke")]
            "sample" => {
                if let Some(view) = &self.slots[i].view {
                    let proxy = self.proxy.clone();
                    let seq = n;
                    let _ = view.evaluate_script_with_callback(
                        include_str!("sample.js"),
                        move |value| {
                            let _ = proxy.send_event(Action::Cmd(format!(
                                "report:{{\"seq\":{seq},\"value\":{value}}}"
                            )));
                        },
                    );
                }
            }
            #[cfg(feature = "smoke")]
            "report" => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(arg) {
                    let _ = self.bar.evaluate_script(&format!("window.sample={v}"));
                }
            }
            "ready" => {
                self.sync();
                if self.session.tabs[i].url.is_empty() {
                    self.focus_url()
                }
            }
            "drag" => {
                let _ = self.win.drag_window();
            }
            "minimize" => self.win.set_minimized(true),
            "maximize" => self.win.set_maximized(!self.win.is_maximized()),
            "limit" if matches!(n, 1 | 3 | 6 | 10 | 0) => {
                self.session.limit = n;
                for slot in &mut self.slots {
                    slot.ticket += 1
                }
                self.sync();
                self.save()
            }
            "focus" => self.focus_url(),
            "go" => {
                if let Some(url) = destination(arg) {
                    self.navigate(url)
                } else {
                    self.notice("Введите адрес HTTP или HTTPS")
                }
            }
            "new" => self.open(Entry::default()),
            "home" => {
                if !self.session.tabs[i].url.is_empty() {
                    self.open(Entry::default())
                } else {
                    self.focus_url()
                }
            }
            "undo" => {
                if let Some(t) = self.closed.pop() {
                    self.open(t)
                } else {
                    self.notice("Нет закрытых вкладок")
                }
            }
            "close" => self.close(if arg.is_empty() { i } else { n }),
            "tab" | "prev" | "next" => {
                let target = match cmd {
                    "prev" => (i + len - 1) % len,
                    "next" => (i + 1) % len,
                    _ => n,
                };
                if target < len && target != i {
                    self.hide();
                    self.show(target)
                }
            }
            "back" | "forward" | "refresh" => {
                if let Some(v) = &self.slots[i].view {
                    let _ = match cmd {
                        "back" => v.go_back(),
                        "forward" => v.go_forward(),
                        _ => v.reload(),
                    };
                } else if cmd == "refresh" {
                    self.show(i)
                }
            }
            "panel" => {
                self.panel = !self.panel;
                self.layout();
                self.sync()
            }
            "idle" => {
                self.session.idle = arg == "on" || (arg.is_empty() && !self.session.idle);
                self.slots[i].ticket += 1;
                self.save();
                self.sync()
            }
            "park" => self.check_current(Reason::Current),
            "sweep" => self.sweep(true),
            "delay" if [0, 5, 30, 120, 600].contains(&n) => {
                self.session.delay = n as u64;
                if let Some(v) = &self.slots[i].view {
                    let _ = v.set_memory_usage_level(self.memory_target());
                }
                for s in &mut self.slots {
                    s.ticket += 1;
                }
                self.sync();
                self.save()
            }
            "keep" => {
                let t = &mut self.session.tabs[i];
                t.keep = !t.keep;
                self.sync();
                self.save()
            }
            "bookmark" => {
                let t = &self.session.tabs[i];
                if !t.url.is_empty() {
                    if let Some(n) = self.session.bookmarks.iter().position(|b| b.url == t.url) {
                        self.session.bookmarks.remove(n);
                    } else {
                        self.session.bookmarks.push(t.clone());
                    }
                    self.sync();
                    self.save();
                }
            }
            "remove" if n < self.session.bookmarks.len() => {
                self.session.bookmarks.remove(n);
                self.sync();
                self.save()
            }
            _ => self.tools(cmd, arg),
        }
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA")?).join("Lumen");
    let private = std::env::args().any(|a| a == "--private");
    let testing = std::env::args().any(|a| a == "--test-profile");
    let root = if testing { root.join("Tests-v2") } else { root };
    #[cfg(feature = "smoke")]
    let root = root.join(format!("Smoke-{}", std::process::id()));
    let root = if private { root.join("Private") } else { root };
    std::fs::create_dir_all(&root)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .share_mode(0)
        .open(root.join("window.lock"))?;
    let path = root.join("session.bin");
    let session = if private {
        Session::default()
    } else {
        match Session::load(&path) {
            Ok(session) => session,
            Err(e) => {
                let backup = root.join(format!(
                    "unreadable-{}-{}.bin",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_secs()
                ));
                if !tools::confirm(
                    "Не удалось прочитать сохранённую сессию. Сохранить исходный файл под именем unreadable-… в папке профиля и запустить Lumen с новыми настройками? При отказе файлы останутся без изменений.",
                ) {
                    return Ok(());
                }
                if backup.exists() {
                    return Err(e.into());
                }
                std::fs::rename(&path, backup)?;
                Session::default()
            }
        }
    };
    let events = EventLoopBuilder::<Action>::with_user_event().build();
    let icon = tao::window::Icon::from_resource(1, Some(PhysicalSize::new(32, 32)))?;
    let large = tao::window::Icon::from_resource(1, Some(PhysicalSize::new(64, 64)))?;
    let win = WindowBuilder::new()
        .with_window_icon(Some(icon))
        .with_taskbar_icon(Some(large))
        .with_decorations(false)
        .with_undecorated_shadow(true)
        .with_background_color((16, 21, 25, 255))
        .with_title("Lumen")
        .with_inner_size(LogicalSize::new(1200., 800.))
        .with_min_inner_size(LogicalSize::new(640., 360.))
        .build(&events)?;
    let mut ctx = WebContext::new(Some(root.join("WebView")));
    let proxy = events.create_proxy();
    let send = proxy.clone();
    let bar = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_additional_browser_args("")
        .with_incognito(private)
        .with_general_autofill_enabled(false)
        .with_navigation_handler({
            let first = std::cell::Cell::new(true);
            move |s| first.replace(false) && (s == "about:blank" || s.starts_with("data:text/html"))
        })
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_default_context_menus(false)
        .with_devtools(false)
        .with_background_color((21, 25, 30, 255))
        .with_ipc_handler(move |req| {
            let _ = send.send_event(Action::Cmd(req.into_body()));
        })
        .with_html(include_str!("bar.html"))
        .build_as_child(&win)?;
    if private && !native::inprivate(&bar) {
        return Err("InPrivate unavailable".into());
    }
    let _ = bar.set_memory_usage_level(MemoryUsageLevel::Low);
    native::passwords(&bar, false)?;
    native::wire(&bar, proxy.clone(), None)?;
    let slots = (0..session.tabs.len()).map(|_| Slot::default()).collect();
    if session.updates && !private {
        tools::check(proxy.clone());
    }
    let mut app = Browser {
        testing,
        private,
        menu: String::new(),
        ext_active: session.extensions && !private,
        update: String::new(),
        site_ctx: WebContext::new(Some(root.join("ExtensionSites"))),
        filter: std::rc::Rc::new(std::cell::Cell::new(session.block)),
        session,
        path,
        slots,
        closed: vec![],
        counter: 0,
        minimized: None,
        panel: false,
        bar,
        proxy,
        win,
    };
    app.show(app.i());
    #[cfg(feature = "smoke")]
    {
        let tx = app.proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            let _ = tx.send_event(Action::Cmd("start-smoke".into()));
        });
    }
    let mut tick = Instant::now() + Duration::from_secs(5);
    events.run(move |e, _, flow| {
        let _keep = (&ctx, &lock);
        match e {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                app.save();
                *flow = ControlFlow::Exit;
                return;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                app.window_state();
                app.layout();
                let _ = app.bar.evaluate_script(&format!(
                    "window.setMaximized?.({})",
                    app.win.is_maximized()
                ));
            }
            Event::UserEvent(Action::Cmd(ref cmd)) if cmd == "quit" => {
                app.save();
                *flow = ControlFlow::Exit;
                return;
            }
            #[cfg(feature = "smoke")]
            Event::UserEvent(Action::Cmd(ref c)) if c.starts_with("smoke:") => {
                std::fs::write(root.join("result.txt"), c).unwrap();
                *flow = ControlFlow::Exit;
                return;
            }
            Event::UserEvent(a) => app.action(a),
            _ => {}
        }
        if Instant::now() >= tick {
            tick = Instant::now() + Duration::from_secs(5);
            if app.menu == "tasks" && !app.win.is_minimized() {
                app.sync()
            }
            app.window_state();
            if app.session.idle && app.minimized.is_some_and(|t| t.elapsed().as_secs() >= 30) {
                app.check_current(Reason::Minimized);
            }
            app.sweep(false)
        }
        *flow = ControlFlow::WaitUntil(tick);
    });
}
fn main() {
    // Installer probe: do not open a window, access a profile or contact the network.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--check-runtime")
    {
        let available = wry::webview_version().is_ok_and(|v| {
            v.split('.')
                .next()
                .and_then(|major| major.parse::<u32>().ok())
                .is_some_and(|major| major > 0)
        });
        std::process::exit(if available { 0 } else { 20 });
    }
    if let Err(e) = run() {
        use windows::{
            Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
            core::HSTRING,
        };
        let message = if e
            .downcast_ref::<std::io::Error>()
            .is_some_and(|io| io.raw_os_error() == Some(32))
        {
            "Lumen уже запущен. Переключитесь на открытое окно.".to_string()
        } else {
            format!("Не удалось открыть Lumen. {e}")
        };
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(message),
                &HSTRING::from("Lumen"),
                MB_ICONERROR,
            );
        }
    }
}
