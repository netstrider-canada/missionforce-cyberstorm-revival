//! Revival's own updates (design leg 12): the player's choice to check for new versions, the
//! check itself, and replacing the running program with a newer one.
//!
//! - [`Choice`] is `%LOCALAPPDATA%\CyberStormRevival\update.toml`. The check is **off until the
//!   player ticks it** (on Install's last page or in Settings); nothing in this module makes a
//!   connection while it is off.
//! - [`latest_version`] makes one request to the release page's `latest` address and reads the
//!   newest version from the tag GitHub redirects to. The body is never read.
//! - [`fetch_new_exe`] gets the new program into `CyberStormRevival.new.exe` beside the running
//!   one, checked against the `SHA256SUMS` file published with the release; [`swap_files`] puts it
//!   in place and [`restart`] starts it with `--updated-from <old file>`, so the new copy can
//!   delete the old one and rebuild the installed game (the screens do that part).
//!
//! Everything here is plain Rust over the [`Transport`] of `fetch`, so the host tests drive it
//! with a scripted server.

use crate::error::{Error, Result};
use crate::fetch::{self, Failure, Hosts, PartFile, Spec, Transport};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// The choice's file name, in `%LOCALAPPDATA%\CyberStormRevival`. Remove deletes it by name.
pub const FILE_NAME: &str = "update.toml";
/// The repository's path on github.com.
pub const REPO: &str = "/netstrider-canada/missionforce-cyberstorm-revival";
/// The address that redirects to the newest release (design leg 12, fact 1).
pub const LATEST_URL: &str = "https://github.com/netstrider-canada/missionforce-cyberstorm-revival/releases/latest";
/// Revival's file name, as the release ships it.
pub const EXE_NAME: &str = "CyberStormRevival.exe";
/// The downloaded new version, beside the running one, until it is swapped in.
pub const NEW_EXE: &str = "CyberStormRevival.new.exe";
/// The previous version, renamed aside while it still runs, deleted by the new one.
pub const OLD_EXE: &str = "CyberStormRevival.old.exe";
/// Files the update can leave beside Revival's program, which Uninstall takes away.
pub const EXE_LEFTOVERS: [&str; 3] = [NEW_EXE, "CyberStormRevival.new.exe.part", OLD_EXE];
/// The release's list of file fingerprints.
pub const SUMS_NAME: &str = "SHA256SUMS";
/// The largest hash list accepted.
pub const SUMS_CAP: u64 = 64 * 1024;
/// The largest program accepted (today's is about 3 MB).
pub const EXE_CAP: u64 = 64 * 1024 * 1024;
/// How often the check runs at most.
pub const CHECK_EVERY: Duration = Duration::from_secs(24 * 3600);
/// The new copy's first argument after a swap, followed by the old file's path.
pub const UPDATED_FROM: &str = "--updated-from";
/// The lane test's hook (design D14): offer the release in this folder instead of GitHub's.
pub const UPDATE_FROM: &str = "--update-from";
/// The longest a download of the new version may take.
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

/// The player's choice and what the last check found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// The player ticked "Check for new versions of Revival when it starts". Off until they do.
    pub check: bool,
    /// When the last check ran, in seconds since 1970 (UTC); 0 when never.
    pub last_check_unix: u64,
    /// The newest version the last check found (`0.2.0`), or empty.
    pub latest_seen: String,
    /// How the last check ended, in a few words ("newer 0.2.0", "up to date", "no network").
    pub last_result: String,
}

impl Choice {
    /// Parse the file's text; missing keys take their defaults.
    pub fn from_toml(text: &str) -> Result<Choice> {
        toml::from_str(text).map_err(|e| Error::Format(format!("{FILE_NAME}: {e}")))
    }

    /// The file's text, with a first line saying what it is.
    pub fn to_toml(&self) -> String {
        let body = toml::to_string(self).unwrap_or_default();
        format!("# Written by MissionForce: CyberStorm Revival: whether it checks for new versions of itself.\n{body}")
    }

