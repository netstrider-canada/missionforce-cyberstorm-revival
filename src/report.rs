//! Report a problem: a zip on the Desktop with what a helper needs, and a GitHub
//! new-issue page opened in the browser with a short summary already filled in. GitHub cannot
//! take an attachment by URL, so the player drags the zip into the issue; that is the one
//! manual step.
//!
//! The zip (`report-YYYYMMDD-HHMM.zip`, UTC) holds the newest two launcher logs,
//! `launcher.toml`, `install.log`, the edition hashes (the pristine manifest and the working
//! game's patched files), `CSTORM.SET` as hex, and the Windows version and display size. When
//! the game folder has the mod layer, it also holds the loader's `mods.log`, the
//! mods' `settings.toml` and Revival's record `mods\revival.txt`, and the hash list names the
//! loader and each mod DLL; without a mod layer none of these appear. No game data and no
//! screenshots. Every file in it that could hold the Windows user name has it redacted.
//!
//! The summary, title and URL builders are plain Rust and tested on a Linux host; collecting
//! the system details, writing the zip and opening the browser are Windows only.

use crate::error::{Error, Result};
use crate::logging;
use crate::settings::{Music, Settings};
use std::path::{Path, PathBuf};

/// The new-issue page of the public repository.
pub const ISSUE_BASE: &str = "https://github.com/netstrider-canada/missionforce-cyberstorm-revival/issues/new";
/// The issue template the URL selects.
pub const ISSUE_TEMPLATE: &str = "problem.yml";
/// The longest summary put in the issue body (GitHub and browsers cope with longer URLs, but
/// the body is kept short so the URL stays manageable).
pub const SUMMARY_MAX: usize = 2000;

/// Where the report went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportPaths {
    /// The zip on the Desktop.
    pub zip: PathBuf,
    /// The summary text (also inside the zip as `summary.txt`), for [`issue_url`]'s body.
    pub summary: String,
}

/// The Windows and display details a report carries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemInfo {
    /// "Windows 11", "Windows 10" (from the build number; ProductName says 10 on 11).
    pub windows: String,
    /// The feature-update name, e.g. "24H2" (`DisplayVersion`), when present.
    pub display_version: String,
    /// Build and revision, e.g. "26100.2314".
    pub build: String,
    /// Primary display size in pixels.
    pub display: (i32, i32),
    /// Number of monitors.
    pub monitors: i32,
}

impl SystemInfo {
    /// Plain-text lines for `system.txt` and the summary.
    pub fn describe(&self) -> String {
        // The release name ("23H2") is absent on some systems; leave it out rather than a gap.
        let release = if self.display_version.is_empty() { String::new() } else { format!(" {}", self.display_version) };
        format!(
            "Windows: {}{release} (build {})\r\nDisplay: {} x {} pixels, {} monitor(s)\r\n",
            self.windows, self.build, self.display.0, self.display.1, self.monitors
        )
    }
}

/// "Windows 11" for build 22000 and later, "Windows 10" below (the registry's ProductName
/// still says Windows 10 on Windows 11).
pub fn windows_name(build: u32) -> &'static str {
    if build >= 22000 { "Windows 11" } else { "Windows 10" }
}

/// The issue title: `<edition>, <Windows build>, <what went wrong>`.
pub fn title(settings: &Settings, sys: &SystemInfo, problem: &str) -> String {
    let edition = if settings.edition.is_empty() { "edition unknown" } else { &settings.edition };
    let what = if !problem.trim().is_empty() {
        problem.trim().to_string()
    } else if let Some(r) = &settings.last_run {
        format!("exit code {}", r.exit_code)
    } else {
        "problem".to_string()
    };
    format!("{edition}, {} build {}, {what}", sys.windows, sys.build)
}

