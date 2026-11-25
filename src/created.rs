//! What Revival made outside the game's install folder (design leg 6, D6.2), so Remove can take
//! exactly that away and nothing else: `%LOCALAPPDATA%\CyberStormRevival\created.toml`.
//!
//! It records the desktop shortcut Revival made, the parent folders it created for the install
//! folder (for example `C:\Games` for `C:\Games\CyberStorm`), and every report zip it wrote with
//! its hash, so a zip the player has since changed or replaced is never deleted. A missing file is
//! an empty record; a file that cannot be parsed is an error, never silently treated as empty,
//! because Remove must then refuse to touch anything outside the install folder.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The record's file name, in `%LOCALAPPDATA%\CyberStormRevival`.
pub const FILE_NAME: &str = "created.toml";

/// One report zip Revival wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// Where it was written.
    pub path: String,
    /// Its SHA-256 when written, lower-case hex.
    pub sha256: String,
}

/// Everything Revival made outside the install folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Created {
    /// The desktop shortcut Revival made, if it made one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop_shortcut: Option<String>,
    /// Folders Revival created above the install folder, outermost first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub created_dirs: Vec<String>,
    /// Report zips Revival wrote.
    #[serde(default, rename = "report", skip_serializing_if = "Vec::is_empty")]
    pub reports: Vec<Report>,
}

impl Created {
    /// Parse the record's text.
    pub fn from_toml(text: &str) -> Result<Created> {
        toml::from_str(text).map_err(|e| Error::Format(format!("{FILE_NAME}: {e}")))
    }

    /// The record's text, with a first line saying what the file is.
    pub fn to_toml(&self) -> Result<String> {
        let body = toml::to_string(self).map_err(|e| Error::Format(format!("{FILE_NAME} could not be written: {e}")))?;
        Ok(format!(
            "# Written by MissionForce: CyberStorm Revival: what it made outside the game folder, so Remove can take it away.\n{body}"
        ))
    }

    /// Read the record from `path`; a missing file is an empty record.
    pub fn load(path: &Path) -> Result<Created> {
        match std::fs::read_to_string(path) {
            Ok(text) => Created::from_toml(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Created::default()),
            Err(e) => Err(Error::io(format!("reading {}", path.display()), e)),
        }
    }

    /// Write the record to `path` (through a temporary file), creating its folder if needed.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(format!("creating {}", dir.display()), e))?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, self.to_toml()?).map_err(|e| Error::io(format!("writing {}", tmp.display()), e))?;
        std::fs::rename(&tmp, path).map_err(|e| Error::io(format!("replacing {}", path.display()), e))
    }

    /// Note a report zip and its hash (a second note for the same path replaces the first).
    pub fn add_report(&mut self, path: &Path, sha256: &str) {
        let p = path.to_string_lossy().into_owned();
        self.reports.retain(|r| !r.path.eq_ignore_ascii_case(&p));
        self.reports.push(Report { path: p, sha256: sha256.to_string() });
    }

    /// Note the desktop shortcut Revival made.
    pub fn set_shortcut(&mut self, path: &Path) {
        self.desktop_shortcut = Some(path.to_string_lossy().into_owned());
    }

    /// Note folders Revival created above the install folder, outermost first; ones already
    /// noted are not repeated.
    pub fn add_created_dirs(&mut self, dirs: &[PathBuf]) {
        for d in dirs {
            let s = d.to_string_lossy().into_owned();
            if !self.created_dirs.iter().any(|c| c.eq_ignore_ascii_case(&s)) {
                self.created_dirs.push(s);
            }
        }
    }

    /// True when nothing is recorded.
    pub fn is_empty(&self) -> bool {
        self.desktop_shortcut.is_none() && self.created_dirs.is_empty() && self.reports.is_empty()
    }
}

/// `%LOCALAPPDATA%\CyberStormRevival\created.toml`, when `LOCALAPPDATA` is set.
pub fn record_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("CyberStormRevival").join(FILE_NAME))
}

/// The folders `create_dir_all(dest)` would create: each ancestor of `dest` (and `dest`
/// itself) that does not exist yet, outermost first. Call before creating `dest`.
pub fn missing_ancestors(dest: &Path) -> Vec<PathBuf> {
    let mut missing = Vec::new();
    let mut cur = Some(dest);
    while let Some(p) = cur {
        if p.as_os_str().is_empty() || p.exists() {
            break;
        }
        missing.push(p.to_path_buf());
        cur = p.parent();
    }
    missing.reverse();
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_empty() {
        let mut c = Created::default();
        assert!(c.is_empty());
        assert_eq!(Created::from_toml(&c.to_toml().unwrap()).unwrap(), c);
        c.set_shortcut(Path::new(r"C:\Users\Pat\Desktop\MissionForce CyberStorm Revival.lnk"));
        c.add_created_dirs(&[PathBuf::from(r"C:\Games")]);
        c.add_created_dirs(&[PathBuf::from(r"c:\games")]);
        c.add_report(Path::new(r"C:\Users\Pat\Desktop\report-1.zip"), "aa");
        c.add_report(Path::new(r"C:\Users\Pat\Desktop\report-1.zip"), "bb");
        let text = c.to_toml().unwrap();
        assert!(text.starts_with("# Written by MissionForce: CyberStorm Revival"));
        let back = Created::from_toml(&text).unwrap();
        assert_eq!(back, c);
        assert_eq!(back.created_dirs.len(), 1);
        assert_eq!(back.reports, vec![Report { path: r"C:\Users\Pat\Desktop\report-1.zip".into(), sha256: "bb".into() }]);
    }

    #[test]
    fn corrupt_record_is_an_error_and_missing_is_empty() {
        assert!(Created::from_toml("desktop_shortcut = [").is_err());
        let dir = std::env::temp_dir().join(format!("created-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(FILE_NAME);
        assert_eq!(Created::load(&path).unwrap(), Created::default());
        let mut c = Created::default();
        c.add_report(Path::new("x.zip"), "cc");
        c.save(&path).unwrap();
        assert_eq!(Created::load(&path).unwrap(), c);
        std::fs::write(&path, "report = 3").unwrap();
        assert!(Created::load(&path).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_ancestors_outermost_first() {
        let base = std::env::temp_dir().join(format!("created-anc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let dest = base.join("Games").join("CyberStorm");
        assert_eq!(missing_ancestors(&dest), vec![base.join("Games"), dest.clone()]);
        std::fs::create_dir_all(&dest).unwrap();
        assert!(missing_ancestors(&dest).is_empty());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
