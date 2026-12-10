//! The game's help topics mapped to pages of mj.Jernigan's rebuilt help file `METALSTO.chm`
//! (design leg 20, `docs/investigation/leg20-design.md`), and the one way both programs open it.
//!
//! The game asks for help by running `MANUAL\MVIEWER2 -i <topic> METALSTO.MVB`, where the topic is
//! a name from `HelpLink.bin` (`Contents`, `Main_Menu`, a Bioderm's name, ...), never a number
//! (leg 20a 1.1). Revival puts its own small help opener at that name (`src/bin/mviewer2.rs`),
//! which reads the topic with [`topic_from_command_line`], finds the page with [`page_for`] and
//! opens it in the Windows help viewer with [`open_page`]. Welcome's Game manual button uses the
//! same [`open_page`] for the contents page.
//!
//! [`TABLE`] names a page for every one of the 67 topics. Its right-hand sides are checked by the
//! unit tests below against `resources/help/metalsto-manifest.txt` (every page and anchor of the
//! shipped file, made by `tools/help-manifest.sh`), and every topic of
//! `resources/help/helplink-topics.txt` must resolve. Pure except [`open_page`] and
//! [`close_earlier_windows`], which are Windows-only.

/// The help file's name in the game's `MANUAL` folder (English; every supported edition asks for
/// `METALSTO`, leg 20a 7).
pub const CHM_NAME: &str = "METALSTO.chm";
/// The help opener's name in the game's `MANUAL` folder: the name the game runs.
pub const OPENER_NAME: &str = "MVIEWER2.EXE";
/// The name the disc's 16-bit viewer is kept under once the opener takes its place.
pub const ORIGINAL_VIEWER_NAME: &str = "MVIEWER2.EXE.orig";
/// The licence that comes with the help file (GPL-3, from mj.Jernigan's repository).
pub const LICENSE_NAME: &str = "RBXIT-HELP-LICENSE.txt";
/// Revival's note on where the help file came from and who made it.
pub const README_NAME: &str = "RBXIT-HELP-README.txt";
/// The page for `Contents`, for any topic not in [`TABLE`], and the page Welcome opens.
pub const CONTENTS_PAGE: &str = "html/contents.htm";
/// The window class of an HTML Help window (`hh.exe`).
pub const HELP_WINDOW_CLASS: &str = "HH Parent";
/// The title of the help file's window (its `#SYSTEM` window definition, leg 20a 3.3).
pub const HELP_WINDOW_TITLE: &str = "Herc Commander's Guide";
/// The environment variable naming a file the opener appends one line per request to. Tests only.
pub const TRACE_VAR: &str = "CSR_HELP_TRACE";
/// Microsoft's WebView2 loader, beside the opener: loaded at run time by full path for Revival's
/// manual window (design leg 20, addendum of 2026-12-09), never linked, so the opener starts
/// without it. From the WebView2 SDK 1.0.3800.47 (`webview2-com-sys` 0.39.1), BSD-style licence.
pub const LOADER_NAME: &str = "WebView2Loader.dll";
/// The WebView2 SDK's licence, shipped beside [`LOADER_NAME`] as its terms ask.
pub const LOADER_LICENSE_NAME: &str = "WebView2-LICENSE.txt";
/// The folder beside the help file holding its pages, unpacked for Revival's manual window, with
/// [`PAGES_MANIFEST`] listing each page and its SHA-256.
pub const PAGES_DIR: &str = "pages";
/// The pages folder's list of `<sha256>  <path>` lines (paths `\`-joined, as the install manifest).
pub const PAGES_MANIFEST: &str = "manifest.sha256";
/// The window class of Revival's manual window: a second request finds it and sends it the page.
pub const WINDOW_CLASS: &str = "RevivalManual";
/// The title of Revival's manual window.
pub const WINDOW_TITLE: &str = "Herc Commander's Guide - CyberStorm Revival";
/// The manual window's own log, in Revival's logs folder (a few lines per request: each WebView2
/// step and navigation); Remove deletes it.
pub const WINDOW_LOG: &str = "manual-window.log";
/// WebView2's user data folder, in Revival's own data folder; Remove deletes it.
pub const WEBVIEW_DATA_DIR: &str = "manual-webview";
/// The folder in Revival's own data folder (`%LOCALAPPDATA%\CyberStormRevival\`) holding the
/// bundled copy of the manual, which the Game manual button opens before any install (design leg
/// 22). Uninstall removes it.
pub const BUNDLED_DIR: &str = "manual";
/// The files of the bundled copy: every help file install step 11 writes, so the opener there can
/// show Revival's window, then the help viewer, as in the game folder.
pub const BUNDLED_FILES: [&str; 6] = [CHM_NAME, OPENER_NAME, LICENSE_NAME, README_NAME, LOADER_NAME, LOADER_LICENSE_NAME];

