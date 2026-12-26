//! The game's help topics mapped to pages of mj.Jernigan's rebuilt help file `METALSTO.chm`
//! (Revival's offline help), and the one way both programs open it.
//!
//! The game asks for help by running `MANUAL\MVIEWER2 -i <topic> METALSTO.MVB`, where the topic is
//! a name from the game's `HelpLink.bin`, never a number (read from the game's code). Revival puts
//! its own small help opener at that name (`src/bin/mviewer2.rs`), which reads the topic with
//! [`topic_from_command_line`], finds the page with [`page_for`] and opens it in the Windows help
//! viewer with [`open_page`]. Welcome's Game manual button uses the same [`open_page`] for the
//! contents page.
//!
//! Revival keeps no list of the game's topic names. [`TABLE`] names a page of the help file for
//! each topic id; install step 11 reads the names from the player's own `CYBDATA1.RBX`
//! ([`help_links_from_archive`]) and writes them beside the opener ([`TOPICS_NAME`]), which turns
//! a name back into an id. The pages are checked by the
//! unit tests below against `resources/help/metalsto-manifest.txt` (every page and anchor of the
//! shipped file, made by `tools/help-manifest.sh`); the ignored test
//! `the_players_help_topics_resolve` checks the names of a real game copy. Pure except
//! [`open_page`] and [`close_earlier_windows`], which are Windows-only.

/// The help file's name in the game's `MANUAL` folder (English; every supported edition asks for
/// `METALSTO`).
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
/// The title of the help file's window (its `#SYSTEM` window definition).
pub const HELP_WINDOW_TITLE: &str = "Herc Commander's Guide";
/// The environment variable naming a file the opener appends one line per request to. Tests only.
pub const TRACE_VAR: &str = "CSR_HELP_TRACE";
/// Microsoft's WebView2 loader, beside the opener: loaded at run time by full path for Revival's
/// manual window, never linked, so the opener starts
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
/// bundled copy of the manual, which the Game manual button opens before any install (by
/// default). Uninstall removes it.
pub const BUNDLED_DIR: &str = "manual";
/// The files of the bundled copy: every help file install step 11 writes, so the opener there can
/// show Revival's window, then the help viewer, as in the game folder.
pub const BUNDLED_FILES: [&str; 6] = [CHM_NAME, OPENER_NAME, LICENSE_NAME, README_NAME, LOADER_NAME, LOADER_LICENSE_NAME];

/// Which manual the game's Help menu and the Game manual button open (two choices),
/// saved as `manual` in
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
/// refused (the window must not become a browser).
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
/// current). The bundled help copy's refresh.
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

