//! `MVIEWER2.EXE`, Revival's help opener (the stand-in viewer, and
//! Revival's own manual window). Install
//! step 11 puts it in the game's `MANUAL` folder under the name of the disc's 16-bit viewer, which
//! Windows 10 and 11 cannot run, so the game's own help calls (Help > Contents and Get Help, a
//! Bioderm's right-click, Strategy Tips, Walkthrough) find it. The launcher's Game manual button
//! runs it too, with no arguments (Contents).
//!
//! What it does:
//! 1. reads the topic from the game's command line `MVIEWER2 -i <topic> <file>.MVB`
//!    ([`helpmap::topic_from_command_line`]; no `-i` or no arguments: `Contents`) and maps it to a
//!    page ([`helpmap::page_for`]) through the topic names install step 11 read from the player's
//!    game and wrote beside it ([`helpmap::TOPICS_NAME`]; missing: the contents page);
//! 2. reads the manual setting from `launcher.toml`, two folders above its own
//!    ([`settings::manual_for_opener`]; missing or unreadable: Revival's window, the default);
//! 3. tries the routes for that choice in turn ([`helpmap::routes`]: Revival's window, then the
//!    help viewer, then online; or, with the online manual chosen, the browser first, then the
//!    other two):
//!    - **Revival's window**: when a manual window is already open (class `RevivalManual`), sends
//!      it the page with `WM_COPYDATA` and exits; otherwise loads `WebView2Loader.dll` from its
//!      own folder by full path (never linked, so the opener starts without it), opens a window
//!      on the unpacked page `pages\<page>#<anchor>` and stays until the window is closed. Only
//!      pages inside `pages\` load there; `http(s)` links open in the browser; anything else is
//!      refused ([`helpmap::nav_action`]). Scripts and developer tools are off;
//!    - **the help viewer**: closes an earlier help window, then starts `%SystemRoot%\hh.exe` with
//!      `ms-its:<help file>::/<page>` ([`helpmap::open_page`]);
//!    - **online**: the web manual ([`credits::MANUAL_URL`]) in the browser; "fails" means the
//!      browser could not be started (a browser with no internet shows its own error page, which
//!      the opener cannot see).
//!
//! No message box: the game is full-screen. It never reads the registry and never touches the
//! network itself (WebView2 is given only local pages). It always keeps a small log of its manual
//! window's steps in `%LOCALAPPDATA%\CyberStormRevival\logs\` (started afresh past 256 KB), and, when
//! `CSR_HELP_TRACE` names a file (tests only), a trace with one line per route tried:
//! `topic=<t> page=<p> window=<address>` (or `window reused`), `topic=<t> window failed: <reason>`,
//! `topic=<t> page=<p> hh=<hh.exe> arg=<argument>`, `topic=<t> web fallback: <reason>; <what
//! opened>`, `topic=<t> online: <address>`, `topic=<t> online failed: <reason>`, or `topic=<t> nothing opened: <reason>`.