/// Which manual the game's Help menu and the Game manual button open (design leg 22 and leg 20's
/// addendum, as revised by the maintainer on 2026-12-09: two choices), saved as `manual` in
/// `launcher.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Manual {
    /// Revival's own manual window (WebView2) showing the help file's pages: the default and
    /// recommended. `offline`, the value saved before this choice existed, reads as this, as does
    /// `rbxit`, a value only a development build ever wrote.
    #[default]
    #[serde(alias = "offline", alias = "rbxit")]
    Revival,
    /// The CyberStorm Museum's web copy in the browser.
    Online,
}

/// One way of showing the manual, tried in turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Revival's own window, from the unpacked pages.
    Window,
    /// The help file in Windows' help viewer (RBXIT's route).
    HelpViewer,
    /// The web copy in the browser.
    Online,
}

/// The routes to try for `choice`, in order, given what is present beside the opener: `window`
/// (the pages and the WebView2 loader) and `chm` (the help file). Revival: its window, then the
/// help viewer, then online. Online: the browser, then the window, then the help viewer. A route
/// whose files are missing is left out; the browser is always tried. A route can still fail when
/// tried (no Edge engine on the PC, no browser that starts), and the caller then tries the next.
pub fn routes(choice: Manual, window: bool, chm: bool) -> Vec<Route> {
    let offline = [(window, Route::Window), (chm, Route::HelpViewer)].into_iter().filter(|(have, _)| *have).map(|(_, r)| r);
    match choice {
        Manual::Revival => offline.chain([Route::Online]).collect(),
        Manual::Online => [Route::Online].into_iter().chain(offline).collect(),
    }
}

/// What Revival's manual window does with a navigation to `url`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    /// A page inside the pages folder: shown.
    Allow,
    /// An `http` or `https` address: cancelled, and opened in the default browser.
    Browser,
    /// Anything else (another local file, `javascript:`, `data:`, ...): cancelled.
    Refuse,
}

/// The `file:` address of `path` (a Windows path such as `C:\a b\pages\html\x.htm`), with an
/// optional `#anchor`: `file:///C:/a%20b/pages/html/x.htm#anchor`. Only characters a page path can
/// hold are escaped (space and `%`, `#`, `?`).
pub fn file_url(path: &str, anchor: Option<&str>) -> String {
    let mut u = String::from("file:///");
    for c in path.replace('\\', "/").trim_start_matches('/').chars() {
        match c {
            ' ' => u.push_str("%20"),
            '%' => u.push_str("%25"),
            '#' => u.push_str("%23"),
            '?' => u.push_str("%3F"),
            c => u.push(c),
        }
    }
    if let Some(a) = anchor.filter(|a| !a.is_empty()) {
        u.push('#');
        u.push_str(a);
    }
    u
}

/// `%XX` escapes decoded (an invalid escape is kept as written).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What the window does with a navigation to `url`, the pages folder being `pages_dir` (a Windows
/// path). A `file:` address is allowed only inside that folder, compared without case after its
/// escapes are decoded and with no `..` step; `http(s)` goes to the browser; anything else is
/// refused (design leg 20, addendum: the window must not become a browser).
pub fn nav_action(url: &str, pages_dir: &str) -> Nav {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Nav::Browser;
    }
    if !lower.starts_with("file:") {
        return Nav::Refuse;
    }
    let path = percent_decode(url.split(['#', '?']).next().unwrap_or("")).replace('\\', "/").to_ascii_lowercase();
    let base = file_url(pages_dir, None).to_ascii_lowercase();
    let base = percent_decode(base.trim_end_matches('/'));
    if path.split('/').any(|seg| seg == "..") {
        return Nav::Refuse;
    }
    if path.starts_with(&format!("{base}/")) { Nav::Allow } else { Nav::Refuse }
}

