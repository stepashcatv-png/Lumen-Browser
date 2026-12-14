use crate::{Action, Proxy};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, Microsoft::Web::WebView2::Win32::*,
    SourceChangedEventHandler, take_pwstr,
};
use windows::{
    Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT},
    core::{BOOL, Interface, PWSTR},
};
use wry::{WebView, WebViewExtWindows};
pub fn audio(view: &WebView) -> bool {
    unsafe {
        let mut value = BOOL::default();
        let Ok(v) = view.webview().cast::<ICoreWebView2_8>() else {
            return true;
        };
        v.IsDocumentPlayingAudio(&mut value).is_err() || value.as_bool()
    }
}
pub fn wire(view: &WebView, proxy: Proxy, id: Option<u64>) -> windows::core::Result<()> {
    unsafe {
        let mut token = 0;
        if let Some(id) = id {
            let send = proxy.clone();
            view.webview().add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |source, _| {
                    if let Some(source) = source {
                        let mut uri = PWSTR::null();
                        source.Source(&mut uri)?;
                        let _ = send.send_event(Action::Address(id, take_pwstr(uri)));
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
        view.controller().add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(a) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                a.KeyEventKind(&mut kind)?;
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                {
                    return Ok(());
                }
                let mut k = 0;
                a.VirtualKey(&mut k)?;
                let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                let alt = GetKeyState(VK_MENU.0 as i32) < 0;
                let cmd = match (ctrl, alt, k) {
                    (true, false, 78) if shift => "private",
                    (true, false, 72) => "menu:history",
                    (true, false, 74) => "downloads",
                    (true, false, 84) if shift => "undo",
                    (true, false, 84) => "new",
                    (true, false, 87) => "close",
                    (true, false, 76) => "focus",
                    (true, false, 68) => "bookmark",
                    (true, false, 82) | (false, false, 116) => "refresh",
                    (true, false, 9) if shift => "prev",
                    (true, false, 9) => "next",
                    (false, true, 37) => "back",
                    (false, true, 39) => "forward",
                    (false, true, 36) => "home",
                    _ => return Ok(()),
                };
                a.SetHandled(true)?;
                let _ = proxy.send_event(Action::Cmd(cmd.into()));
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}
pub fn downloads(view: &WebView) -> windows::core::Result<()> {
    unsafe {
        view.webview()
            .cast::<ICoreWebView2_9>()?
            .OpenDefaultDownloadDialog()
    }
}
pub fn passwords(view: &WebView, allow: bool) -> windows::core::Result<()> {
    unsafe {
        view.webview()
            .Settings()?
            .cast::<ICoreWebView2Settings4>()?
            .SetIsPasswordAutosaveEnabled(allow)
    }
}
pub fn inprivate(view: &WebView) -> bool {
    unsafe {
        let mut value = BOOL::default();
        let Ok(profile) = view
            .webview()
            .cast::<ICoreWebView2_13>()
            .and_then(|v| v.Profile())
        else {
            return false;
        };
        profile.IsInPrivateModeEnabled(&mut value).is_ok() && value.as_bool()
    }
}
pub fn filter(
    view: &WebView,
    enabled: std::rc::Rc<std::cell::Cell<bool>>,
) -> windows::core::Result<()> {
    use windows::core::w;
    unsafe {
        let v = view.webview();
        let env = view.environment();
        for domain in crate::privacy::DOMAINS {
            let pattern = windows::core::HSTRING::from(format!("*{domain}*"));
            v.AddWebResourceRequestedFilter(&pattern, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        }
        let mut token = 0;
        v.add_WebResourceRequested(
            &webview2_com::WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                if !enabled.get() {
                    return Ok(());
                }
                if let Some(args) = args {
                    let mut p = PWSTR::null();
                    args.Request()?.Uri(&mut p)?;
                    let uri = take_pwstr(p);
                    if crate::privacy::blocked(&uri) {
                        let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
                        args.ResourceContext(&mut context)?;
                        if context != COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                            let response = env.CreateWebResourceResponse(
                                None,
                                403,
                                w!("Blocked by Lumen"),
                                w!("Cache-Control: no-store"),
                            )?;
                            args.SetResponse(&response)?;
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )
    }
}
pub fn processes(view: &WebView) -> Vec<(i32, String, usize)> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::{ProcessStatus::*, Threading::*},
    };
    let mut rows = vec![];
    let mut add = |id: i32, label: &str| unsafe {
        if let Ok(p) = OpenProcess(
            PROCESS_QUERY_INFORMATION | PROCESS_VM_READ,
            false,
            id as u32,
        ) {
            let mut m = PROCESS_MEMORY_COUNTERS::default();
            let size = std::mem::size_of_val(&m) as u32;
            if GetProcessMemoryInfo(p, &mut m, size).is_ok() {
                rows.push((id, label.into(), m.WorkingSetSize / 1048576));
            }
            let _ = CloseHandle(p);
        }
    };
    unsafe {
        add(std::process::id() as i32, "Lumen");
        if let Ok(items) = view
            .environment()
            .cast::<ICoreWebView2Environment8>()
            .and_then(|e| e.GetProcessInfos())
        {
            let mut count = 0;
            let _ = items.Count(&mut count);
            for n in 0..count {
                if let Ok(item) = items.GetValueAtIndex(n) {
                    let mut pid = 0;
                    let mut kind = COREWEBVIEW2_PROCESS_KIND_BROWSER;
                    let _ = item.ProcessId(&mut pid);
                    let _ = item.Kind(&mut kind);
                    add(
                        pid,
                        match kind {
                            COREWEBVIEW2_PROCESS_KIND_BROWSER => "WebView2",
                            COREWEBVIEW2_PROCESS_KIND_RENDERER => "Страница",
                            COREWEBVIEW2_PROCESS_KIND_GPU => "Графика",
                            _ => "Служба",
                        },
                    );
                }
            }
        }
    }
    rows
}
pub fn extension(view: &WebView, dir: &std::path::Path, tx: Proxy) -> windows::core::Result<()> {
    unsafe {
        let profile = view
            .webview()
            .cast::<ICoreWebView2_13>()?
            .Profile()?
            .cast::<ICoreWebView2Profile7>()?;
        let handler = webview2_com::ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
            move |_, ext| {
                let _ = tx.send_event(Action::Notice(if ext.is_some() {
                    "Расширение установлено"
                } else {
                    "Не удалось установить расширение"
                }));
                Ok(())
            },
        ));
        profile.AddBrowserExtension(&windows::core::HSTRING::from(dir.as_os_str()), &handler)
    }
}
pub fn harden(view: &WebView) -> windows::core::Result<()> {
    unsafe {
        let settings = view.webview().Settings()?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsWebMessageEnabled(false)?;
        settings
            .cast::<ICoreWebView2Settings8>()?
            .SetIsReputationCheckingRequired(true)
    }
}