#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    use missionforce_cyberstorm_revival::helpmap::{self, Route};
    use missionforce_cyberstorm_revival::settings::{Manual, manual_for_opener};
    use missionforce_cyberstorm_revival::{credits, report};
    use windows::Win32::System::Environment::GetCommandLineW;

    // SAFETY: GetCommandLineW returns the process's own NUL-terminated command line, alive for
    // the process's life.
    let cmd = unsafe { GetCommandLineW().to_string() }.unwrap_or_default();
    let topic = helpmap::topic_from_command_line(&cmd);
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(std::path::Path::to_path_buf));
    let links = dir.as_deref().map(helpmap::load_topics).unwrap_or_default();
    let page = helpmap::page_for(&topic, &links);
    let choice = dir.as_deref().map_or(Manual::default(), manual_for_opener);
    let window_files = dir.as_deref().is_some_and(|d| {
        d.join(helpmap::LOADER_NAME).is_file() && d.join(helpmap::PAGES_DIR).join(helpmap::PAGES_MANIFEST).is_file()
    });
    let chm = dir.as_deref().is_some_and(|d| d.join(helpmap::CHM_NAME).is_file());
    let mut why = String::from("no offline manual beside the opener");
    for route in helpmap::routes(choice, window_files, chm) {
        match route {
            Route::Window => {
                let d = dir.as_deref().expect("a window route needs the opener's folder");
                match window::open(d, page) {
                    Ok(opened) => {
                        trace(&format!("topic={topic} page={page} window={}", opened.line));
                        opened.run();
                        return;
                    }
                    Err(e) => {
                        trace(&format!("topic={topic} window failed: {e}"));
                        why = e;
                    }
                }
            }
            Route::HelpViewer => {
                let d = dir.as_deref().expect("a help viewer route needs the opener's folder");
                match helpmap::open_page(d, page) {
                    Ok(o) => {
                        trace(&format!("topic={topic} page={} hh={} arg={}", o.page, o.hh, o.url));
                        return;
                    }
                    Err(e) => why = e,
                }
            }
            Route::Online => match report::open_in_browser(credits::MANUAL_URL) {
                Ok(()) if choice == Manual::Online => {
                    trace(&format!("topic={topic} online: {}", credits::MANUAL_URL));
                    return;
                }
                Ok(()) => {
                    trace(&format!("topic={topic} web fallback: {why}; {}", credits::MANUAL_URL));
                    return;
                }
                // The online manual was chosen but no browser starts: the offline routes follow
                // as well, so the player still gets a manual.
                Err(e) if choice == Manual::Online => {
                    trace(&format!("topic={topic} online failed: the browser could not be opened ({e})"));
                    why = format!("the browser could not be opened ({e})");
                }
                Err(e) => {
                    trace(&format!("topic={topic} web fallback: {why}; the browser could not be opened ({e})"));
                    return;
                }
            },
        }
    }
    trace(&format!("topic={topic} nothing opened: {why}"));
}

/// Append a step of Revival's manual window to its log: `%LOCALAPPDATA%\CyberStormRevival\logs\`
/// [`helpmap::WINDOW_LOG`], always (a few lines per request; started afresh past 256 KB), and to
/// the test trace when `CSR_HELP_TRACE` names one. Written after the window showed a blank page on
/// real Windows 11 (2026-12-09), so the next run says which WebView2 step went wrong.
#[cfg(windows)]
fn wlog(line: &str) {
    use std::io::Write;
    trace(&format!("window: {line}"));
    let Some(data) = std::env::var_os("LOCALAPPDATA") else { return };
    let dir = std::path::PathBuf::from(data).join("CyberStormRevival").join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join(missionforce_cyberstorm_revival::helpmap::WINDOW_LOG);
    let fresh = std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024);
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(!fresh).write(true).truncate(fresh).open(path) {
        let _ = writeln!(f, "{secs} pid {} {line}", std::process::id());
    }
}