/// Unpack every page, picture and style sheet of the help file `chm` into `dir` (the pages
/// folder), writing a file only when it is missing or its SHA-256 differs, then write
/// [`PAGES_MANIFEST`]. The help file's own index files (names starting `#` or `$`) are left out.
/// Returns (files written, files in the manifest). An entry whose path is absolute or climbs out
/// with `..` is refused, and nothing is written for it.
pub fn unpack_pages(chm: &std::path::Path, dir: &std::path::Path) -> Result<(usize, usize), String> {
    use libchm::{ChmFile, EntrySel};
    let mut file = ChmFile::open(chm).map_err(|e| format!("{} could not be read as a help file: {e}", chm.display()))?;
    let entries = file.entries(EntrySel::NORMAL | EntrySel::FILES).map_err(|e| format!("{}: {e}", chm.display()))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{} could not be created: {e}", dir.display()))?;
    let (mut written, mut manifest) = (0, String::new());
    let mut list: Vec<(String, Vec<u8>)> = Vec::new();
    for e in &entries {
        let rel = e.path.trim_start_matches('/').to_string();
        let parts: Vec<&str> = rel.split('/').collect();
        if rel.is_empty() || parts.iter().any(|p| p.is_empty() || *p == ".." || *p == "." || p.contains(':') || p.contains('\\')) {
            return Err(format!("{} holds an entry with an unsafe path: {:?}", chm.display(), e.path));
        }
        if parts.iter().any(|p| p.starts_with('#') || p.starts_with('$')) {
            continue;
        }
        let bytes = file.read(e).map_err(|err| format!("{}: {}: {err}", chm.display(), e.path))?;
        list.push((rel, bytes));
    }
    list.sort_by(|a, b| a.0.cmp(&b.0));
    for (rel, bytes) in &list {
        let path = dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        let want = crate::editions::sha256_hex(bytes);
        if !std::fs::read(&path).is_ok_and(|have| crate::editions::sha256_hex(&have) == want) {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{} could not be created: {e}", parent.display()))?;
            }
            std::fs::write(&path, bytes).map_err(|e| format!("{} could not be written: {e}", path.display()))?;
            written += 1;
        }
        manifest.push_str(&format!("{want}  {}\n", rel.replace('/', "\\")));
    }
    let mpath = dir.join(PAGES_MANIFEST);
    std::fs::write(&mpath, manifest).map_err(|e| format!("{} could not be written: {e}", mpath.display()))?;
    Ok((written, list.len()))
}

/// Check the pages folder `dir` against its [`PAGES_MANIFEST`]: every listed file present with
/// its hash, and the contents page among them. Returns the number of pages, or what is wrong.
pub fn check_pages(dir: &std::path::Path) -> Result<usize, String> {
    let text = std::fs::read_to_string(dir.join(PAGES_MANIFEST)).map_err(|e| format!("no {PAGES_MANIFEST} in {}: {e}", dir.display()))?;
    let mut n = 0;
    let mut contents = false;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let (hex, rel) = line.split_once("  ").ok_or_else(|| format!("bad manifest line {line:?}"))?;
        let path = dir.join(rel.replace('\\', std::path::MAIN_SEPARATOR_STR));
        let have = std::fs::read(&path).map_err(|e| format!("{} missing: {e}", path.display()))?;
        if crate::editions::sha256_hex(&have) != hex {
            return Err(format!("{} differs from the manifest", path.display()));
        }
        contents |= rel.eq_ignore_ascii_case(&CONTENTS_PAGE.replace('/', "\\"));
        n += 1;
    }
    if !contents {
        return Err(format!("the pages in {} have no {CONTENTS_PAGE}", dir.display()));
    }
    Ok(n)
}

/// Write each of `files` (name, bytes) into `dir`, creating it, when the file there is missing or
/// its SHA-256 differs from the bytes; return how many were written (0 when the copy was already
/// current). The bundled help copy's refresh (design leg 22).
pub fn refresh_copy(dir: &std::path::Path, files: &[(&str, &[u8])]) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{} could not be created: {e}", dir.display()))?;
    let mut written = 0;
    for (name, bytes) in files {
        let path = dir.join(name);
        let want = crate::editions::sha256_hex(bytes);
        if std::fs::read(&path).is_ok_and(|have| crate::editions::sha256_hex(&have) == want) {
            continue;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{} could not be written: {e}", path.display()))?;
        written += 1;
    }
    Ok(written)
}