    /// Read the choice from `path`: a missing file is "off"; a file that cannot be read or
    /// parsed is an error.
    pub fn load_at(path: &Path) -> Result<Choice> {
        match std::fs::read_to_string(path) {
            Ok(text) => Choice::from_toml(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Choice::default()),
            Err(e) => Err(Error::io(format!("reading {}", path.display()), e)),
        }
    }

    /// Read the choice from its usual place; anything that goes wrong reads as "off".
    pub fn load() -> Choice {
        path().and_then(|p| Choice::load_at(&p).ok()).unwrap_or_default()
    }

    /// Write the choice to `path` through a `.tmp` file and a rename, making the folder first.
    pub fn save_at(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(format!("creating {}", dir.display()), e))?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, self.to_toml()).map_err(|e| Error::io(format!("writing {}", tmp.display()), e))?;
        std::fs::rename(&tmp, path).map_err(|e| Error::io(format!("replacing {}", path.display()), e))
    }

    /// Write the choice to its usual place.
    pub fn save(&self) -> Result<()> {
        let p = path().ok_or_else(|| Error::Unsupported("LOCALAPPDATA is not set".into()))?;
        self.save_at(&p)
    }

    /// Whether a check is due at `now` (seconds since 1970): only when the player turned it on,
    /// and the last one is a day old, never ran, or lies in the future (the clock was changed).
    pub fn due(&self, now: u64) -> bool {
        self.check
            && (self.last_check_unix == 0
                || now < self.last_check_unix
                || now - self.last_check_unix >= CHECK_EVERY.as_secs())
    }
}

/// `%LOCALAPPDATA%\CyberStormRevival\update.toml`, or `None` when `LOCALAPPDATA` is not set.
pub fn path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("CyberStormRevival").join(FILE_NAME))
}

/// Seconds since 1970, UTC.
pub fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A release version: three whole numbers, compared left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Parse `1.2.3` or `v1.2.3`. Anything else (a fourth part, a suffix like `-rc1`, an empty
    /// part, a leading zero such as `01`) is `None`, so an odd tag is never taken for a release.
    pub fn parse(text: &str) -> Option<Version> {
        let t = text.strip_prefix('v').unwrap_or(text);
        let parts: Vec<&str> = t.split('.').collect();
        if parts.len() != 3 {
            return None;
        }
        let mut n = [0u32; 3];
        for (i, p) in parts.iter().enumerate() {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) || (p.len() > 1 && p.starts_with('0')) {
                return None;
            }
            n[i] = p.parse().ok()?;
        }
        Some(Version(n[0], n[1], n[2]))
    }

    /// The running program's version.
    pub fn current() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo.toml's version is three whole numbers")
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// What the release page's `latest` address said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Latest {
    /// The newest release has this version.
    Release(Version),
    /// The project has no release yet (GitHub shows the empty releases page).
    NoRelease,
    /// Something else came back; the words say what, for the log.
    Unexpected(String),
}

/// Read the answer to [`LATEST_URL`]: a redirect to `.../releases/tag/v<x>.<y>.<z>` on
/// github.com names the newest release; a `200` means there is none; anything else is unexpected.
pub fn read_latest(status: u32, location: Option<&str>) -> Latest {
    if status == 200 {
        return Latest::NoRelease;
    }
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return Latest::Unexpected(format!("GitHub answered with code {status}"));
    }
    let Some(url) = location.and_then(fetch::parse_https) else {
        return Latest::Unexpected("GitHub's answer had no usable address".into());
    };
    if url.host != "github.com" {
        return Latest::Unexpected(format!("GitHub pointed at {}", url.host));
    }
    let prefix = format!("{REPO}/releases/tag/");
    let Some(tag) = url.path.strip_prefix(&prefix) else {
        return Latest::Unexpected(format!("GitHub pointed at {}", url.path));
    };
    match Version::parse(tag) {
        Some(v) if tag.starts_with('v') => Latest::Release(v),
        _ => Latest::Unexpected(format!("the newest release's tag {tag} is not a version number")),
    }
}

