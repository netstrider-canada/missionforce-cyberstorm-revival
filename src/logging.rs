//! The launcher's log (design D8): `%LOCALAPPDATA%\CyberStormRevival\logs\launcher-YYYY-MM-DD.log`,
//! one line per event:
//!
//! ```text
//! 2026-11-17T10:00:00Z INFO install/copy copied 412 files
//! ```
//!
//! Rolling: a file that passes 2 MB is renamed to `.1` (replacing an older `.1`) and a fresh one
//! started, and only the newest 10 log files are kept. Every message is cleaned before it is
//! written: the Windows user name becomes `<user>` ([`redact`]) and any absolute path outside
//! the install folder and the log folder becomes `<path outside the install folder>`.
//!
//! Each line opens, appends to and closes the file, so several `Logger`s (the UI and the
//! install worker thread) can write the same day's file safely. Dates and times are UTC.
//!
//! Plain Rust and file I/O only, so it is tested on a Linux host.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Largest a log file may grow before it is rotated to `.1`.
pub const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
/// How many log files are kept (rotated `.1` files included).
pub const KEEP_FILES: usize = 10;
/// Log file name prefix.
pub const PREFIX: &str = "launcher-";
/// What a path outside the install and log folders is replaced with.
pub const OUTSIDE: &str = "<path outside the install folder>";

/// How serious a log line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Detail useful only when diagnosing.
    Debug,
    /// Normal progress.
    Info,
    /// Something unexpected that did not stop the work.
    Warn,
    /// Something that stopped the work.
    Error,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        })
    }
}

/// Writes log lines to the day's file in one folder.
#[derive(Debug, Clone)]
pub struct Logger {
    dir: PathBuf,
    install_dir: Option<PathBuf>,
    user: String,
}

/// The default log folder, `%LOCALAPPDATA%\CyberStormRevival\logs`, or `None` when
/// `LOCALAPPDATA` is not set.
pub fn default_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("CyberStormRevival").join("logs"))
}

impl Logger {
    /// A logger writing into `dir` (created if missing). The user name to redact is read
    /// from `%USERNAME%`.
    pub fn open(dir: &Path) -> Result<Logger> {
        fs::create_dir_all(dir).map_err(|e| Error::io(format!("creating the log folder {}", dir.display()), e))?;
        Ok(Logger { dir: dir.to_path_buf(), install_dir: None, user: std::env::var("USERNAME").unwrap_or_default() })
    }

    /// Allow paths inside `install_dir` to appear in the log unchanged.
    pub fn with_install_dir(mut self, install_dir: &Path) -> Logger {
        self.install_dir = Some(install_dir.to_path_buf());
        self
    }

    /// Use `user` as the name to redact instead of `%USERNAME%` (tests, and a UI that knows
    /// better).
    pub fn with_user(mut self, user: &str) -> Logger {
        self.user = user.to_string();
        self
    }

    /// The folder this logger writes into.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file today's lines go to.
    pub fn current_file(&self) -> PathBuf {
        self.dir.join(file_name_for(now_secs()))
    }