/// Every topic of `HelpLink.bin` (as the game sends it) and its page in the help file. Pages
/// are spelled as the help file stores them (lower case); anchors are the ones present in the
/// page. Built 2026-12-08 from leg 20a 1.3 and the pages of `METALSTO.chm` r7 read first-hand:
/// - ids whose page exists (2, 5 to 24, 26 to 31, 66, 67): `html/<lower-case name>.htm`;
/// - the 30 Bioderms (32 to 61): `html/bioderm_biographies.htm#<anchor>`. 22 anchors are the
///   lower-case name; 8 sections sit under other anchors, read from the text that follows each:
///   Persis `3.ft2c`, Khadisha `1shv_o9`, Model 101 `i6cx4j`, Model 001 `i6d64j`, Model 110
///   `i6cwvs`, Quabal (headed "QABAL" in the page) `4l5bu.`, Ma_Yuan (headed "MA-YUAN")
///   `1gdg_5c`, Mentor `.bu8b`;
/// - `Briefing` (25): `html/select_mission.htm#2no9vp`, the anchor on the paragraph "When you
///   select your mission, you will receive a briefing along with information about that specific
///   planet", the only page text describing the briefing (leg 20b, which tables these anchors read
///   first-hand; `command_center.htm` and `launch_mission.htm` do not mention it);
/// - the Prefs pages `General`, `Windows`, `Battle_Animation`, `Terrain` (62 to 65): their
///   sections of `html/preferences.htm`, which already carry anchors under other names (leg 20b):
///   `350654e`, `2w2b_ho`, `r70rjp`, `1trhxuo`. (The design planned page top here, from leg 20a's
///   "no matching anchors"; leg 20b found the sections' own anchors.)
/// - ids 3 and 4 (`NKNOWN_HELP_LINK: ...`): the contents page.
pub const TABLE: &[(&str, &str)] = &[
    ("Contents", CONTENTS_PAGE),
    ("NKNOWN_HELP_LINK: QuickRef", CONTENTS_PAGE),
    ("NKNOWN_HELP_LINK: TechSupt", CONTENTS_PAGE),
    ("Main_Menu", "html/main_menu.htm"),
    ("Difficulty_Levels", "html/difficulty_levels.htm"),
    ("Quick_Encounter", "html/quick_encounter.htm"),
    ("Multi_Player_Menu", "html/multi_player_menu.htm"),
    ("Creator_Options", "html/creator_options.htm"),
    ("Tutorial", "html/tutorial.htm"),
    ("Herc_Base_Menu", "html/herc_base_menu.htm"),
    ("Herc_Bay", "html/herc_bay.htm"),
    ("Purchase_New_Herc", "html/purchase_new_herc.htm"),
    ("Manage_Hercs", "html/manage_hercs.htm"),
    ("Bioderm_Facility", "html/bioderm_facility.htm"),
    ("BioVat", "html/biovat.htm"),
    ("MedVat", "html/medvat.htm"),
    ("Virtual_Reality_Enhancement_Center", "html/virtual_reality_enhancement_center.htm"),
    ("Stand_By", "html/stand_by.htm"),
    ("Command_Center", "html/command_center.htm"),
    ("Select_Mission", "html/select_mission.htm"),
    ("Briefing", "html/select_mission.htm#2no9vp"),
    ("Corporate_Database", "html/corporate_database.htm"),
    ("Views_and_Navigation", "html/views_and_navigation.htm"),
    ("Damage_Model", "html/damage_model.htm"),
    ("Pilot_Status", "html/pilot_status.htm"),
    ("Tola", "html/bioderm_biographies.htm#tola"),
    ("Xian", "html/bioderm_biographies.htm#xian"),
    ("Garan", "html/bioderm_biographies.htm#garan"),
    ("Kyoko", "html/bioderm_biographies.htm#kyoko"),
    ("Nura", "html/bioderm_biographies.htm#nura"),
    ("Persis", "html/bioderm_biographies.htm#3.ft2c"),
    ("Imra", "html/bioderm_biographies.htm#imra"),
    ("Kouras", "html/bioderm_biographies.htm#kouras"),
    ("Khadisha", "html/bioderm_biographies.htm#1shv_o9"),
    ("Borok", "html/bioderm_biographies.htm#borok"),
    ("Jamax", "html/bioderm_biographies.htm#jamax"),
    ("Jath", "html/bioderm_biographies.htm#jath"),
    ("Uru", "html/bioderm_biographies.htm#uru"),
    ("Elana", "html/bioderm_biographies.htm#elana"),
    ("Jarvis", "html/bioderm_biographies.htm#jarvis"),
    ("Crow", "html/bioderm_biographies.htm#crow"),
    ("Andra", "html/bioderm_biographies.htm#andra"),
    ("Model_001", "html/bioderm_biographies.htm#i6d64j"),
    ("Model_101", "html/bioderm_biographies.htm#i6cx4j"),
    ("Model_110", "html/bioderm_biographies.htm#i6cwvs"),
    ("Maia", "html/bioderm_biographies.htm#maia"),
    ("Kaesar", "html/bioderm_biographies.htm#kaesar"),
    ("Vyrl", "html/bioderm_biographies.htm#vyrl"),
    ("Tarn", "html/bioderm_biographies.htm#tarn"),
    ("Mentor", "html/bioderm_biographies.htm#.bu8b"),
    ("Ma_Yuan", "html/bioderm_biographies.htm#1gdg_5c"),
    ("Quabal", "html/bioderm_biographies.htm#4l5bu."),
    ("Jai", "html/bioderm_biographies.htm#jai"),
    ("Tarsus", "html/bioderm_biographies.htm#tarsus"),
    ("Boto", "html/bioderm_biographies.htm#boto"),
    ("General", "html/preferences.htm#350654e"),
    ("Windows", "html/preferences.htm#2w2b_ho"),
    ("Battle_Animation", "html/preferences.htm#r70rjp"),
    ("Terrain", "html/preferences.htm#1trhxuo"),
    ("Strategy_Tips", "html/strategy_tips.htm"),
    ("Walkthrough", "html/walkthrough.htm"),
];