/// The issue body: settings, last run, system and the last log lines, under
/// [`SUMMARY_MAX`] characters (log lines are dropped from the oldest first, then the text is
/// cut). `problem` is the step or message that failed, if the launcher knows one.
pub fn summary(settings: &Settings, sys: &SystemInfo, problem: &str, last_log_lines: &[String]) -> String {
    let mut head = String::new();
    head += "Please drag the report zip from your Desktop into this issue, and say what happened.\n\n";
    if !problem.trim().is_empty() {
        head += &format!("Problem: {}\n", problem.trim());
    }
    head += &format!("Revival: {}\n", env!("CARGO_PKG_VERSION"));
    head += &format!("Edition: {}\n", if settings.edition.is_empty() { "unknown" } else { &settings.edition });
    head += &format!(
        "Settings: picture: fit, {}, {}, extra terrain {}, hint on menu {}, intro {}, music {} at {}, colour fix {}\n",
        if settings.smooth { "smoothed" } else { "sharp" },
        if settings.fullscreen { "full screen" } else { "window" },
        on(settings.extra_terrain),
        on(settings.hint_on_menu),
        on(settings.play_intro),
        if settings.music == Music::Tracks { "tracks" } else { "off" },
        settings.music_volume,
        on(settings.colour_cycling_fix),
    );
    if let Some(r) = &settings.last_run {
        let size = r.client_size.map(|(w, h)| format!(", window {w} x {h}")).unwrap_or_default();
        head += &format!("Last run: {}, exit code {}, {} s{size}\n", r.when, r.exit_code, r.seconds);
    }
    head += &sys.describe().replace("\r\n", "\n");
    let head = logging::redact(&head);
    let mut lines: Vec<String> = last_log_lines.iter().map(|l| logging::redact(l.trim_end())).collect();
    loop {
        let mut s = head.clone();
        if !lines.is_empty() {
            s += "\nLast log lines:\n```\n";
            for l in &lines {
                s += l;
                s += "\n";
            }
            s += "```\n";
        }
        if s.chars().count() < SUMMARY_MAX {
            return s;
        }
        if lines.is_empty() {
            return s.chars().take(SUMMARY_MAX - 1).collect();
        }
        lines.remove(0);
    }
}

fn on(b: bool) -> &'static str {
    if b { "on" } else { "off" }
}

/// Percent-encode `s` for a URL query value: every byte of its UTF-8 except the unreserved
/// characters `A-Z a-z 0-9 - . _ ~` becomes `%XX` (upper-case hex), so a space is `%20` and a
/// line break `%0A`.
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The GitHub new-issue URL with the template, title and body filled in.
pub fn issue_url(title: &str, body: &str) -> String {
    format!(
        "{ISSUE_BASE}?template={}&title={}&body={}",
        percent_encode(ISSUE_TEMPLATE),
        percent_encode(title),
        percent_encode(body)
    )
}

/// Bytes as lines of 16 space-separated hex pairs, each line prefixed with its offset
/// (`0000: 01 00 00 00 ...`).
pub fn hex_dump(bytes: &[u8]) -> String {
    bytes
        .chunks(16)
        .enumerate()
        .map(|(i, c)| format!("{:04x}: {}\r\n", i * 16, crate::patch::to_hex(c)))
        .collect()
}

/// `report-YYYYMMDD-HHMM.zip` for a Unix time (UTC).
pub fn zip_name(unix_secs: u64) -> String {
    let (y, mo, d, h, mi, _) = logging::civil(unix_secs);
    format!("report-{y:04}{mo:02}{d:02}-{h:02}{mi:02}.zip")
}

/// The default place for the zip: `%USERPROFILE%\Desktop`.
pub fn desktop_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Desktop"))
}

/// The last `n` lines of the newest log in `logs_dir`.
pub fn last_log_lines(logs_dir: &Path, n: usize) -> Vec<String> {
    let Some(newest) = logging::newest_logs(logs_dir, 1).into_iter().next() else {
        return Vec::new();
    };
    let text = std::fs::read_to_string(newest).unwrap_or_default();
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    lines[lines.len().saturating_sub(n)..].to_vec()
}