/// Ask GitHub for the newest release: one request, no redirect followed, no body read.
pub fn latest_version(transport: &mut dyn Transport) -> std::result::Result<Latest, Failure> {
    let url = fetch::parse_https(LATEST_URL).expect("LATEST_URL is an https address");
    let resp = transport.get(&url)?;
    Ok(read_latest(resp.status(), resp.location().as_deref()))
}

/// The fingerprint `SHA256SUMS` gives for `name`, lower-case hex. Lines are `<hash>  <name>`
/// (one or two spaces; a `*` before the name, as `sha256sum -b` writes, is allowed).
pub fn parse_sums(text: &str, name: &str) -> Option<String> {
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let (Some(hash), Some(file)) = (it.next(), it.next()) else { continue };
        let file = file.strip_prefix('*').unwrap_or(file);
        let file = file.rsplit('/').next().unwrap_or(file);
        if file == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Where the new version comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The GitHub release of this version.
    GitHub(Version),
    /// A folder holding `CyberStormRevival.exe` and `SHA256SUMS` (the lane test's hook, D14).
    Folder(PathBuf),
}

/// The address of a file in the GitHub release of version `v`.
pub fn asset_url(v: Version, name: &str) -> String {
    format!("https://github.com{REPO}/releases/download/v{v}/{name}")
}

/// The version a test folder offers, from its `VERSION` file.
pub fn folder_version(folder: &Path) -> Option<Version> {
    Version::parse(std::fs::read_to_string(folder.join("VERSION")).ok()?.trim())
}