/// The page for `topic` (matched ignoring case and surrounding spaces): [`TABLE`]'s entry, or
/// [`CONTENTS_PAGE`] for anything not in it (an empty topic included).
pub fn page_for(topic: &str) -> &'static str {
    let t = topic.trim();
    TABLE.iter().find(|(k, _)| k.eq_ignore_ascii_case(t)).map_or(CONTENTS_PAGE, |(_, p)| p)
}

/// The topic in the opener's whole command line, as the game writes it:
/// `<folder>MANUAL\MVIEWER2 -i <topic> <file>.MVB`. The topic is everything between the last
/// `-i` word and the last word (ids 3 and 4 hold a space and a colon), with surrounding spaces
/// trimmed. With no `-i` word, or fewer than two words after it (no topic), the topic is
/// `Contents`. The last `-i` word is taken so a folder name holding ` -i ` cannot
/// be mistaken for it.
pub fn topic_from_command_line(cmd: &str) -> String {
    // Each whitespace-separated word with the byte offset where it starts.
    let mut words: Vec<(usize, &str)> = Vec::new();
    let mut start = None;
    for (i, c) in cmd.char_indices() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                words.push((s, &cmd[s..i]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        words.push((s, &cmd[s..]));
    }
    let Some(at) = words.iter().rposition(|(_, w)| *w == "-i" || *w == "/i") else {
        return "Contents".into();
    };
    let after = &words[at + 1..];
    if after.len() < 2 {
        return "Contents".into();
    }
    let topic = cmd[after[0].0..after[after.len() - 1].0].trim();
    if topic.is_empty() { "Contents".into() } else { topic.to_string() }
}

/// The HTML Help address of `page` inside the help file at `chm` (a full Windows path):
/// `ms-its:<chm>::/<page>`.
pub fn its_url(chm: &str, page: &str) -> String {
    format!("ms-its:{chm}::/{page}")
}

/// The command line `hh.exe` is started with: its own full path and the address, each in double
/// quotes, so folders with spaces in their names reach it whole.
pub fn hh_command_line(hh: &str, url: &str) -> String {
    format!("\"{hh}\" \"{url}\"")
}

/// What [`open_page`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    /// The page opened.
    pub page: &'static str,
    /// `hh.exe`'s full path.
    pub hh: String,
    /// The single argument it was given.
    pub url: String,
}

/// Open the page for `topic` from the help file in `manual_dir`: close any earlier help window
/// ([`close_earlier_windows`]), then start `%SystemRoot%\hh.exe` (its full path from
/// `GetWindowsDirectoryW`) with the one argument [`its_url`], through `CreateProcessW` with an
/// explicit program path (no shell), and return at once. Errors, opening nothing, when the help
/// file or `hh.exe` is missing or the program cannot be started; the caller then opens the web
/// manual.
#[cfg(windows)]
pub fn open_page(manual_dir: &std::path::Path, topic: &str) -> Result<Opened, String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
    use windows::Win32::System::Threading::{CreateProcessW, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOW};
    use windows::core::{PCWSTR, PWSTR};

    let chm = manual_dir.join(CHM_NAME);
    if !chm.is_file() {
        return Err(format!("{} is missing", chm.display()));
    }
    let mut buf = [0u16; 260];
    // SAFETY: buf is a writable buffer of the length passed.
    let n = unsafe { GetWindowsDirectoryW(Some(&mut buf)) } as usize;
    if n == 0 || n >= buf.len() {
        return Err("the Windows folder could not be found".into());
    }
    let hh = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n])).join("hh.exe");
    if !hh.is_file() {
        return Err(format!("{} is missing", hh.display()));
    }
    let page = page_for(topic);
    let url = its_url(&chm.to_string_lossy(), page);
    close_earlier_windows();
    let hh_s = hh.to_string_lossy().to_string();
    let app: Vec<u16> = hh_s.encode_utf16().chain(Some(0)).collect();
    let mut cmd: Vec<u16> = hh_command_line(&hh_s, &url).encode_utf16().chain(Some(0)).collect();
    let si = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut pi = PROCESS_INFORMATION::default();
    // SAFETY: app and cmd are NUL-terminated and alive for the call (cmd writable, as
    // CreateProcessW requires); si and pi are valid structures; no handles are inherited.
    unsafe {
        CreateProcessW(
            PCWSTR(app.as_ptr()),
            Some(PWSTR(cmd.as_mut_ptr())),
            None,
            None,
            false,
            PROCESS_CREATION_FLAGS(0),
            None,
            PCWSTR::null(),
            &si,
            &mut pi,
        )
    }
    .map_err(|e| format!("{} could not be started: {e}", hh.display()))?;
    // SAFETY: both handles were just returned by CreateProcessW and are closed once.
    unsafe {
        let _ = CloseHandle(pi.hThread);
        let _ = CloseHandle(pi.hProcess);
    }
    Ok(Opened { page, hh: hh_s, url })
}