/// The text files the zip holds: (name in the zip, contents). Built from the install folder in
/// `settings`, the logs in `logs_dir` and `sys`; missing files are noted in `missing.txt`
/// rather than failing the report.
pub fn contents(settings: &Settings, logs_dir: &Path, sys: &SystemInfo, summary_text: &str) -> Vec<(String, Vec<u8>)> {
    let dir = &settings.install_dir;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut missing = Vec::new();
    for log in logging::newest_logs(logs_dir, 2) {
        let name = log.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match std::fs::read(&log) {
            Ok(b) => files.push((format!("logs/{name}"), redact_bytes(&b))),
            Err(_) => missing.push(name),
        }
    }
    for (name, path) in [
        ("launcher.toml", dir.join(crate::settings::FILE_NAME)),
        ("install.log", dir.join("install.log")),
        ("pristine-manifest.sha256", dir.join("pristine").join("manifest.sha256")),
        ("audio-fix.sha256", dir.join("audio-fix.sha256")),
    ] {
        match std::fs::read(&path) {
            Ok(b) => files.push((name.to_string(), redact_bytes(&b))),
            Err(_) => missing.push(name.to_string()),
        }
    }
    let game = dir.join("game");
    let mut hashes = String::new();
    for f in ["CSTORM.exe", "CWARSDLL.DLL", "CYBDATA1.RBX", "CYBDATA2.RBX", "CYBDATA3.RBX", "CYBDATA4.RBX", "WINMX.DLL", "CSFIT.DLL"] {
        match std::fs::read(game.join(f)) {
            Ok(b) => hashes += &format!("{}  game\\{f}  ({} bytes)\r\n", crate::editions::sha256_hex(&b), b.len()),
            Err(_) => hashes += &format!("(missing)  game\\{f}\r\n"),
        }
    }
    // The mod layer, only when the game folder has one: what the loader did.
    if let Some(layer) = mod_layer_files(&game) {
        for (name, path) in layer.texts {
            match std::fs::read(&path) {
                Ok(b) => files.push((name, redact_bytes(&b))),
                Err(_) => missing.push(name),
            }
        }
        for (f, path) in layer.dlls {
            match std::fs::read(&path) {
                Ok(b) => hashes += &format!("{}  game\\{f}  ({} bytes)\r\n", crate::editions::sha256_hex(&b), b.len()),
                Err(_) => hashes += &format!("(missing)  game\\{f}\r\n"),
            }
        }
    }
    files.push(("game-hashes.sha256".into(), hashes.into_bytes()));
    match std::fs::read(game.join("CSTORM.SET")) {
        Ok(b) => files.push(("CSTORM.SET.hex.txt".into(), hex_dump(&b).into_bytes())),
        Err(_) => missing.push("CSTORM.SET".into()),
    }
    files.push(("system.txt".into(), sys.describe().into_bytes()));
    files.push(("summary.txt".into(), summary_text.replace('\n', "\r\n").into_bytes()));
    // The update choice exists only once the player has set it, so its absence
    // is normal and is not listed as missing.
    if let Some(b) = crate::update_check::path().and_then(|p| std::fs::read(p).ok()) {
        files.push(("update.toml".into(), redact_bytes(&b)));
    }
    if !missing.is_empty() {
        files.push(("missing.txt".into(), format!("Not found when the report was made:\r\n{}\r\n", missing.join("\r\n")).into_bytes()));
    }
    files
}

/// The mod layer's files a report carries.
struct ModLayerFiles {
    /// (name in the zip, path): the loader's log, the mods' settings and Revival's record.
    texts: Vec<(String, PathBuf)>,
    /// (name relative to the game folder with `\`, path) for the hash list: the loader, then
    /// each mod DLL in `mods\` (sorted) and each one the record names that is not there.
    dlls: Vec<(String, PathBuf)>,
}