/// Check that `dir` can be written to by making and deleting a small file in it.
pub fn probe_writable(dir: &Path) -> std::result::Result<(), Failure> {
    let probe = dir.join("CyberStormRevival.probe");
    std::fs::write(&probe, b"probe").map_err(|e| Failure::Disk(format!("{}: {e}", dir.display())))?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

/// Get the new version into `exe_dir\CyberStormRevival.new.exe`, checked against the release's
/// `SHA256SUMS`. `transport` is needed for [`Source::GitHub`]; `scratch` holds the hash list
/// while it is read. `progress` gets the program's bytes written so far.
pub fn fetch_new_exe(
    source: &Source,
    transport: Option<&mut dyn Transport>,
    exe_dir: &Path,
    scratch: &Path,
    cancel: Option<&AtomicBool>,
    progress: &mut dyn FnMut(u64),
) -> std::result::Result<PathBuf, Failure> {
    probe_writable(exe_dir)?;
    match source {
        Source::GitHub(v) => {
            let t = transport.ok_or(Failure::Unsupported)?;
            let sums_spec = Spec {
                url: asset_url(*v, SUMS_NAME),
                hosts: Hosts::GitHub,
                file_name: SUMS_NAME.into(),
                size: None,
                sha256: None,
                cap: SUMS_CAP,
            };
            let sums_path = fetch::download_spec(t, &sums_spec, scratch, cancel, &mut |_| {}, DOWNLOAD_TIMEOUT)?;
            let text = std::fs::read_to_string(&sums_path);
            let _ = std::fs::remove_file(&sums_path);
            let text = text.map_err(|e| Failure::Disk(format!("{}: {e}", sums_path.display())))?;
            let hash = parse_sums(&text, EXE_NAME).ok_or(Failure::WrongFile)?;
            let exe_spec = Spec {
                url: asset_url(*v, EXE_NAME),
                hosts: Hosts::GitHub,
                file_name: NEW_EXE.into(),
                size: None,
                sha256: Some(hash),
                cap: EXE_CAP,
            };
            fetch::download_spec(t, &exe_spec, exe_dir, cancel, progress, DOWNLOAD_TIMEOUT)
        }
        Source::Folder(folder) => {
            let read = |name: &str| std::fs::read(folder.join(name)).map_err(|e| Failure::Disk(format!("{}: {e}", folder.join(name).display())));
            let sums = read(SUMS_NAME)?;
            if sums.len() as u64 > SUMS_CAP {
                return Err(Failure::WrongFile);
            }
            let hash = parse_sums(&String::from_utf8_lossy(&sums), EXE_NAME).ok_or(Failure::WrongFile)?;
            let bytes = read(EXE_NAME)?;
            if bytes.is_empty() || bytes.len() as u64 > EXE_CAP {
                return Err(Failure::WrongFile);
            }
            let mut part = PartFile::create_for(exe_dir, NEW_EXE, bytes.len() as u64, Some(&hash))?;
            for c in bytes.chunks(fetch::CHUNK) {
                part.write(c)?;
                progress(part.written());
            }
            part.finish()
        }
    }
}

/// Put the new version in place: the running `exe` is renamed to `old` (Windows allows renaming
/// a running program, not deleting or overwriting it), then `new` takes `exe`'s name. If the
/// second rename fails, the first is undone, so Revival is never left without its program.
pub fn swap_files(exe: &Path, new: &Path, old: &Path) -> std::result::Result<(), Failure> {
    let disk = |p: &Path, e: std::io::Error| Failure::Disk(format!("{}: {e}", p.display()));
    if old.exists() {
        std::fs::remove_file(old).map_err(|e| disk(old, e))?;
    }
    std::fs::rename(exe, old).map_err(|e| disk(exe, e))?;
    if let Err(e) = std::fs::rename(new, exe) {
        let _ = std::fs::rename(old, exe);
        return Err(disk(new, e));
    }
    Ok(())
}

/// Undo [`swap_files`] (when the new version could not be started): the new file goes back to
/// `new` and the old one to `exe`.
pub fn unswap_files(exe: &Path, new: &Path, old: &Path) {
    let _ = std::fs::rename(exe, new);
    let _ = std::fs::rename(old, exe);
    let _ = std::fs::remove_file(new);
}

/// Start the new version at `exe`, telling it which old file to delete.
pub fn restart(exe: &Path, old: &Path) -> std::io::Result<()> {
    std::process::Command::new(exe).arg(UPDATED_FROM).arg(old).spawn().map(|_| ())
}

/// The argument after `flag` in `args`, if the flag is there.
pub fn arg_after(args: &[std::ffi::OsString], flag: &str) -> Option<PathBuf> {
    let i = args.iter().position(|a| a == flag)?;
    args.get(i + 1).map(PathBuf::from)
}

/// Delete the old version, retrying while the process that ran it finishes closing (up to
/// `wait`). True when it is gone.
pub fn delete_old(old: &Path, wait: Duration) -> bool {
    let start = std::time::Instant::now();
    loop {
        match std::fs::remove_file(old) {
            Ok(()) => return true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
            Err(_) if start.elapsed() < wait => std::thread::sleep(Duration::from_millis(250)),
            Err(_) => return false,
        }
    }
}

/// The reason an update failed, in the player's words, for the message box (design leg 12,
/// section 11).
pub fn reason(f: &Failure) -> String {
    match f {
        Failure::NoNetwork => "no internet connection was found".into(),
        Failure::GitHub(why) | Failure::Archive(why) => format!("GitHub did not answer as expected ({why})"),
        Failure::WrongFile | Failure::NotTheFile { .. } => {
            "the downloaded file is not the one the release's hash list describes, so it was not used".into()
        }
        Failure::Disk(what) => format!("Revival's own folder could not be written to ({what})"),
        Failure::Cancelled => "it was cancelled".into(),
        Failure::Unsupported => "updates only work on Windows".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::{Response, Url};
    use std::collections::VecDeque;

    #[test]
    fn versions_parse_strictly_and_compare_left_to_right() {
        assert_eq!(Version::parse("0.1.0"), Some(Version(0, 1, 0)));
        assert_eq!(Version::parse("v12.0.3"), Some(Version(12, 0, 3)));
        for bad in ["v0.1.0-rc1", "1.2", "1.2.3.4", "v01.2.3", "1..3", "", "v", "a.b.c", " 1.2.3"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        assert!(Version(0, 2, 0) > Version(0, 1, 9));
        assert!(Version(1, 0, 0) > Version(0, 99, 99));
        assert!(Version(0, 1, 10) > Version(0, 1, 9));
        assert_eq!(Version::current().to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn the_latest_answer_is_read_only_from_our_own_release_tags() {
        let at = |p: &str| format!("https://github.com{REPO}{p}");
        assert_eq!(read_latest(302, Some(&at("/releases/tag/v0.2.0"))), Latest::Release(Version(0, 2, 0)));
        assert_eq!(read_latest(200, None), Latest::NoRelease);
        for (status, loc) in [
            (302, at("/releases/tag/0.2.0")),        // no v
            (302, at("/releases/tag/v0.2.0-rc1")),   // a pre-release suffix
            (302, at("/releases/tag/v0.2.0/extra")), // more path
            (302, at("/releases")),
            (302, "https://example.com/netstrider-canada/missionforce-cyberstorm-revival/releases/tag/v9.9.9".into()),
            (302, "https://github.com/someone-else/repo/releases/tag/v9.9.9".into()),
            (302, "http://github.com/x".into()),
            (404, String::new()),
        ] {
            assert!(matches!(read_latest(status, Some(&loc)), Latest::Unexpected(_)), "{status} {loc}");
        }
        assert!(matches!(read_latest(302, None), Latest::Unexpected(_)));
        assert!(LATEST_URL.starts_with(crate::credits::PROJECT_URL), "one project address");
    }

    /// A scripted server answering one request each; it counts body reads.
    struct One {
        answers: VecDeque<(u32, Option<String>, Vec<u8>)>,
        asked: Vec<Url>,
        reads: std::rc::Rc<std::cell::Cell<usize>>,
    }
    struct Resp(u32, Option<String>, Vec<u8>, usize, std::rc::Rc<std::cell::Cell<usize>>);
    impl Response for Resp {
        fn status(&self) -> u32 {
            self.0
        }
        fn content_length(&self) -> Option<u64> {
            Some(self.2.len() as u64)
        }
        fn location(&self) -> Option<String> {
            self.1.clone()
        }
        fn read(&mut self, buf: &mut [u8]) -> std::result::Result<usize, Failure> {
            self.4.set(self.4.get() + 1);
            let n = (self.2.len() - self.3).min(buf.len());
            buf[..n].copy_from_slice(&self.2[self.3..self.3 + n]);
            self.3 += n;
            Ok(n)
        }
    }
    impl Transport for One {
        fn get(&mut self, url: &Url) -> std::result::Result<Box<dyn Response + '_>, Failure> {
            self.asked.push(url.clone());
            let (s, l, b) = self.answers.pop_front().ok_or(Failure::NoNetwork)?;
            Ok(Box::new(Resp(s, l, b, 0, self.reads.clone())))
        }
    }
    fn server(answers: Vec<(u32, Option<String>, Vec<u8>)>) -> One {
        One { answers: answers.into(), asked: vec![], reads: Default::default() }
    }

    #[test]
    fn the_check_is_one_request_and_never_reads_a_body() {
        let mut s = server(vec![(302, Some(format!("https://github.com{REPO}/releases/tag/v3.1.4")), b"page".to_vec())]);
        assert_eq!(latest_version(&mut s), Ok(Latest::Release(Version(3, 1, 4))));
        assert_eq!(s.asked.len(), 1);
        assert_eq!(s.asked[0].path, format!("{REPO}/releases/latest"));
        assert_eq!(s.reads.get(), 0);
        let mut none = server(vec![]);
        assert_eq!(latest_version(&mut none), Err(Failure::NoNetwork));
    }

    #[test]
    fn the_check_is_off_until_ticked_and_then_daily() {
        let day = CHECK_EVERY.as_secs();
        let off = Choice::default();
        assert!(!off.check, "off by default");
        assert!(!off.due(10 * day), "never due while off");
        let on = Choice { check: true, ..Choice::default() };
        assert!(on.due(10 * day), "a first check is due at once");
        let recent = Choice { check: true, last_check_unix: 10 * day, ..Choice::default() };
        assert!(!recent.due(10 * day + day - 1));
        assert!(recent.due(10 * day + day));
        assert!(recent.due(5 * day), "a clock set back does not stop the check for ever");
    }

    #[test]
    fn the_choice_round_trips_and_a_missing_file_is_off() {
        let c = Choice { check: true, last_check_unix: 42, latest_seen: "0.2.0".into(), last_result: "newer 0.2.0".into() };
        let text = c.to_toml();
        assert!(text.starts_with("# Written by MissionForce: CyberStorm Revival"));
        assert_eq!(Choice::from_toml(&text).unwrap(), c);
        assert_eq!(Choice::from_toml("").unwrap(), Choice::default());
        let d = std::env::temp_dir().join(format!("cyberstorm-upd-choice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(Choice::load_at(&d.join(FILE_NAME)).unwrap(), Choice::default());
        c.save_at(&d.join(FILE_NAME)).unwrap();
        assert_eq!(Choice::load_at(&d.join(FILE_NAME)).unwrap(), c);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_hash_list_is_read_in_every_sha256sum_form() {
        let h = "AB".repeat(32);
        let low = h.to_ascii_lowercase();
        assert_eq!(parse_sums(&format!("{h}  CyberStormRevival.exe\n"), EXE_NAME), Some(low.clone()));
        assert_eq!(parse_sums(&format!("{h} *CyberStormRevival.exe"), EXE_NAME), Some(low.clone()));
        assert_eq!(parse_sums(&format!("{h} release-staging/CyberStormRevival.exe"), EXE_NAME), Some(low.clone()));
        assert_eq!(parse_sums(&format!("{h}  CyberStormRevival-0.2.0.zip\n"), EXE_NAME), None);
        assert_eq!(parse_sums(&format!("{}  CyberStormRevival.exe", &h[..63]), EXE_NAME), None, "short hash");
        assert_eq!(parse_sums(&format!("{}  CyberStormRevival.exe", "zz".repeat(32)), EXE_NAME), None, "not hex");
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cyberstorm-upd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sums_for(bytes: &[u8]) -> String {
        format!("{}  {EXE_NAME}\n", crate::editions::sha256_hex(bytes))
    }

    #[test]
    fn a_github_update_checks_the_program_against_the_published_list() {
        let exe_dir = tmp("gh-exe");
        let scratch = tmp("gh-scratch");
        let program = b"new revival".to_vec();
        let v = Version(0, 2, 0);
        let mut s = server(vec![
            (302, Some("https://release-assets.githubusercontent.com/sums".into()), vec![]),
            (200, None, sums_for(&program).into_bytes()),
            (302, Some("https://release-assets.githubusercontent.com/exe".into()), vec![]),
            (200, None, program.clone()),
        ]);
        let p = fetch_new_exe(&Source::GitHub(v), Some(&mut s), &exe_dir, &scratch, None, &mut |_| {}).unwrap();
        assert_eq!(p, exe_dir.join(NEW_EXE));
        assert_eq!(std::fs::read(&p).unwrap(), program);
        assert_eq!(s.asked[0].path, format!("{REPO}/releases/download/v0.2.0/SHA256SUMS"));
        assert_eq!(s.asked[2].path, format!("{REPO}/releases/download/v0.2.0/CyberStormRevival.exe"));
        assert!(std::fs::read_dir(&scratch).unwrap().next().is_none(), "the hash list is not kept");

        // Negative control: a list naming another fingerprint leaves no new program behind.
        let exe_dir = tmp("gh-bad");
        let mut s = server(vec![(200, None, sums_for(b"something else").into_bytes()), (200, None, program.clone())]);
        let r = fetch_new_exe(&Source::GitHub(v), Some(&mut s), &exe_dir, &scratch, None, &mut |_| {});
        assert_eq!(r, Err(Failure::WrongFile));
        assert!(std::fs::read_dir(&exe_dir).unwrap().next().is_none());
        // A list without the program's line is refused before the program is asked for.
        let mut s = server(vec![(200, None, b"nothing here\n".to_vec())]);
        assert_eq!(fetch_new_exe(&Source::GitHub(v), Some(&mut s), &exe_dir, &scratch, None, &mut |_| {}), Err(Failure::WrongFile));
        assert_eq!(s.asked.len(), 1);
    }

    #[test]
    fn a_folder_update_goes_through_the_same_checks() {
        let folder = tmp("folder");
        let exe_dir = tmp("folder-exe");
        std::fs::write(folder.join(EXE_NAME), b"revival from a folder").unwrap();
        std::fs::write(folder.join(SUMS_NAME), sums_for(b"revival from a folder")).unwrap();
        std::fs::write(folder.join("VERSION"), "0.3.1\n").unwrap();
        assert_eq!(folder_version(&folder), Some(Version(0, 3, 1)));
        let p = fetch_new_exe(&Source::Folder(folder.clone()), None, &exe_dir, &exe_dir, None, &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(p).unwrap(), b"revival from a folder");
        std::fs::write(folder.join(SUMS_NAME), sums_for(b"other")).unwrap();
        let exe_dir = tmp("folder-bad");
        assert_eq!(fetch_new_exe(&Source::Folder(folder), None, &exe_dir, &exe_dir, None, &mut |_| {}), Err(Failure::WrongFile));
        assert!(std::fs::read_dir(&exe_dir).unwrap().next().is_none());
    }

    #[test]
    fn the_swap_puts_the_new_program_in_place_or_undoes_itself() {
        let d = tmp("swap");
        let (exe, new, old) = (d.join(EXE_NAME), d.join(NEW_EXE), d.join(OLD_EXE));
        std::fs::write(&exe, b"v1").unwrap();
        std::fs::write(&new, b"v2").unwrap();
        std::fs::write(&old, b"stale").unwrap();
        swap_files(&exe, &new, &old).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"v2");
        assert_eq!(std::fs::read(&old).unwrap(), b"v1");
        assert!(!new.exists());
        assert!(delete_old(&old, Duration::ZERO));
        assert!(!old.exists());

        // Negative control: the new file is missing, so the second rename fails and the program
        // is put back under its own name.
        std::fs::write(&exe, b"v1").unwrap();
        let r = swap_files(&exe, &new, &old);
        assert!(matches!(r, Err(Failure::Disk(_))));
        assert_eq!(std::fs::read(&exe).unwrap(), b"v1");
        assert!(!old.exists());

        // unswap restores the old program after a swap whose restart failed.
        std::fs::write(&new, b"v2").unwrap();
        swap_files(&exe, &new, &old).unwrap();
        unswap_files(&exe, &new, &old);
        assert_eq!(std::fs::read(&exe).unwrap(), b"v1");
        assert!(!new.exists() && !old.exists());
    }

    #[test]
    fn arguments_are_found_after_their_flag() {
        let args: Vec<std::ffi::OsString> = ["Revival.exe", UPDATED_FROM, "C:\\x\\old.exe"].iter().map(Into::into).collect();
        assert_eq!(arg_after(&args, UPDATED_FROM), Some(PathBuf::from("C:\\x\\old.exe")));
        assert_eq!(arg_after(&args, UPDATE_FROM), None);
        assert_eq!(arg_after(&args[..2], UPDATED_FROM), None);
    }

    #[test]
    fn every_reason_is_plain_words() {
        for f in [Failure::NoNetwork, Failure::GitHub("it answered with code 404".into()), Failure::WrongFile, Failure::Disk("C:\\x".into()), Failure::Cancelled, Failure::Unsupported] {
            let r = reason(&f);
            // Each follows "could not be installed automatically: ", so no full stop and no double space.
            assert!(!r.is_empty() && !r.ends_with('.') && !r.contains("  "), "{r}");
        }
    }
}