/// Ask every top-level window of class [`HELP_WINDOW_CLASS`] titled exactly
/// [`HELP_WINDOW_TITLE`] to close (`WM_CLOSE`), so a new help request replaces the old window
/// instead of stacking another. Returns how many were asked.
#[cfg(windows)]
pub fn close_earlier_windows() -> usize {
    use windows::Win32::Foundation::{HWND, LPARAM, LPARAM as LP, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowTextW, PostMessageW, WM_CLOSE};
    use windows::core::BOOL;

    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let mut class = [0u16; 64];
        let mut title = [0u16; 128];
        // SAFETY: hwnd comes from EnumWindows; the buffers are writable with the lengths given.
        let (c, t) = unsafe { (GetClassNameW(hwnd, &mut class), GetWindowTextW(hwnd, &mut title)) };
        let class = String::from_utf16_lossy(&class[..c.max(0) as usize]);
        let title = String::from_utf16_lossy(&title[..t.max(0) as usize]);
        if class == HELP_WINDOW_CLASS && title == HELP_WINDOW_TITLE {
            // SAFETY: lparam is the address of the counter close_earlier_windows passed, alive
            // for the whole EnumWindows call.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LP(0));
                *(lparam.0 as *mut usize) += 1;
            }
        }
        BOOL(1)
    }
    let mut count = 0usize;
    // SAFETY: the callback only reads window names and posts WM_CLOSE; the counter outlives the call.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut count as *mut usize as isize)) };
    count
}

#[cfg(test)]
mod tests {
    use super::{Manual, Nav, Route, nav_action, routes};

    /// Leg 20's addendum as revised (two choices): the fallback order as a pure function of the
    /// choice and what is present, for both choices and every missing-piece case.
    #[test]
    fn the_fallback_order_follows_the_choice_and_what_is_present() {
        use Route::{HelpViewer, Online, Window};
        let cases: [(Manual, bool, bool, &[Route]); 8] = [
            (Manual::Revival, true, true, &[Window, HelpViewer, Online]),
            (Manual::Revival, false, true, &[HelpViewer, Online]),
            (Manual::Revival, true, false, &[Window, Online]),
            (Manual::Revival, false, false, &[Online]),
            (Manual::Online, true, true, &[Online, Window, HelpViewer]),
            (Manual::Online, false, true, &[Online, HelpViewer]),
            (Manual::Online, true, false, &[Online, Window]),
            (Manual::Online, false, false, &[Online]),
        ];
        for (choice, window, chm, want) in cases {
            assert_eq!(routes(choice, window, chm), want, "{choice:?}, window {window}, help file {chm}");
        }
    }

    /// Leg 20's addendum: only pages inside the pages folder load in the window; http(s) goes to
    /// the browser; anything else, a file outside the folder included, is refused.
    #[test]
    fn the_window_loads_only_its_own_pages() {
        let pages = r"C:\Users\Pat Smith\AppData\Local\CyberStormRevival\manual\pages";
        let page = super::file_url(&format!(r"{pages}\html\bioderm_biographies.htm"), Some("tola"));
        assert_eq!(page, "file:///C:/Users/Pat%20Smith/AppData/Local/CyberStormRevival/manual/pages/html/bioderm_biographies.htm#tola");
        assert_eq!(nav_action(&page, pages), Nav::Allow);
        assert_eq!(nav_action(&page.to_ascii_uppercase().replacen("FILE", "file", 1), pages), Nav::Allow, "case does not matter");
        assert_eq!(nav_action("file:///C:/Users/Pat%20Smith/AppData/Local/CyberStormRevival/manual/pages/images/a.gif", pages), Nav::Allow);
        assert_eq!(nav_action("https://www.corgo.org/cs-help/", pages), Nav::Browser);
        assert_eq!(nav_action("http://example.com/", pages), Nav::Browser);
        assert_eq!(nav_action("file:///C:/Windows/win.ini", pages), Nav::Refuse, "a file outside the folder");
        assert_eq!(nav_action("file:///C:/Users/Pat%20Smith/AppData/Local/CyberStormRevival/manual/pages/../secret.txt", pages), Nav::Refuse);
        assert_eq!(nav_action("file:///C:/Users/Pat%20Smith/AppData/Local/CyberStormRevival/manual/pages%2F..%2Fx.htm", pages), Nav::Refuse);
        assert_eq!(nav_action("file:///C:/Users/Pat%20Smith/AppData/Local/CyberStormRevival/manual/pagesX/a.htm", pages), Nav::Refuse, "a sibling folder");
        assert_eq!(nav_action("javascript:alert(1)", pages), Nav::Refuse);
        assert_eq!(nav_action("data:text/html,hi", pages), Nav::Refuse);
        assert_eq!(nav_action("about:blank", pages), Nav::Refuse);
    }