/// The page in the help file for each topic id of the game's `HelpLink.bin` (ids 2 to 67; id 1
/// is empty and the game sends nothing for it). The game sends the topic's name, not its id, so
/// the opener finds the id by name in [`TOPICS_NAME`], which install step 11 writes from the
/// player's own copy of the game ([`read_help_links`]): Revival keeps no list of the topic names.
/// The pages are named as the help file names them, often after their topic.
/// Pages are spelled as the help file stores them (lower case); anchors are the ones present in
/// the page. Built 2026-12-08 from `HelpLink.bin` and the pages of `METALSTO.chm` r7 read
/// first-hand:
/// - ids whose topic has a page of its own (2, 5 to 24, 26 to 31, 66, 67): `html/<the topic in
///   lower case>.htm`;
/// - the 30 Bioderms (32 to 61): `html/bioderm_biographies.htm#<anchor>`. 22 anchors are the
///   Bioderm's name in lower case; the other 8 sections sit under other anchors, found from the
///   heading that follows each (two headings spell the name differently from the topic);
/// - the briefing (25): `html/select_mission.htm#2no9vp`, the anchor on the paragraph about the
///   mission briefing, the only page text describing it (`command_center.htm` and
///   `launch_mission.htm` do not mention it);
/// - the four Prefs pages (62 to 65): their sections of `html/preferences.htm`, which carry
///   anchors under other names, so each opens at its own section rather than at the page top;
/// - ids 3 and 4, which hold no `#` and so reach the opener with their first letter cut off:
///   the contents page.
///
/// Ids that share a topic name share a page, so finding the first id with a name gives the same
/// page as any other.
pub const TABLE: &[(u32, &str)] = &[
    (2, CONTENTS_PAGE),
    (3, CONTENTS_PAGE),
    (4, CONTENTS_PAGE),
    (5, "html/main_menu.htm"),
    (6, "html/difficulty_levels.htm"),
    (7, "html/quick_encounter.htm"),
    (8, "html/multi_player_menu.htm"),
    (9, "html/creator_options.htm"),
    (10, "html/tutorial.htm"),
    (11, "html/herc_base_menu.htm"),
    (12, "html/herc_bay.htm"),
    (13, "html/purchase_new_herc.htm"),
    (14, "html/purchase_new_herc.htm"),
    (15, "html/manage_hercs.htm"),
    (16, "html/manage_hercs.htm"),
    (17, "html/manage_hercs.htm"),
    (18, "html/bioderm_facility.htm"),
    (19, "html/biovat.htm"),
    (20, "html/medvat.htm"),
    (21, "html/virtual_reality_enhancement_center.htm"),
    (22, "html/stand_by.htm"),
    (23, "html/command_center.htm"),
    (24, "html/select_mission.htm"),
    (25, "html/select_mission.htm#2no9vp"),
    (26, "html/corporate_database.htm"),
    (27, CONTENTS_PAGE),
    (28, "html/views_and_navigation.htm"),
    (29, "html/damage_model.htm"),
    (30, "html/pilot_status.htm"),
    (31, "html/views_and_navigation.htm"),
    (32, "html/bioderm_biographies.htm#tola"),
    (33, "html/bioderm_biographies.htm#xian"),
    (34, "html/bioderm_biographies.htm#garan"),
    (35, "html/bioderm_biographies.htm#kyoko"),
    (36, "html/bioderm_biographies.htm#nura"),
    (37, "html/bioderm_biographies.htm#3.ft2c"),
    (38, "html/bioderm_biographies.htm#imra"),
    (39, "html/bioderm_biographies.htm#kouras"),
    (40, "html/bioderm_biographies.htm#1shv_o9"),
    (41, "html/bioderm_biographies.htm#borok"),
    (42, "html/bioderm_biographies.htm#jamax"),
    (43, "html/bioderm_biographies.htm#jath"),
    (44, "html/bioderm_biographies.htm#uru"),
    (45, "html/bioderm_biographies.htm#elana"),
    (46, "html/bioderm_biographies.htm#jarvis"),
    (47, "html/bioderm_biographies.htm#crow"),
    (48, "html/bioderm_biographies.htm#andra"),
    (49, "html/bioderm_biographies.htm#i6d64j"),
    (50, "html/bioderm_biographies.htm#i6cx4j"),
    (51, "html/bioderm_biographies.htm#i6cwvs"),
    (52, "html/bioderm_biographies.htm#maia"),
    (53, "html/bioderm_biographies.htm#kaesar"),
    (54, "html/bioderm_biographies.htm#vyrl"),
    (55, "html/bioderm_biographies.htm#tarn"),
    (56, "html/bioderm_biographies.htm#.bu8b"),
    (57, "html/bioderm_biographies.htm#1gdg_5c"),
    (58, "html/bioderm_biographies.htm#4l5bu."),
    (59, "html/bioderm_biographies.htm#jai"),
    (60, "html/bioderm_biographies.htm#tarsus"),
    (61, "html/bioderm_biographies.htm#boto"),
    (62, "html/preferences.htm#350654e"),
    (63, "html/preferences.htm#2w2b_ho"),
    (64, "html/preferences.htm#r70rjp"),
    (65, "html/preferences.htm#1trhxuo"),
    (66, "html/strategy_tips.htm"),
    (67, "html/walkthrough.htm"),
];

/// The file install step 11 writes beside the opener in the game's `MANUAL` folder: one line
/// `<id><TAB><topic>` per topic of the player's own `HelpLink.bin`, the topic as the game sends
/// it ([`read_help_links`]). The opener reads it ([`parse_topics`]) to turn the topic it is sent
/// into an id of [`TABLE`].
pub const TOPICS_NAME: &str = "help-topics.txt";

/// The game's help-topic table inside `CYBDATA1.RBX`: packed (`PKX:`) on the 1.00 disc, stored
/// as it is in the 1.1 update and the GOG copy; the same table either way.
pub const HELPLINK_ENTRY: &str = "HELPLINK.BIN";