/// Append `line` to the file `CSR_HELP_TRACE` names, if it names one (tests only).
#[cfg(windows)]
fn trace(line: &str) {
    use std::io::Write;
    let Some(path) = std::env::var_os(missionforce_cyberstorm_revival::helpmap::TRACE_VAR) else { return };
    if path.is_empty() {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

/// Revival's own manual window: a plain top-level window
/// holding a WebView2 control that shows the unpacked help pages.
#[cfg(windows)]
mod window {
    use super::wlog;
    use missionforce_cyberstorm_revival::{helpmap, report};
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
        ICoreWebView2, ICoreWebView2Controller, ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler, ICoreWebView2Environment,
    };
    use webview2_com::{
        AcceleratorKeyPressedEventHandler, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
        NavigationCompletedEventHandler, NavigationStartingEventHandler, NewWindowRequestedEventHandler, ProcessFailedEventHandler,
    };
    use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{GetDC, GetDeviceCaps, LOGPIXELSY, ReleaseDC};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
        FindWindowW, GetClientRect, GetMessageW, GetWindowThreadProcessId, IDC_ARROW, IsIconic, LoadCursorW, MSG, PostMessageW,
        PostQuitMessage, RegisterClassW, SW_RESTORE, SW_SHOW, SendMessageW, SetForegroundWindow, ShowWindow, TranslateMessage,
        WINDOW_EX_STYLE, WM_CLOSE, WM_COPYDATA, WM_DESTROY, WM_KEYDOWN, WM_MOVE, WM_SIZE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::{Interface, PCWSTR};

    /// `CreateCoreWebView2EnvironmentWithOptions` as `WebView2Loader.dll` exports it.
    type CreateEnvironment = unsafe extern "system" fn(PCWSTR, PCWSTR, *mut c_void, *mut c_void) -> windows::core::HRESULT;

    /// The window's WebView2 control, kept for the window procedure.
    struct State {
        /// The control's host.
        controller: ICoreWebView2Controller,
        /// The browser inside it.
        webview: ICoreWebView2,
    }

    thread_local! {
        /// The open window's control (one window per opener).
        static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    }

    /// An open manual window, ready to run until the player closes it.
    pub struct Opened {
        /// What the trace records: the address shown, or `reused <address>`.
        pub line: String,
        /// The new window, or none when an open one was given the page.
        hwnd: Option<HWND>,
    }

    impl Opened {
        /// Run the window's message loop until it closes (nothing when an open window was reused).
        pub fn run(self) {
            if self.hwnd.is_none() {
                return;
            }
            let mut msg = MSG::default();
            // SAFETY: the standard message loop of this thread, which owns the window.
            unsafe {
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }

    /// NUL-terminated UTF-16 copy of `s`.
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// The address of `page` (`html/x.htm#anchor`) in the pages folder `pages`.
    fn page_url(pages: &Path, page: &str) -> String {
        let (path, anchor) = page.split_once('#').map_or((page, None), |(p, a)| (p, Some(a)));
        helpmap::file_url(&format!("{}\\{}", pages.display(), path.replace('/', "\\")), anchor)
    }

    /// Open `page` in Revival's manual window: hand it to an open one, or make a new one from the
    /// pages and the loader in `dir`. Errors (and leaves nothing open) when the loader cannot be
    /// loaded or the Edge engine (WebView2 runtime) cannot start.
    pub fn open(dir: &Path, page: &str) -> Result<Opened, String> {
        let pages = dir.join(helpmap::PAGES_DIR);
        let url = page_url(&pages, page);
        let class = wide(helpmap::WINDOW_CLASS);
        // SAFETY: a class-name search over top-level windows.
        if let Ok(other) = unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) } {
            let text: Vec<u16> = url.encode_utf16().collect();
            let data = COPYDATASTRUCT { dwData: 1, cbData: (text.len() * 2) as u32, lpData: text.as_ptr() as *mut c_void };
            // SAFETY: the window belongs to another opener; WM_COPYDATA copies `data` (and the text
            // it points at, alive for the call) into that process. Letting it take the foreground
            // first is what lets it come to the front.
            unsafe {
                let mut pid = 0u32;
                GetWindowThreadProcessId(other, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                SendMessageW(other, WM_COPYDATA, Some(WPARAM(0)), Some(LPARAM(&data as *const COPYDATASTRUCT as isize)));
            }
            wlog(&format!("an open window was sent {url}"));
            return Ok(Opened { line: format!("reused {url}"), hwnd: None });
        }
        wlog(&format!("new window for {url} (pages {})", pages.display()));
        let create = load_loader(&dir.join(helpmap::LOADER_NAME)).inspect_err(|e| wlog(e))?;
        // SAFETY: WebView2 needs a single-threaded COM apartment on its UI thread; a second call on
        // the same thread is harmless.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let hwnd = make_window()?;
        let shown = start(hwnd, create, &pages, &url);
        if let Err(e) = shown {
            wlog(&format!("failed: {e}"));
            // SAFETY: our own window, never shown; nothing else holds it.
            let _ = unsafe { DestroyWindow(hwnd) };
            return Err(e);
        }
        Ok(Opened { line: url, hwnd: Some(hwnd) })
    }

    /// Load `WebView2Loader.dll` by its full path and find its environment entry point.
    fn load_loader(path: &Path) -> Result<CreateEnvironment, String> {
        let p = wide(&path.to_string_lossy());
        // SAFETY: loading a DLL by full path (never the search path); the handle stays loaded for
        // the life of the process, which is how long its code is used.
        let module: HMODULE =
            unsafe { LoadLibraryW(PCWSTR(p.as_ptr())) }.map_err(|e| format!("{} could not be loaded ({e})", path.display()))?;
        // SAFETY: a named export of the module just loaded.
        let f = unsafe { GetProcAddress(module, windows::core::s!("CreateCoreWebView2EnvironmentWithOptions")) }
            .ok_or_else(|| format!("{} has no CreateCoreWebView2EnvironmentWithOptions", path.display()))?;
        // SAFETY: the export has exactly this signature (WebView2's WebView2EnvironmentOptions.h).
        Ok(unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, CreateEnvironment>(f) })
    }

    /// Register the window class and make the (still hidden) window, about 900 x 700 at 100 %.
    fn make_window() -> Result<HWND, String> {
        let class = wide(helpmap::WINDOW_CLASS);
        let title = wide(helpmap::WINDOW_TITLE);
        // SAFETY: plain window-class registration and creation for this process; the strings
        // outlive the calls, which copy them; the DC is released at once.
        unsafe {
            let instance = GetModuleHandleW(None).map_err(|e| format!("no module handle ({e})"))?;
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: PCWSTR(class.as_ptr()),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let dc = GetDC(None);
            let dpi = GetDeviceCaps(Some(dc), LOGPIXELSY).max(96);
            ReleaseDC(None, dc);
            let (w, h) = (900 * dpi / 96, 700 * dpi / 96);
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                w,
                h,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .map_err(|e| format!("the manual window could not be made ({e})"))
        }
    }

    /// Create the WebView2 environment and control in `hwnd`, lock it down, navigate to `url` and
    /// show the window. Pumps messages while WebView2 answers.
    fn start(hwnd: HWND, create: CreateEnvironment, pages: &Path, url: &str) -> Result<(), String> {
        // The window is shown before the control is made, so WebView2 is created in a visible,
        // sized parent (one suspect for the blank page on Windows 11, 2026-12-09).
        // SAFETY: showing our own window.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        let data = std::env::var_os("LOCALAPPDATA")
            .map(|d| PathBuf::from(d).join("CyberStormRevival").join(helpmap::WEBVIEW_DATA_DIR))
            .ok_or("LOCALAPPDATA is not set")?;
        std::fs::create_dir_all(&data).map_err(|e| format!("{} could not be made ({e})", data.display()))?;
        let data_w = wide(&data.to_string_lossy());

        let (tx, rx) = mpsc::channel();
        let handler: ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler =
            CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |r, env| {
                let _ = tx.send(r.map(|()| env));
                Ok(())
            }));
        // SAFETY: the loader's entry point with no browser folder (the installed runtime), our
        // data folder (alive for the call), no options, and a live completion handler.
        let hr = unsafe { create(PCWSTR::null(), PCWSTR(data_w.as_ptr()), std::ptr::null_mut(), handler.as_raw()) };
        wlog(&format!("CreateCoreWebView2EnvironmentWithOptions returned {:#010x} (user data {})", hr.0, data.display()));
        hr.ok().map_err(|e| format!("the Edge engine (WebView2) could not start: {e}"))?;
        let env: ICoreWebView2Environment = webview2_com::wait_with_pump(rx)
            .map_err(|e| format!("the Edge engine (WebView2) did not answer: {e}"))?
            .map_err(|e| format!("the Edge engine (WebView2) could not start: {e}"))?
            .ok_or("the Edge engine (WebView2) gave no environment")?;
        wlog("environment ready");

        let (tx, rx) = mpsc::channel();
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |r, c| {
            let _ = tx.send(r.map(|()| c));
            Ok(())
        }));
        // SAFETY: a COM call on the environment with our window and a live handler.
        unsafe { env.CreateCoreWebView2Controller(hwnd, &handler) }.map_err(|e| format!("the manual view could not be made: {e}"))?;
        let controller = webview2_com::wait_with_pump(rx)
            .map_err(|e| format!("the manual view did not answer: {e}"))?
            .map_err(|e| format!("the manual view could not be made: {e}"))?
            .ok_or("the Edge engine gave no view")?;
        wlog("controller ready");
        // SAFETY: COM calls on the controller and browser just made, on their own thread.
        let webview = unsafe { controller.CoreWebView2() }.map_err(|e| format!("the manual view has no browser: {e}"))?;
        // SAFETY: as above.
        unsafe {
            let s = webview.Settings().map_err(|e| e.to_string())?;
            // The pages have no scripts; keep the window from becoming a browser.
            let r = [
                s.SetIsScriptEnabled(false),
                s.SetAreDevToolsEnabled(false),
                s.SetAreDefaultScriptDialogsEnabled(false),
                s.SetIsWebMessageEnabled(false),
                s.SetAreHostObjectsAllowed(false),
            ];
            wlog(&format!("settings set: {:?}", r.iter().map(|x| x.is_ok()).collect::<Vec<_>>()));
        }
        let pages_s = pages.to_string_lossy().into_owned();
        let mut token = 0i64;
        let p = pages_s.clone();
        let nav = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut uri = windows::core::PWSTR::null();
            // SAFETY: the event's own argument object; the string it returns is ours to free.
            unsafe { args.Uri(&mut uri)? };
            let uri = webview2_com::take_pwstr(uri);
            let action = helpmap::nav_action(&uri, &p);
            wlog(&format!("navigation starting: {uri} -> {action:?}"));
            match action {
                helpmap::Nav::Allow => {}
                helpmap::Nav::Browser => {
                    // SAFETY: cancelling the navigation through its own argument object.
                    unsafe { args.SetCancel(true)? };
                    let _ = report::open_in_browser(&uri);
                }
                // SAFETY: as above.
                helpmap::Nav::Refuse => unsafe { args.SetCancel(true)? },
            }
            Ok(())
        }));
        // SAFETY: registering an event handler on our browser.
        unsafe { webview.add_NavigationStarting(&nav, &mut token) }.map_err(|e| e.to_string())?;
        let done = NavigationCompletedEventHandler::create(Box::new(move |wv, args| {
            let Some(args) = args else { return Ok(()) };
            let (mut ok, mut status) = (windows::core::BOOL(0), Default::default());
            let mut src = windows::core::PWSTR::null();
            // SAFETY: the event's own argument object and the browser that raised it.
            unsafe {
                args.IsSuccess(&mut ok)?;
                args.WebErrorStatus(&mut status)?;
                if let Some(wv) = wv {
                    let _ = wv.Source(&mut src);
                }
            }
            let src = if src.is_null() { String::new() } else { webview2_com::take_pwstr(src) };
            wlog(&format!("navigation completed: success {} web error status {:?} at {src}", ok.as_bool(), status));
            Ok(())
        }));
        // SAFETY: as above.
        unsafe { webview.add_NavigationCompleted(&done, &mut token) }.map_err(|e| e.to_string())?;
        let failed = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let mut kind = Default::default();
            if let Some(a) = args {
                // SAFETY: the event's own argument object.
                let _ = unsafe { a.ProcessFailedKind(&mut kind) };
            }
            wlog(&format!("a WebView2 process failed: {kind:?}"));
            Ok(())
        }));
        // SAFETY: as above.
        unsafe { webview.add_ProcessFailed(&failed, &mut token) }.map_err(|e| e.to_string())?;
        let p = pages_s.clone();
        let wv = webview.clone();
        let newwin = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut uri = windows::core::PWSTR::null();
            // SAFETY: the event's own argument object; the string it returns is ours to free; a
            // page inside the folder opens in this window instead of a new one.
            unsafe {
                args.Uri(&mut uri)?;
                args.SetHandled(true)?;
                let uri = webview2_com::take_pwstr(uri);
                wlog(&format!("new window requested: {uri}"));
                match helpmap::nav_action(&uri, &p) {
                    helpmap::Nav::Allow => {
                        let u = wide(&uri);
                        wv.Navigate(PCWSTR(u.as_ptr()))?;
                    }
                    helpmap::Nav::Browser => {
                        let _ = report::open_in_browser(&uri);
                    }
                    helpmap::Nav::Refuse => {}
                }
            }
            Ok(())
        }));
        // SAFETY: as above.
        unsafe { webview.add_NewWindowRequested(&newwin, &mut token) }.map_err(|e| e.to_string())?;
        let keys = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let (mut kind, mut key) = (Default::default(), 0u32);
            // SAFETY: the event's own argument object.
            unsafe {
                args.KeyEventKind(&mut kind)?;
                args.VirtualKey(&mut key)?;
                let down = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN;
                if down && key == u32::from(VK_ESCAPE.0) {
                    args.SetHandled(true)?;
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            Ok(())
        }));
        // SAFETY: as above.
        unsafe { controller.add_AcceleratorKeyPressed(&keys, &mut token) }.map_err(|e| e.to_string())?;

        let u = wide(url);
        // SAFETY: sizing, showing and navigating our own window's control.
        unsafe {
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let vis = controller.SetIsVisible(true);
            let b = controller.SetBounds(rc);
            wlog(&format!("visible {:?}, bounds {}x{} {:?}", vis.is_ok(), rc.right - rc.left, rc.bottom - rc.top, b.is_ok()));
            let n = webview.Navigate(PCWSTR(u.as_ptr()));
            wlog(&format!("navigate {url}: {:?}", n.as_ref().map_err(|e| e.code().0)));
            n.map_err(|e| format!("the manual page could not be opened: {e}"))?;
            let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
        STATE.with(|s| *s.borrow_mut() = Some(State { controller, webview }));
        Ok(())
    }

    /// The manual window's procedure: resize the control, take a page from a second opener, close
    /// on Esc, and end the loop when the window goes.
    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_SIZE => {
                STATE.with(|s| {
                    if let Some(st) = s.borrow().as_ref() {
                        let mut rc = RECT::default();
                        // SAFETY: our own window and control.
                        unsafe {
                            let _ = GetClientRect(hwnd, &mut rc);
                            let _ = st.controller.SetBounds(rc);
                        }
                    }
                });
                LRESULT(0)
            }
            WM_MOVE => {
                STATE.with(|s| {
                    if let Some(st) = s.borrow().as_ref() {
                        // SAFETY: telling our own control its window moved (WebView2's rule for a
                        // windowed control, so popups and drawing follow).
                        let _ = unsafe { st.controller.NotifyParentWindowPositionChanged() };
                    }
                });
                LRESULT(0)
            }
            WM_COPYDATA => {
                // SAFETY: lParam of WM_COPYDATA points at a COPYDATASTRUCT alive for this message,
                // whose data is `cbData` bytes of UTF-16 (sent by `open` above).
                let url = unsafe {
                    let cds = &*(lp.0 as *const COPYDATASTRUCT);
                    let n = cds.cbData as usize / 2;
                    if cds.lpData.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(cds.lpData as *const u16, n)) }
                };
                wlog(&format!("asked by another request for {url}"));
                STATE.with(|s| {
                    if let Some(st) = s.borrow().as_ref() {
                        let u = wide(&url);
                        // SAFETY: navigating our own control (the address is checked again by the
                        // navigation filter), then bringing our window to the front.
                        unsafe {
                            let _ = st.webview.Navigate(PCWSTR(u.as_ptr()));
                            if IsIconic(hwnd).as_bool() {
                                let _ = ShowWindow(hwnd, SW_RESTORE);
                            }
                            let _ = SetForegroundWindow(hwnd);
                            let _ = st.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                        }
                    }
                });
                LRESULT(1)
            }
            WM_KEYDOWN if wp.0 == usize::from(VK_ESCAPE.0) => {
                // SAFETY: closing our own window.
                let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                LRESULT(0)
            }
            WM_DESTROY => {
                STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().take() {
                        // SAFETY: closing our own control before the window goes.
                        let _ = unsafe { st.controller.Close() };
                    }
                });
                // SAFETY: ends this thread's message loop.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            // SAFETY: default handling for every other message of our own window.
            _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("MVIEWER2 is Revival's help opener for Windows; on this host only `cargo test` is meaningful.");
}