    /// Append one line. `step` names where it happened (`install/copy`, `launch`, `report`).
    /// The message is cleaned (user name, outside paths) and flattened to one line. A failure
    /// to write is returned; callers that cannot do anything about it may ignore it.
    pub fn log(&self, level: Level, step: &str, msg: &str) -> Result<()> {
        let secs = now_secs();
        let clean = self.clean(msg);
        let line = format_line(secs, level, step, &clean);
        let path = self.dir.join(file_name_for(secs));
        if fs::metadata(&path).map(|m| m.len() + line.len() as u64 > MAX_FILE_BYTES).unwrap_or(false) {
            let rotated = PathBuf::from(format!("{}.1", path.display()));
            let _ = fs::remove_file(&rotated);
            fs::rename(&path, &rotated).map_err(|e| Error::io(format!("rotating {}", path.display()), e))?;
        }
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| Error::io(format!("opening {}", path.display()), e))?;
        f.write_all(line.as_bytes()).map_err(|e| Error::io(format!("writing {}", path.display()), e))?;
        drop(f);
        self.prune()
    }

    /// Shorthand for [`Level::Info`].
    pub fn info(&self, step: &str, msg: &str) {
        let _ = self.log(Level::Info, step, msg);
    }

    /// Shorthand for [`Level::Warn`].
    pub fn warn(&self, step: &str, msg: &str) {
        let _ = self.log(Level::Warn, step, msg);
    }

    /// Shorthand for [`Level::Error`].
    pub fn error(&self, step: &str, msg: &str) {
        let _ = self.log(Level::Error, step, msg);
    }

    /// The message as it will be written: user name redacted, outside paths replaced.
    pub fn clean(&self, msg: &str) -> String {
        let mut allowed: Vec<&Path> = vec![&self.dir];
        if let Some(d) = &self.install_dir {
            allowed.push(d);
        }
        redact_with(&scrub_paths(msg, &allowed), &self.user)
    }

    /// Delete all but the newest [`KEEP_FILES`] log files in the folder.
    fn prune(&self) -> Result<()> {
        let mut names = Vec::new();
        let rd = fs::read_dir(&self.dir).map_err(|e| Error::io(format!("listing {}", self.dir.display()), e))?;
        for entry in rd.flatten() {
            if let Some(n) = entry.file_name().to_str() {
                if is_log_name(n) {
                    names.push(n.to_string());
                }
            }
        }
        for n in files_to_delete(names) {
            let _ = fs::remove_file(self.dir.join(n));
        }
        Ok(())
    }
}

/// Whether `name` is one of ours: `launcher-YYYY-MM-DD.log` or its rotated `.log.1`.
pub fn is_log_name(name: &str) -> bool {
    name.starts_with(PREFIX) && (name.ends_with(".log") || name.ends_with(".log.1"))
}

/// Which of `names` (log file names) to delete so that only the newest [`KEEP_FILES`] remain.
/// Newest is by the date in the name; for the same day the live `.log` is newer than `.log.1`.
pub fn files_to_delete(mut names: Vec<String>) -> Vec<String> {
    names.sort_by_key(|n| std::cmp::Reverse((n.trim_end_matches(".1").to_string(), !n.ends_with(".1"))));
    names.into_iter().skip(KEEP_FILES).collect()
}

/// The newest `n` log files in `dir`, newest first (the report bundles two).
pub fn newest_logs(dir: &Path, n: usize) -> Vec<PathBuf> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|rd| rd.flatten().filter_map(|e| e.file_name().to_str().map(str::to_string)).filter(|n| is_log_name(n)).collect())
        .unwrap_or_default();
    names.sort_by_key(|n| std::cmp::Reverse((n.trim_end_matches(".1").to_string(), !n.ends_with(".1"))));
    names.into_iter().take(n).map(|n| dir.join(n)).collect()
}

/// Format one log line, newline included: `<ISO UTC> <LEVEL> <step> <message>`. Line breaks
/// inside the message become ` | ` so every event stays on one line.
pub fn format_line(unix_secs: u64, level: Level, step: &str, msg: &str) -> String {
    let flat = msg.replace("\r\n", " | ").replace(['\n', '\r'], " | ");
    format!("{} {level} {step} {flat}\n", iso_utc(unix_secs))
}

/// The day's log file name, `launcher-YYYY-MM-DD.log` (UTC date).
pub fn file_name_for(unix_secs: u64) -> String {
    let (y, m, d, ..) = civil(unix_secs);
    format!("{PREFIX}{y:04}-{m:02}-{d:02}.log")
}