/// The page of topic id `id` in [`TABLE`], if it has one.
pub fn page_for_id(id: u32) -> Option<&'static str> {
    TABLE.iter().find(|(i, _)| *i == id).map(|(_, p)| *p)
}

/// The page for `topic` (matched ignoring case and surrounding spaces) given the player's topics
/// `links` (id and topic, as [`read_help_links`] gives them): the page of the first id whose
/// topic it is, or [`CONTENTS_PAGE`] for anything else (an empty topic, a topic not in `links`,
/// no `links` at all).
pub fn page_for(topic: &str, links: &[(u32, String)]) -> &'static str {
    let t = topic.trim();
    if t.is_empty() {
        return CONTENTS_PAGE;
    }
    links.iter().find(|(_, k)| k.trim().eq_ignore_ascii_case(t)).and_then(|(id, _)| page_for_id(*id)).unwrap_or(CONTENTS_PAGE)
}

/// Read a little-endian `u32` at `at` of `b`.
fn le32(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// The topics of a `HelpLink.bin` (packed with `PKX:` or not), as the game sends them: for each
/// id with a non-empty string, the id and the string from its second character on (the game
/// always skips the first character, a `#` in all but two). Ids with an empty string are left
/// out (the game sends nothing for them).
///
/// The layout (read from the game's string-table loader): six `u32` words, the first two the
/// lowest and highest id; at byte 24, one `u32` offset per id plus one closing offset, each
/// from the start of the file; at each offset, the id's string, ended by a NUL byte. Errors name
/// what is wrong.
pub fn read_help_links(bytes: &[u8]) -> Result<Vec<(u32, String)>, String> {
    let unpacked;
    let b = if bytes.starts_with(&crate::picture::PKX_MAGIC) {
        unpacked = crate::picture::pkx_read(bytes).map_err(|e| e.to_string())?.data;
        &unpacked[..]
    } else {
        bytes
    };
    let short = || "the help-topic table ends early".to_string();
    let (lo, hi) = (le32(b, 0).ok_or_else(short)?, le32(b, 4).ok_or_else(short)?);
    if lo == 0 || hi < lo || hi - lo > 4096 {
        return Err(format!("the help-topic table names ids {lo} to {hi}"));
    }
    let mut out = Vec::new();
    for (n, id) in (lo..=hi).enumerate() {
        let at = le32(b, 24 + 4 * n).ok_or_else(short)? as usize;
        let rest = b.get(at..).ok_or_else(|| format!("topic {id} starts past the end of the table"))?;
        let end = rest.iter().position(|&c| c == 0).ok_or_else(|| format!("topic {id} has no end"))?;
        let s: String = rest[..end].iter().map(|&c| char::from(c)).collect();
        if !s.is_empty() {
            out.push((id, s.chars().skip(1).collect()));
        }
    }
    Ok(out)
}

/// The topics of the `HelpLink.bin` inside a `CYBDATA1.RBX` archive ([`HELPLINK_ENTRY`], its
/// name matched ignoring case), as [`read_help_links`] gives them.
pub fn help_links_from_archive(rbx: &[u8]) -> Result<Vec<(u32, String)>, String> {
    let a = crate::rbx::Archive::parse(rbx).map_err(|e| e.to_string())?;
    let e = a
        .entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case(HELPLINK_ENTRY))
        .ok_or_else(|| format!("{HELPLINK_ENTRY} is not in the archive"))?;
    read_help_links(&e.data)
}

/// The text of [`TOPICS_NAME`] for `links`: one `<id><TAB><topic>` line each, ended by CR LF.
pub fn format_topics(links: &[(u32, String)]) -> String {
    links.iter().map(|(id, t)| format!("{id}\t{t}\r\n")).collect()
}

/// The topics in the text of [`TOPICS_NAME`]; lines that are not `<id><TAB><topic>` are skipped.
pub fn parse_topics(text: &str) -> Vec<(u32, String)> {
    text.lines()
        .filter_map(|l| {
            let (id, t) = l.split_once('\t')?;
            Some((id.trim().parse().ok()?, t.to_string()))
        })
        .collect()
}