    /// Leg 20's addendum: a file that is not a help file is refused, and nothing is written.
    #[test]
    fn unpacking_a_file_that_is_not_a_help_file_fails() {
        let root = std::env::temp_dir().join(format!("revival-unpack-bad-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("bad.chm"), b"ITSF but not really a help file").unwrap();
        assert!(super::unpack_pages(&root.join("bad.chm"), &root.join("pages")).is_err());
        assert!(!root.join("pages").join(super::PAGES_MANIFEST).exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Leg 20's addendum: the real help file (`resources/help/METALSTO.chm`, a build input kept
    /// out of git, so ignored by default) unpacks to its 259 files with the contents page, the
    /// manifest checks out, a second unpack writes nothing, and a changed page is put back.
    /// `cargo test -- --ignored the_real_help_file` runs it where the file is present.
    #[test]
    #[ignore]
    fn the_real_help_file_unpacks_and_checks() {
        let chm = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/help/METALSTO.chm");
        let pages = std::env::temp_dir().join(format!("revival-unpack-real-{}", std::process::id()));
        let (written, total) = super::unpack_pages(&chm, &pages).unwrap();
        assert_eq!((written, total), (259, 259));
        assert_eq!(super::check_pages(&pages), Ok(259));
        assert_eq!(super::unpack_pages(&chm, &pages).unwrap(), (0, 259), "a rebuild writes nothing");
        std::fs::write(pages.join("html").join("contents.htm"), b"changed").unwrap();
        assert!(super::check_pages(&pages).is_err(), "a changed page is seen");
        assert_eq!(super::unpack_pages(&chm, &pages).unwrap(), (1, 259), "and put back");
        std::fs::remove_dir_all(&pages).unwrap();
    }

    /// Design leg 22: the bundled copy is written when missing, left alone when current, and
    /// rewritten when a file differs.
    #[test]
    fn the_bundled_copy_is_refreshed_only_when_it_differs() {
        let dir = std::env::temp_dir().join(format!("revival-bundled-help-{}", std::process::id())).join(super::BUNDLED_DIR);
        let files: [(&str, &[u8]); 2] = [("METALSTO.chm", b"help"), ("RBXIT-HELP-LICENSE.txt", b"licence")];
        assert_eq!(super::refresh_copy(&dir, &files), Ok(2));
        assert_eq!(super::refresh_copy(&dir, &files), Ok(0), "already current");
        std::fs::write(dir.join("METALSTO.chm"), b"old help").unwrap();
        assert_eq!(super::refresh_copy(&dir, &files), Ok(1), "a changed file is written again");
        assert_eq!(std::fs::read(dir.join("METALSTO.chm")).unwrap(), b"help");
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    use super::*;
    use std::collections::BTreeSet;

    const MANIFEST: &str = include_str!("../resources/help/metalsto-manifest.txt");
    const TOPICS: &str = include_str!("../resources/help/helplink-topics.txt");

    /// The manifest's lines (comments left out).
    fn manifest() -> BTreeSet<&'static str> {
        MANIFEST.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect()
    }

    /// The 67 (id, topic) pairs of the checked-in topic list.
    fn topics() -> Vec<(u32, &'static str)> {
        TOPICS
            .lines()
            .filter(|l| !l.starts_with('#'))
            .map(|l| {
                let (id, t) = l.split_once('\t').expect("id<TAB>topic");
                (id.parse().unwrap(), t)
            })
            .collect()
    }

    /// Every right-hand side of `table` names a page in `manifest`, and every anchor a name
    /// present in that page. Returns the first entry that does not.
    fn check_table(table: &[(&str, &str)], manifest: &BTreeSet<&str>) -> Result<(), String> {
        for (topic, target) in table {
            let page = target.split('#').next().unwrap();
            if !manifest.contains(page) {
                return Err(format!("{topic}: page {page} is not in the help file"));
            }
            if target.contains('#') && !manifest.contains(target) {
                return Err(format!("{topic}: anchor {target} is not in the help file"));
            }
        }
        Ok(())
    }

    #[test]
    fn every_table_entry_is_in_the_shipped_help_file() {
        check_table(TABLE, &manifest()).unwrap();
        assert!(manifest().contains(CONTENTS_PAGE));
    }

    /// Negative control: an entry pointed at an anchor the page does not have, or a page the
    /// file does not have, fails the same check.
    #[test]
    fn the_manifest_check_refuses_a_missing_anchor_or_page() {
        let m = manifest();
        let bad_anchor = [("Tola", "html/bioderm_biographies.htm#no_such_anchor")];
        assert!(check_table(&bad_anchor, &m).unwrap_err().contains("anchor"));
        let bad_page = [("Briefing", "html/briefing.htm")];
        assert!(check_table(&bad_page, &m).unwrap_err().contains("page"));
        let wrong_case = [("Main_Menu", "html/Main_Menu.htm")];
        assert!(check_table(&wrong_case, &m).is_err(), "pages are spelled as the file stores them");
    }

    #[test]
    fn all_67_topics_resolve_and_the_table_covers_each() {
        let t = topics();
        assert_eq!(t.len(), 67);
        assert_eq!(t.iter().map(|(i, _)| *i).collect::<Vec<_>>(), (1..=67).collect::<Vec<_>>());
        let m = manifest();
        for (id, topic) in &t {
            let page = page_for(topic);
            assert!(m.contains(page), "id {id} {topic:?} -> {page}");
            if *id != 1 {
                assert!(TABLE.iter().any(|(k, _)| k == topic), "id {id} {topic:?} has no entry of its own");
            }
        }
        // The pages the design names for the special cases.
        assert_eq!(page_for("Briefing"), "html/select_mission.htm#2no9vp");
        assert_eq!(page_for("Persis"), "html/bioderm_biographies.htm#3.ft2c");
        assert_eq!(page_for("Terrain"), "html/preferences.htm#1trhxuo");
        assert_eq!(page_for("NKNOWN_HELP_LINK: QuickRef"), CONTENTS_PAGE);
        // 22 Bioderms under their own lower-case name, 8 under other anchors.
        let bioderms: Vec<_> = t.iter().filter(|(i, _)| (32..=61).contains(i)).collect();
        assert_eq!(bioderms.len(), 30);
        let own = bioderms.iter().filter(|(_, n)| page_for(n).ends_with(&format!("#{}", n.to_ascii_lowercase()))).count();
        assert_eq!(own, 22);
    }

    #[test]
    fn page_for_ignores_case_and_falls_back_to_contents() {
        assert_eq!(page_for("main_menu"), "html/main_menu.htm");
        assert_eq!(page_for("MAIN_MENU"), "html/main_menu.htm");
        assert_eq!(page_for(" Tola "), "html/bioderm_biographies.htm#tola");
        assert_eq!(page_for(""), CONTENTS_PAGE);
        assert_eq!(page_for("Nothing_Like_This"), CONTENTS_PAGE);
    }

    /// The command line the game writes for every one of the 67 topics, with and without a folder
    /// holding spaces, gives back exactly the topic.
    #[test]
    fn the_topic_is_read_from_the_games_command_line() {
        for (_, topic) in topics() {
            let want = if topic.is_empty() { "Contents" } else { topic };
            for folder in [r"C:\Games\CyberStorm\game\", r"C:\Program Files (x86)\My -i Games\game\", ""] {
                let cmd = format!("{folder}MANUAL\\MVIEWER2 -i {topic} METALSTO.MVB");
                assert_eq!(topic_from_command_line(&cmd), want, "{cmd}");
            }
            let quoted = format!("\"Z:\\a b\\MANUAL\\MVIEWER2.EXE\" -i {topic} METALSTO.MVB");
            assert_eq!(topic_from_command_line(&quoted), want, "{quoted}");
        }
        assert_eq!(topic_from_command_line("MANUAL\\MVIEWER2 -i NKNOWN_HELP_LINK: QuickRef METALSTO.MVB"), "NKNOWN_HELP_LINK: QuickRef");
        assert_eq!(topic_from_command_line("MVIEWER2.EXE"), "Contents");
        assert_eq!(topic_from_command_line(""), "Contents");
        assert_eq!(topic_from_command_line("MVIEWER2.EXE METALSTO.MVB"), "Contents");
        assert_eq!(topic_from_command_line("MVIEWER2.EXE -i"), "Contents");
        assert_eq!(topic_from_command_line("MVIEWER2.EXE -i METALSTO.MVB"), "Contents");
    }

    #[test]
    fn the_viewer_gets_one_quoted_address_for_a_path_with_spaces() {
        let url = its_url(r"C:\Program Files\Cyber Storm\game\MANUAL\METALSTO.chm", "html/bioderm_biographies.htm#tola");
        assert_eq!(url, r"ms-its:C:\Program Files\Cyber Storm\game\MANUAL\METALSTO.chm::/html/bioderm_biographies.htm#tola");
        let cmd = hh_command_line(r"C:\Windows\hh.exe", &url);
        assert_eq!(cmd, format!("\"C:\\Windows\\hh.exe\" \"{url}\""));
        assert_eq!(cmd.matches('"').count(), 4, "exactly two quoted parts: the program and one argument");
    }
}