/// The mod layer's files in `game`, or `None` when the folder has no mod layer (neither the
/// loader nor Revival's record), so a report from a build without one carries nothing about it
/// and lists nothing as missing.
fn mod_layer_files(game: &Path) -> Option<ModLayerFiles> {
    use crate::modlayer::{LOADER_DLL, LOG_FILE, MODS_DIR, RECORD_FILE, SETTINGS_FILE};
    let mods = game.join(MODS_DIR);
    let record = mods.join(RECORD_FILE);
    if !game.join(LOADER_DLL).is_file() && !record.is_file() {
        return None;
    }
    let texts = vec![
        (format!("game/{LOG_FILE}"), game.join(LOG_FILE)),
        (format!("game/{SETTINGS_FILE}"), game.join(SETTINGS_FILE)),
        (format!("game/{MODS_DIR}/{RECORD_FILE}"), record.clone()),
    ];
    let mut names: Vec<String> = std::fs::read_dir(&mods)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
                .filter_map(|e| e.file_name().to_str().map(str::to_string))
                .filter(|n| n.to_ascii_lowercase().ends_with(".dll"))
                .collect()
        })
        .unwrap_or_default();
    // A mod the record names but that is not in the folder is listed too, as missing.
    let recorded = std::fs::read_to_string(&record).map(|t| crate::modlayer::record_mods(&t)).unwrap_or_default();
    for m in recorded {
        let n = format!("{m}.dll");
        if !names.iter().any(|x| x.eq_ignore_ascii_case(&n)) {
            names.push(n);
        }
    }
    names.sort();
    let mut dlls = vec![(LOADER_DLL.to_string(), game.join(LOADER_DLL))];
    dlls.extend(names.into_iter().map(|n| (format!("{MODS_DIR}\\{n}"), mods.join(&n))));
    Some(ModLayerFiles { texts, dlls })
}

/// Redact the user name in a text file's bytes (lossy for invalid UTF-8, which these files
/// never are).
fn redact_bytes(b: &[u8]) -> Vec<u8> {
    logging::redact(&String::from_utf8_lossy(b)).into_bytes()
}

/// Build the report: the zip on `out_dir` (normally [`desktop_dir`]) and the summary text.
#[cfg(windows)]
pub fn build(settings: &Settings, logs_dir: &Path, out_dir: &Path) -> Result<ReportPaths> {
    build_with(settings, logs_dir, out_dir, &SystemInfo::collect(), "")
}

/// [`build`] with the system details and the problem given (for a report made right after a
/// failure, where the UI knows what failed).
#[cfg(windows)]
pub fn build_with(settings: &Settings, logs_dir: &Path, out_dir: &Path, sys: &SystemInfo, problem: &str) -> Result<ReportPaths> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let text = summary(settings, sys, problem, &last_log_lines(logs_dir, 15));
    std::fs::create_dir_all(out_dir).map_err(|e| Error::io(format!("creating {}", out_dir.display()), e))?;
    let zip_path = out_dir.join(zip_name(logging::now_secs()));
    let file = std::fs::File::create(&zip_path).map_err(|e| Error::io(format!("writing {}", zip_path.display()), e))?;
    let mut z = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let zerr = |e: zip::result::ZipError| Error::Format(format!("writing the report zip: {e}"));
    for (name, bytes) in contents(settings, logs_dir, sys, &text) {
        z.start_file(name, opts).map_err(zerr)?;
        z.write_all(&bytes).map_err(|e| Error::io(format!("writing {}", zip_path.display()), e))?;
    }
    z.finish().map_err(zerr)?;
    Ok(ReportPaths { zip: zip_path, summary: text })
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
impl SystemInfo {
    /// Read the Windows version from the registry (HKLM\SOFTWARE\Microsoft\Windows
    /// NT\CurrentVersion: CurrentBuild, UBR, DisplayVersion) and the primary display size and
    /// monitor count from GetSystemMetrics.
    pub fn collect() -> SystemInfo {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS, SM_CXSCREEN, SM_CYSCREEN};
        let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let build = reg_string(key, "CurrentBuild").unwrap_or_default();
        let ubr = reg_dword(key, "UBR");
        let build_no: u32 = build.parse().unwrap_or(0);
        // SAFETY: GetSystemMetrics takes an index and returns an integer; no pointers.
        let (cx, cy, mons) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), GetSystemMetrics(SM_CMONITORS)) };
        SystemInfo {
            windows: windows_name(build_no).to_string(),
            display_version: reg_string(key, "DisplayVersion").unwrap_or_default(),
            build: match ubr {
                Some(u) => format!("{build}.{u}"),
                None => build,
            },
            display: (cx, cy),
            monitors: mons,
        }
    }
}