/// Seconds since 1970-01-01 UTC, now (0 if the clock is before 1970).
pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// `2026-11-17T10:00:00Z` for a Unix time.
pub fn iso_utc(unix_secs: u64) -> String {
    let (y, mo, d, h, mi, s) = civil(unix_secs);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

/// Break a Unix time into UTC (year, month, day, hour, minute, second), using Howard Hinnant's
/// days-to-civil algorithm (proleptic Gregorian calendar).
pub fn civil(unix_secs: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, (rem / 3600) as u32, (rem % 3600 / 60) as u32, (rem % 60) as u32)
}

/// Replace the Windows user name (`%USERNAME%`) with `<user>` wherever it stands as a whole
/// word (case-insensitive), so `C:\Users\Pat\...` becomes `C:\Users\<user>\...`.
pub fn redact(s: &str) -> String {
    redact_with(s, &std::env::var("USERNAME").unwrap_or_default())
}

/// [`redact`] with the user name given. Matches only where the name is not part of a longer
/// word (the characters either side are not letters or digits), so a short name such as
/// `ed` does not mangle `installed`. An empty name changes nothing.
pub fn redact_with(s: &str, user: &str) -> String {
    if user.is_empty() {
        return s.to_string();
    }
    let hay: Vec<char> = s.chars().collect();
    let needle: Vec<char> = user.chars().collect();
    let eq = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < hay.len() {
        let fits = i + needle.len() <= hay.len()
            && hay[i..i + needle.len()].iter().zip(&needle).all(|(&a, &b)| eq(a, b))
            && (i == 0 || !hay[i - 1].is_alphanumeric())
            && hay.get(i + needle.len()).is_none_or(|c| !c.is_alphanumeric());
        if fits {
            out.push_str("<user>");
            i += needle.len();
        } else {
            out.push(hay[i]);
            i += 1;
        }
    }
    out
}

/// Replace every absolute Windows path in `s` (`X:\...` or `\\server\...`, up to the next
/// space, quote or line break) that is not inside one of `allowed` with [`OUTSIDE`].
/// Comparison is case-insensitive and treats `/` as `\`, as Windows does.
pub fn scrub_paths(s: &str, allowed: &[&Path]) -> String {
    let norm = |p: &str| p.replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase();
    let roots: Vec<String> = allowed.iter().map(|p| norm(&p.to_string_lossy())).filter(|r| !r.is_empty()).collect();
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        let drive = i + 2 < chars.len()
            && chars[i].is_ascii_alphabetic()
            && chars[i + 1] == ':'
            && (chars[i + 2] == '\\' || chars[i + 2] == '/')
            && (i == 0 || !chars[i - 1].is_alphanumeric());
        let unc = i + 2 < chars.len() && chars[i] == '\\' && chars[i + 1] == '\\' && chars[i + 2].is_alphanumeric();
        if drive || unc {
            let mut j = i;
            while j < chars.len() && !matches!(chars[j], ' ' | '"' | '\'' | '\n' | '\r' | '\t' | '<' | '>' | '|') {
                j += 1;
            }
            let token: String = chars[i..j].iter().collect();
            let t = norm(&token);
            let inside = roots.iter().any(|r| t == *r || t.starts_with(&format!("{r}\\")));
            out.push_str(if inside { &token } else { OUTSIDE });
            i = j;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_known_dates() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        // Expected values from GNU date: `date -u -d 2026-11-17T10:00:00Z +%s` = 1794909600.
        assert_eq!(iso_utc(1_794_909_600), "2026-11-17T10:00:00Z");
        assert_eq!(file_name_for(1_794_909_600), "launcher-2026-11-17.log");
        assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn prune_keeps_ten_newest() {
        let mut names: Vec<String> = (1..=12).map(|d| format!("launcher-2026-11-{d:02}.log")).collect();
        names.push("launcher-2026-11-12.log.1".into());
        let del = files_to_delete(names);
        assert_eq!(del.len(), 3);
        assert!(del.contains(&"launcher-2026-11-01.log".to_string()));
        assert!(del.contains(&"launcher-2026-11-03.log".to_string()));
        assert!(!del.contains(&"launcher-2026-11-12.log.1".to_string()));
    }
}