/// The topics in `dir`'s [`TOPICS_NAME`], or none when it is missing or unreadable (every topic
/// then opens the contents page).
pub fn load_topics(dir: &std::path::Path) -> Vec<(u32, String)> {
    std::fs::read(dir.join(TOPICS_NAME)).map(|b| parse_topics(&String::from_utf8_lossy(&b))).unwrap_or_default()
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

/// Open `page` of the help file in `manual_dir`: close any earlier help window
/// ([`close_earlier_windows`]), then start `%SystemRoot%\hh.exe` (its full path from
/// `GetWindowsDirectoryW`) with the one argument [`its_url`], through `CreateProcessW` with an
/// explicit program path (no shell), and return at once. Errors, opening nothing, when the help
/// file or `hh.exe` is missing or the program cannot be started; the caller then opens the web
/// manual.
#[cfg(windows)]
pub fn open_page(manual_dir: &std::path::Path, page: &'static str) -> Result<Opened, String> {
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

/// Whether a top-level window with class name `class` and title `title` is an earlier help
/// window [`close_earlier_windows`] closes: class [`HELP_WINDOW_CLASS`] and title
/// [`HELP_WINDOW_TITLE`], both exactly (case counts), so no other HTML Help window is touched.
pub fn is_help_window(class: &str, title: &str) -> bool {
    class == HELP_WINDOW_CLASS && title == HELP_WINDOW_TITLE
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
        if is_help_window(&class, &title) {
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

    /// Only the manual's own help window is closed: the class and the title must both match
    /// exactly, so another HTML Help window, or a window that only shares the title, is left alone.
    #[test]
    fn only_the_manuals_help_window_is_closed() {
        use super::{HELP_WINDOW_CLASS, HELP_WINDOW_TITLE, is_help_window};
        assert!(is_help_window(HELP_WINDOW_CLASS, HELP_WINDOW_TITLE));
        assert!(!is_help_window(HELP_WINDOW_CLASS, "Windows Help"));
        assert!(!is_help_window("Notepad", HELP_WINDOW_TITLE));
        assert!(!is_help_window(HELP_WINDOW_CLASS, &HELP_WINDOW_TITLE.to_uppercase()));
        assert!(!is_help_window("", ""));
    }

    /// The two manual choices: the fallback order as a pure function of the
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

    /// The manual window: only pages inside the pages folder load in the window; http(s) goes to
    /// the browser; anything else, a file outside the folder included, is refused.
    #[test]
    fn the_window_loads_only_its_own_pages() {
        let pages = r"C:\Users\Pat Smith\AppData\Local\CyberStormRevival\manual\pages";
        let page = super::file_url(&format!(r"{pages}\html\bioderm_biographies.htm"), Some("tola"));
        assert_eq!(page, "file:///C:/Users/Pat%20Smith/AppData/Local/CyberStormRevival/manual/pages/html/bioderm_biographies.htm#tola");
        assert_eq!(nav_action(&page, pages), Nav::Allow);
        assert_eq!(nav_action(&page.to_ascii_uppercase().replacen("FILE", "file", 1), pages), Nav::Allow, "case does not matter");
        assert_eq!(nav_action("file:///C:/Users/Pat%20Smith/AppData/Local/CyberStormRevival/manual/pages/images/a.gif", pages), Nav::Allow);
        assert_eq!(nav_action("https://opencyberstorm.net/original/help/", pages), Nav::Browser);
        assert_eq!(nav_action("http://example.com/", pages), Nav::Browser);
        assert_eq!(nav_action("file:///C:/Windows/win.ini", pages), Nav::Refuse, "a file outside the folder");
        assert_eq!(nav_action("file:///C:/Users/Pat%20Smith/AppData/Local/CyberStormRevival/manual/pages/../secret.txt", pages), Nav::Refuse);
        assert_eq!(nav_action("file:///C:/Users/Pat%20Smith/AppData/Local/CyberStormRevival/manual/pages%2F..%2Fx.htm", pages), Nav::Refuse);
        assert_eq!(nav_action("file:///C:/Users/Pat%20Smith/AppData/Local/CyberStormRevival/manual/pagesX/a.htm", pages), Nav::Refuse, "a sibling folder");
        assert_eq!(nav_action("javascript:alert(1)", pages), Nav::Refuse);
        assert_eq!(nav_action("data:text/html,hi", pages), Nav::Refuse);
        assert_eq!(nav_action("about:blank", pages), Nav::Refuse);
    }

    /// The manual window: a file that is not a help file is refused, and nothing is written.
    #[test]
    fn unpacking_a_file_that_is_not_a_help_file_fails() {
        let root = std::env::temp_dir().join(format!("revival-unpack-bad-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("bad.chm"), b"ITSF but not really a help file").unwrap();
        assert!(super::unpack_pages(&root.join("bad.chm"), &root.join("pages")).is_err());
        assert!(!root.join("pages").join(super::PAGES_MANIFEST).exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The manual window: the real help file (`resources/help/METALSTO.chm`, a build input kept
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

    /// The bundled copy is written when missing, left alone when current, and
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
    /// The manifest's lines (comments left out).
    fn manifest() -> BTreeSet<&'static str> {
        MANIFEST.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect()
    }

    /// A made-up `HelpLink.bin`: ids from `lo` on, one per string of `strings`, laid out as the
    /// game's (six header words, the offsets, the NUL-ended strings). No text of the game's.
    fn help_link_bin(lo: u32, strings: &[&str]) -> Vec<u8> {
        let n = strings.len() as u32;
        let mut b = Vec::new();
        for w in [lo, lo + n - 1, n + 1, 0, 0, 0] {
            b.extend_from_slice(&w.to_le_bytes());
        }
        let mut at = 24 + 4 * (strings.len() + 1);
        let mut offsets = Vec::new();
        for s in strings {
            offsets.push(at as u32);
            at += s.len() + 1;
        }
        offsets.push(at as u32);
        for o in offsets {
            b.extend_from_slice(&o.to_le_bytes());
        }
        for s in strings {
            b.extend_from_slice(s.as_bytes());
            b.push(0);
        }
        b
    }

    /// The made-up table's strings: an empty id, a name sent twice, one without a `#`.
    const MADE_UP: [&str; 5] = ["", "#Alpha_Room", "#Beta", "XOdd_Link: Ref", "#Alpha_Room"];

    /// What the game sends for [`MADE_UP`]: the empty id left out, the first character cut off.
    fn made_up_links() -> Vec<(u32, String)> {
        vec![(2, "Alpha_Room".into()), (3, "Beta".into()), (4, "Odd_Link: Ref".into()), (5, "Alpha_Room".into())]
    }

    #[test]
    fn the_topics_are_read_plain_packed_or_from_the_archive() {
        let plain = help_link_bin(1, &MADE_UP);
        assert_eq!(read_help_links(&plain).unwrap(), made_up_links());
        let packed = crate::picture::pkx_write(&[0; 8], &plain).unwrap();
        assert!(packed.starts_with(b"PKX:"));
        assert_eq!(read_help_links(&packed).unwrap(), made_up_links(), "packed as on the 1.00 disc");
        let entry = |name: &str, data: Vec<u8>| crate::rbx::Entry { name: name.into(), data };
        let archive = crate::rbx::Archive { entries: vec![entry("OTHER.BIN", b"other".to_vec()), entry("HelpLink.bin", packed)] }.write();
        assert_eq!(help_links_from_archive(&archive).unwrap(), made_up_links(), "found by name, ignoring case");
    }

    /// Negative controls: a table that is cut short, names no ids, points past its end or has a
    /// string with no end is refused, and so is an archive without the table.
    #[test]
    fn a_broken_topic_table_is_refused() {
        let good = help_link_bin(1, &MADE_UP);
        assert!(read_help_links(&good[..20]).unwrap_err().contains("ends early"));
        assert!(read_help_links(&good[..26]).unwrap_err().contains("ends early"));
        let mut upside_down = good.clone();
        upside_down[4..8].copy_from_slice(&0u32.to_le_bytes());
        assert!(read_help_links(&upside_down).unwrap_err().contains("names ids"));
        let mut far = good.clone();
        far[24..28].copy_from_slice(&9999u32.to_le_bytes());
        assert!(read_help_links(&far).unwrap_err().contains("past the end"));
        let unended = &good[..good.len() - 1];
        assert!(read_help_links(unended).unwrap_err().contains("no end"));
        let archive = crate::rbx::Archive { entries: vec![crate::rbx::Entry { name: "OTHER.BIN".into(), data: good }] }.write();
        assert!(help_links_from_archive(&archive).unwrap_err().contains("not in the archive"));
    }

    #[test]
    fn the_topics_file_reads_back_what_was_written() {
        let text = format_topics(&made_up_links());
        assert!(text.ends_with("\r\n") && text.lines().count() == 4);
        assert_eq!(parse_topics(&text), made_up_links());
        assert_eq!(parse_topics("not a line\n7\tSeven\nx\tbad id\n"), vec![(7, "Seven".to_string())]);
        assert!(load_topics(std::path::Path::new("/no/such/folder")).is_empty());
    }

    /// Every right-hand side of `table` names a page in `manifest`, and every anchor a name
    /// present in that page. Returns the first entry that does not.
    fn check_table(table: &[(u32, &str)], manifest: &BTreeSet<&str>) -> Result<(), String> {
        for (id, target) in table {
            let page = target.split('#').next().unwrap();
            if !manifest.contains(page) {
                return Err(format!("{id}: page {page} is not in the help file"));
            }
            if target.contains('#') && !manifest.contains(target) {
                return Err(format!("{id}: anchor {target} is not in the help file"));
            }
        }
        Ok(())
    }

    #[test]
    fn every_table_entry_is_in_the_shipped_help_file() {
        check_table(TABLE, &manifest()).unwrap();
        assert!(manifest().contains(CONTENTS_PAGE));
        assert_eq!(TABLE.iter().map(|(i, _)| *i).collect::<Vec<_>>(), (2..=67).collect::<Vec<_>>(), "ids 2 to 67, once each, in order");
        assert_eq!(TABLE.iter().filter(|(_, p)| p.starts_with("html/bioderm_biographies.htm#")).count(), 30);
        assert_eq!(page_for_id(25), Some("html/select_mission.htm#2no9vp"));
        assert_eq!(page_for_id(3), Some(CONTENTS_PAGE));
        assert_eq!(page_for_id(1), None);
        assert_eq!(page_for_id(68), None);
    }

    /// Negative control: an entry pointed at an anchor the page does not have, or a page the
    /// file does not have, fails the same check.
    #[test]
    fn the_manifest_check_refuses_a_missing_anchor_or_page() {
        let m = manifest();
        let bad_anchor = [(32, "html/bioderm_biographies.htm#no_such_anchor")];
        assert!(check_table(&bad_anchor, &m).unwrap_err().contains("anchor"));
        let bad_page = [(25, "html/briefing.htm")];
        assert!(check_table(&bad_page, &m).unwrap_err().contains("page"));
        let wrong_case = [(5, "html/Main_Menu.htm")];
        assert!(check_table(&wrong_case, &m).is_err(), "pages are spelled as the file stores them");
    }

    #[test]
    fn page_for_finds_the_id_by_name_ignoring_case() {
        let links = vec![(5, "Alpha_Room".to_string()), (32, "Beta".into()), (4, "Odd_Link: Ref".into()), (27, "Alpha_Room".into())];
        assert_eq!(page_for("Alpha_Room", &links), page_for_id(5).unwrap());
        assert_eq!(page_for("ALPHA_ROOM", &links), page_for_id(5).unwrap(), "case");
        assert_eq!(page_for(" beta ", &links), page_for_id(32).unwrap(), "spaces");
        assert_eq!(page_for("Odd_Link: Ref", &links), CONTENTS_PAGE);
        assert_eq!(page_for("", &links), CONTENTS_PAGE);
        assert_eq!(page_for("Nothing_Like_This", &links), CONTENTS_PAGE);
        assert_eq!(page_for("Alpha_Room", &[]), CONTENTS_PAGE, "no topics file: the contents page");
        assert_eq!(page_for("Contents", &[]), CONTENTS_PAGE, "the Game manual button's topic");
        // A made-up name never stands for a real one.
        assert_ne!(page_for("Alpha_Room", &links), page_for_id(32).unwrap());
    }

    /// The command line the game writes for each made-up topic, with and without a folder
    /// holding spaces, gives back exactly the topic.
    #[test]
    fn the_topic_is_read_from_the_games_command_line() {
        for (_, topic) in made_up_links() {
            let topic = topic.as_str();
            for folder in [r"C:\Games\CyberStorm\game\", r"C:\Program Files (x86)\My -i Games\game\", ""] {
                let cmd = format!("{folder}MANUAL\\MVIEWER2 -i {topic} METALSTO.MVB");
                assert_eq!(topic_from_command_line(&cmd), topic, "{cmd}");
            }
            let quoted = format!("\"Z:\\a b\\MANUAL\\MVIEWER2.EXE\" -i {topic} METALSTO.MVB");
            assert_eq!(topic_from_command_line(&quoted), topic, "{quoted}");
        }
        assert_eq!(topic_from_command_line("MANUAL\\MVIEWER2 -i Odd_Link: Ref METALSTO.MVB"), "Odd_Link: Ref");
        assert_eq!(topic_from_command_line("MVIEWER2.EXE"), "Contents");
        assert_eq!(topic_from_command_line(""), "Contents");
        assert_eq!(topic_from_command_line("MVIEWER2.EXE METALSTO.MVB"), "Contents");
        assert_eq!(topic_from_command_line("MVIEWER2.EXE -i"), "Contents");
        assert_eq!(topic_from_command_line("MVIEWER2.EXE -i METALSTO.MVB"), "Contents");
    }

    /// The `CYBDATA1.RBX` of a game copy folder (found ignoring case, at the top or in `CSTORM`).
    fn archive_in(dir: &std::path::Path) -> Vec<u8> {
        for sub in ["", "CSTORM", "cstorm"] {
            if let Ok(rd) = std::fs::read_dir(dir.join(sub)) {
                for e in rd.flatten() {
                    if e.file_name().to_string_lossy().eq_ignore_ascii_case("CYBDATA1.RBX") {
                        return std::fs::read(e.path()).unwrap();
                    }
                }
            }
        }
        panic!("no CYBDATA1.RBX in {}", dir.display());
    }

    /// The player's own topics, from a real game copy: the disc's (`CYBERSTORM_PRISTINE`, or
    /// `cd-pristine` in `CYBERSTORM_GAME_DIR`), and a GOG copy's too when `CYBERSTORM_GOG` names
    /// one. Every topic finds the page of its own id (so ids that share a name share a page), a
    /// topic with a page of its own finds `html/<topic in lower case>.htm`, 22 of the 30 Bioderms
    /// sit under their own name, and the GOG copy's topics equal the disc's. Prints each id's page
    /// (never a name). Nothing of the game's is kept.
    #[test]
    #[ignore = "needs a copy of the game: CYBERSTORM_PRISTINE or CYBERSTORM_GAME_DIR"]
    fn the_players_help_topics_resolve() {
        let disc = std::env::var_os("CYBERSTORM_PRISTINE").map(std::path::PathBuf::from).unwrap_or_else(|| {
            let root = std::env::var_os("CYBERSTORM_GAME_DIR").expect("set CYBERSTORM_PRISTINE or CYBERSTORM_GAME_DIR");
            std::path::PathBuf::from(root).join("cd-pristine")
        });
        let links = help_links_from_archive(&archive_in(&disc)).unwrap();
        assert_eq!(links.iter().map(|(i, _)| *i).collect::<Vec<_>>(), (2..=67).collect::<Vec<_>>(), "ids 2 to 67 hold a topic");
        let m = manifest();
        let own_page: Vec<u32> = [2].into_iter().chain(5..=24).chain(26..=31).chain([66, 67]).collect();
        let mut own_name = 0;
        for (id, name) in &links {
            let page = page_for(name, &links);
            assert_eq!(Some(page), page_for_id(*id), "id {id}");
            assert!(m.contains(page.split('#').next().unwrap()), "id {id}: {page}");
            if own_page.contains(id) && *id != 2 && *id != 27 {
                assert_eq!(page, format!("html/{}.htm", name.to_ascii_lowercase()), "id {id}");
            }
            if (32..=61).contains(id) && page.ends_with(&format!("#{}", name.to_ascii_lowercase())) {
                own_name += 1;
            }
            println!("{id}\t{page}");
        }
        assert_eq!(own_name, 22);
        if let Some(gog) = std::env::var_os("CYBERSTORM_GOG") {
            assert_eq!(help_links_from_archive(&archive_in(std::path::Path::new(&gog))).unwrap(), links, "the GOG copy's topics are the disc's");
        }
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