/// A REG_SZ value under HKEY_LOCAL_MACHINE.
#[cfg(windows)]
fn reg_string(key: &str, value: &str) -> Option<String> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::PCWSTR;
    let (k, v) = (wide(key), wide(value));
    let mut buf = vec![0u16; 256];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: k and v are NUL-terminated; buf is writable for len bytes; len gets the count.
    let rc = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len)) };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let s = String::from_utf16_lossy(&buf[..(len as usize / 2).min(buf.len())]);
    Some(s.trim_end_matches('\0').to_string())
}

/// A REG_DWORD value under HKEY_LOCAL_MACHINE.
#[cfg(windows)]
fn reg_dword(key: &str, value: &str) -> Option<u32> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::PCWSTR;
    let (k, v) = (wide(key), wide(value));
    let mut out = 0u32;
    let mut len = 4u32;
    // SAFETY: k and v are NUL-terminated; out is a writable u32 and len says 4 bytes.
    let rc = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_DWORD, None, Some((&mut out as *mut u32).cast()), Some(&mut len)) };
    (rc == ERROR_SUCCESS).then_some(out)
}

/// Open `url` in the default browser (ShellExecuteW "open").
#[cfg(windows)]
pub fn open_in_browser(url: &str) -> Result<()> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};
    if !url.starts_with("https://") {
        return Err(Error::Unsupported("opening anything but an https address".into()));
    }
    let u = wide(url);
    // SAFETY: the verb is a static wide string and u is NUL-terminated, both alive for the call;
    // no parameters or directory; no owner window.
    let h = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(u.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    // ShellExecuteW reports success as a value above 32.
    if h.0 as usize <= 32 {
        return Err(Error::io("opening the browser", std::io::Error::other(format!("ShellExecute returned {}", h.0 as usize))));
    }
    Ok(())
}

/// The browser can be opened only on Windows.
#[cfg(not(windows))]
pub fn open_in_browser(_url: &str) -> Result<()> {
    Err(Error::Unsupported("opening the browser off Windows".into()))
}

/// The zip can be built only on Windows (the `zip` crate is a Windows-only dependency).
#[cfg(not(windows))]
pub fn build(_settings: &Settings, _logs_dir: &Path, _out_dir: &Path) -> Result<ReportPaths> {
    Err(Error::Unsupported("building the report off Windows".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(zip_name(1_794_909_600), "report-20261117-1000.zip");
        assert_eq!(windows_name(26100), "Windows 11");
        assert_eq!(windows_name(19045), "Windows 10");
    }

    #[test]
    fn windows_line_with_and_without_a_release_name() {
        let mut s = SystemInfo {
            windows: "Windows 11".into(),
            display_version: "24H2".into(),
            build: "26100.2314".into(),
            display: (1920, 1080),
            monitors: 1,
        };
        assert!(s.describe().starts_with("Windows: Windows 11 24H2 (build 26100.2314)\r\n"));
        s.display_version.clear();
        assert!(s.describe().starts_with("Windows: Windows 11 (build 26100.2314)\r\n"));
    }

    #[test]
    fn hex_dump_lines() {
        let d = hex_dump(&[0u8; 17]);
        assert!(d.starts_with("0000: 00 00"));
        assert!(d.contains("\r\n0010: 00\r\n"));
    }
}
