//! Remove: take away everything Revival made, and nothing else.
//!
//! [`plan`] only reads. It lists, file by file, what Revival made: the disc copy named in
//! `pristine\manifest.sha256` and Sierra's update layer named in
//! `pristine\update-1.10\manifest.sha256`; the game files that come from the disc or are Revival's own
//! outputs; Revival's files in the install folder; the shortcut, created parent folders and
//! unchanged report zips recorded in `created.toml`; and Revival's settings and logs in
//! `%LOCALAPPDATA%\CyberStormRevival` (with the downloaded update file and the bundled help copy). Saved games are listed apart, so the player can keep them.
//! Every other file is listed as kept. [`execute`] then deletes the plan's files one by one,
//! moves or deletes the saves, and removes each folder Revival made only when it is empty.
//!
//! Safety rules (each one tested): no recursive delete anywhere; the planner refuses an install
//! folder without Revival's disc manifest, or one that is a drive root or one of the protected
//! folders the caller passes (profile, Desktop, Documents, Windows, Program Files); every path
//! in a plan must lie inside the install folder or Revival's data folder, or be exactly a path
//! `created.toml` recorded; a file that cannot be deleted is skipped and reported.

use crate::created::Created;
use crate::editions::sha256_hex;
use crate::error::{Error, Result};
use crate::install::{GAME, MANIFEST, PRISTINE, parse_manifest};
use crate::logging::is_log_name;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Revival's own files in the install folder, besides `pristine\` and `game\`.
pub const INSTALL_FILES: [&str; 3] = ["audio-fix.sha256", "install.log", "launcher.toml"];
/// Revival's own outputs in `game\`, besides the music tracks (and CSFIT.DLL).
pub const GAME_OUTPUTS: [&str; 4] = ["CSTORM.SET", "WINMX.DLL", "WINMX.ini", "CSFIT.DLL"];
/// Revival's offline help in `game\MANUAL\`: the six files install step 11
/// writes, the topic names it read from the game, and the disc's 16-bit viewer it renamed. The
/// help opener stands at the disc viewer's name, so on a disc install that name is a disc file anyway; on GOG, which has no `MANUAL`
/// folder, only this list makes it Revival's. The renamed viewer is deleted with the rest rather
/// than renamed back: Remove takes the disc's whole `MANUAL` folder away, so the end state is the
/// same and the plan stays a list of files to delete.
pub const HELP_OUTPUTS: [&str; 8] = [
    "MANUAL\\METALSTO.chm",
    "MANUAL\\MVIEWER2.EXE",
    "MANUAL\\MVIEWER2.EXE.orig",
    "MANUAL\\RBXIT-HELP-LICENSE.txt",
    "MANUAL\\RBXIT-HELP-README.txt",
    "MANUAL\\WebView2Loader.dll",
    "MANUAL\\WebView2-LICENSE.txt",
    "MANUAL\\help-topics.txt",
];

/// The pages Revival unpacked into `pages_dir` for its manual window,
/// as paths relative to `pages_dir`, lower case, `\\`-joined: every file its
/// [`crate::helpmap::PAGES_MANIFEST`] lists, and the manifest itself. No manifest: none, so a
/// folder Revival did not write keeps everything.
fn page_files(pages_dir: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    let Ok(text) = fs::read_to_string(pages_dir.join(crate::helpmap::PAGES_MANIFEST)) else { return out };
    if let Ok(list) = parse_manifest(&text) {
        out.extend(list.into_iter().map(|(p, _)| p.replace('/', "\\").to_ascii_lowercase()));
        out.insert(crate::helpmap::PAGES_MANIFEST.to_ascii_lowercase());
    }
    out
}
/// Revival's files in its data folder, besides the logs: its records, the music choice
/// and the update choice.
pub const DATA_FILES: [&str; 5] =
    ["install.toml", crate::created::FILE_NAME, crate::music::FILE_NAME, crate::update_check::FILE_NAME, "update.toml.tmp"];
/// Revival's files in its data folder's `downloads\`: Sierra's update and a
/// release's hash list left by an interrupted update of Revival itself.
pub const DOWNLOAD_FILES: [&str; 4] = ["CSTORM11.EXE", "CSTORM11.EXE.part", "SHA256SUMS", "SHA256SUMS.part"];
/// Where kept saves go, inside the player's Documents folder.
pub const SAVES_FOLDER: &str = "CyberStorm saved games";

/// What [`plan`] needs to know about this PC.
pub struct Where<'a> {
    /// The install folder from `install.toml` (holds `pristine\` and `game\`); `None` when
    /// there is no install and only things outside one (a report zip, the logs) remain.
    pub install_dir: Option<&'a Path>,
    /// `%LOCALAPPDATA%\CyberStormRevival`.
    pub data_dir: &'a Path,
    /// Folders that must never be the install folder or hold a recorded folder to remove:
    /// the user profile, Desktop, Documents, Windows, Program Files and the like.
    pub protected: &'a [PathBuf],
}

/// The list of what Remove would do. Nothing has been touched when you hold one.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RemovePlan {
    /// Files Revival made, to delete.
    pub delete: Vec<PathBuf>,
    /// The player's saved games (`*.cbs`, and `*.cbm` not from the disc) in `game\`.
    pub saves: Vec<PathBuf>,
    /// Files found in Revival's folders that Revival did not make; left where they are.
    pub kept: Vec<PathBuf>,
    /// Recorded outside files left alone, with the reason (a report zip changed since).
    pub kept_outside: Vec<(PathBuf, String)>,
    /// Folders Revival made, deepest first; each is removed only if empty.
    pub dirs: Vec<PathBuf>,
    /// Total size of `delete`, in bytes.
    pub bytes: u64,
    /// The install was made from a GOG copy (its launcher.toml says so), for the dialog's words.
    pub from_gog: bool,
    /// Sierra's downloaded update file is among the files to delete.
    pub update_file: bool,
}

/// What [`execute`] did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RemoveOutcome {
    /// How many files were deleted.
    pub deleted: usize,
    /// Saves moved: (from, to).
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// Files that could not be deleted or moved, with the reason.
    pub failed: Vec<(PathBuf, String)>,
    /// Folders left because something is still in them.
    pub dirs_left: Vec<PathBuf>,
}

/// Lower-case, `\`-joined form of a path for comparisons (Windows paths compare without case).
fn key(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase()
}

/// True when `p` is `base` or inside it.
fn inside(p: &Path, base: &Path) -> bool {
    let (p, b) = (key(p), key(base));
    p == b || p.starts_with(&format!("{b}\\"))
}

/// True for a drive root (`C:\`, `C:`) or a filesystem root.
fn is_root(p: &Path) -> bool {
    let k = key(p);
    k.is_empty() || (k.len() == 2 && k.ends_with(':')) || p.parent().is_none()
}

/// Every file under `dir`, recursively, as full paths; a missing folder gives none.
fn files_under(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(Error::io(format!("listing {}", dir.display()), e)),
    };
    for entry in rd {
        let entry = entry.map_err(|e| Error::io(format!("listing {}", dir.display()), e))?;
        let path = entry.path();
        let ft = entry.file_type().map_err(|e| Error::io(format!("reading {}", path.display()), e))?;
        if ft.is_dir() {
            out.extend(files_under(&path)?);
        } else {
            out.push(path);
        }
    }
    Ok(out)
}

/// Every folder under `dir` (not `dir` itself), deepest first.
fn dirs_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                out.extend(dirs_under(&e.path()));
                out.push(e.path());
            }
        }
    }
    out
}

/// `path` relative to `base`, `\`-joined, or `None` if it is not inside it.
fn rel(path: &Path, base: &Path) -> Option<String> {
    path.strip_prefix(base).ok().map(crate::install::rel_string)
}

/// True for `Music\TrackNN.ogg` (any case).
fn is_music_track(rel: &str) -> bool {
    let r = rel.to_ascii_lowercase();
    let Some(name) = r.strip_prefix("music\\") else { return false };
    name.len() == 11 && name.starts_with("track") && name.ends_with(".ogg") && name[5..7].bytes().all(|b| b.is_ascii_digit())
}

/// The install folder's part of the plan: the disc copy, the game folder and Revival's files
/// at its top, each file sorted into delete, saves or kept; then its folders, deepest first.
fn plan_install(dest: &Path, protected: &[PathBuf], p: &mut RemovePlan) -> Result<()> {
    if is_root(dest) || protected.iter().any(|pr| key(pr) == key(dest)) {
        return Err(Error::Refused(format!("Revival will not remove {}: it is not a folder Revival made.", dest.display())));
    }
    let pristine = dest.join(PRISTINE);
    let manifest_path = pristine.join(MANIFEST);
    let text = fs::read_to_string(&manifest_path).map_err(|e| {
        Error::io(format!("{} has no list of Revival's files ({}), so nothing was removed", dest.display(), manifest_path.display()), e)
    })?;
    let disc: Vec<String> = parse_manifest(&text)?.into_iter().map(|(p, _)| p).collect();
    let mut disc_lower: HashSet<String> = disc.iter().map(|p| p.to_ascii_lowercase()).collect();
    // The game folder is built from pristine\CSTORM\, so its disc files drop that prefix.
    let mut game_from_disc: HashSet<String> =
        disc_lower.iter().filter_map(|p| p.strip_prefix("cstorm\\").map(str::to_string)).collect();
    // Sierra's update layer, when there is one: its files are Revival's, in pristine\ and in
    // game\ alike. A layer folder without its list is refused like a disc copy without one.
    let layer = pristine.join(crate::update::LAYER);
    if layer.exists() {
        let lm = layer.join(MANIFEST);
        let text = fs::read_to_string(&lm).map_err(|e| {
            Error::io(format!("{} has no list of Revival's files ({}), so nothing was removed", dest.display(), lm.display()), e)
        })?;
        let prefix = format!("{}\\", crate::update::LAYER).to_ascii_lowercase();
        disc_lower.insert(format!("{prefix}{}", MANIFEST.to_ascii_lowercase()));
        for (f, _) in parse_manifest(&text)? {
            let f = f.to_ascii_lowercase();
            disc_lower.insert(format!("{prefix}{f}"));
            game_from_disc.insert(f);
        }
    }
    // A layer half-written by an install that stopped (it is renamed into place last): only
    // files the update makes are Revival's.
    let part_prefix = format!("{}.part\\", crate::update::LAYER).to_ascii_lowercase();
    p.from_gog = fs::read_to_string(dest.join("launcher.toml"))
        .ok()
        .and_then(|t| crate::settings::Settings::from_toml(&t).ok())
        .is_some_and(|s| s.edition.starts_with("gog-"));

    // 1. The disc copy: exactly the manifest's files, plus the manifest.
    for f in files_under(&pristine)? {
        match rel(&f, &pristine) {
            Some(r) if disc_lower.contains(&r.to_ascii_lowercase()) || r.eq_ignore_ascii_case(MANIFEST) => p.delete.push(f),
            Some(r) if r.to_ascii_lowercase().strip_prefix(&part_prefix).is_some_and(|x| crate::update::output(x).is_some()) => {
                p.delete.push(f)
            }
            _ => p.kept.push(f),
        }
    }
    // 2 and 3. The game folder: disc files and Revival's outputs go; saves are set apart.
    let game = dest.join(GAME);
    let manual_pages = crate::install::find_ci(&game, "MANUAL").map(|m| m.join(crate::helpmap::PAGES_DIR)).unwrap_or_default();
    let pages = page_files(&manual_pages);
    // The mod layer's files: the loader, its log and settings, Revival's record,
    // and the mods that record names. Anything else in game\mods\ is the player's and is kept.
    let mod_record = fs::read_to_string(game.join(crate::modlayer::MODS_DIR).join(crate::modlayer::RECORD_FILE)).ok();
    let mod_layer = crate::modlayer::game_outputs(mod_record.as_deref());
    for f in files_under(&game)? {
        let r = rel(&f, &game).unwrap_or_default();
        let lower = r.to_ascii_lowercase();
        let revival_page = rel(&f, &manual_pages).is_some_and(|pr| pages.contains(&pr.to_ascii_lowercase()));
        let top_level = !r.contains('\\');
        // The game writes CSTORM.SET into its current folder, which its save dialog can move
        // (to QSTART\, for one), so that file is the game's wherever it is.
        let game_settings = lower == "cstorm.set" || lower.ends_with("\\cstorm.set");
        if game_from_disc.contains(&lower)
            || is_music_track(&r)
            || game_settings
            || (top_level && GAME_OUTPUTS.iter().any(|o| o.eq_ignore_ascii_case(&r)))
            || HELP_OUTPUTS.iter().any(|o| o.eq_ignore_ascii_case(&r))
            || mod_layer.iter().any(|o| o.eq_ignore_ascii_case(&r))
            || revival_page
        {
            p.delete.push(f);
        } else if lower.ends_with(".cbs") || lower.ends_with(".cbm") {
            // A saved game anywhere in game\ (the game's save dialog remembers the last folder
            // used, so a save can land in QSTART\): the disc's own were matched above.
            p.saves.push(f);
        } else {
            p.kept.push(f);
        }
    }
    // 4. Revival's own files at the top of the install folder; anything else there is kept.
    if let Ok(rd) = fs::read_dir(dest) {
        for e in rd.flatten() {
            let path = e.path();
            if e.file_type().map(|t| t.is_dir()).unwrap_or(true) {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                if name != PRISTINE && name != GAME {
                    p.kept.extend(files_under(&path)?);
                }
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if INSTALL_FILES.iter().any(|f| f.eq_ignore_ascii_case(&name)) {
                p.delete.push(path);
            } else {
                p.kept.push(path);
            }
        }
    }
    p.dirs.extend(dirs_under(&game));
    p.dirs.push(game);
    p.dirs.extend(dirs_under(&pristine));
    p.dirs.push(pristine);
    p.dirs.push(dest.to_path_buf());
    Ok(())
}

/// List what Remove would do, touching nothing. Refuses (deleting nothing) an install folder
/// that is a root or protected, or that lacks `pristine\manifest.sha256`.
pub fn plan(w: &Where, created: &Created) -> Result<RemovePlan> {
    let mut p = RemovePlan::default();
    if let Some(dest) = w.install_dir {
        plan_install(dest, w.protected, &mut p)?;
    }
    // 5. Outside the install folder: only what created.toml recorded, and only if unchanged.
    let mut outside_ok: Vec<PathBuf> = Vec::new();
    if let Some(s) = &created.desktop_shortcut {
        let s = PathBuf::from(s);
        if s.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) && s.is_file() {
            outside_ok.push(s.clone());
            p.delete.push(s);
        }
    }
    for r in &created.reports {
        let path = PathBuf::from(&r.path);
        let Ok(bytes) = fs::read(&path) else { continue };
        if sha256_hex(&bytes).eq_ignore_ascii_case(&r.sha256) {
            outside_ok.push(path.clone());
            p.delete.push(path);
        } else {
            p.kept_outside.push((path, "changed since Revival wrote it".into()));
        }
    }
    // Revival's data folder: its records, the music choice and its logs, by name.
    if let Ok(rd) = fs::read_dir(w.data_dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if DATA_FILES.iter().any(|f| f.eq_ignore_ascii_case(&name)) {
                p.delete.push(e.path());
            }
        }
    }
    let downloads = w.data_dir.join(crate::fetch::DOWNLOADS);
    if let Ok(rd) = fs::read_dir(&downloads) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if DOWNLOAD_FILES.iter().any(|f| f.eq_ignore_ascii_case(&name)) {
                p.update_file |= name.eq_ignore_ascii_case(DOWNLOAD_FILES[0]);
                p.delete.push(e.path());
            }
        }
    }
    // The bundled manual copy the Game manual button made before any install:
    // its files by name and the pages its manifest lists.
    let manual = w.data_dir.join(crate::helpmap::BUNDLED_DIR);
    if let Ok(rd) = fs::read_dir(&manual) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if crate::helpmap::BUNDLED_FILES.iter().any(|f| f.eq_ignore_ascii_case(&name)) {
                p.delete.push(e.path());
            }
        }
    }
    let bundled_pages = manual.join(crate::helpmap::PAGES_DIR);
    let listed = page_files(&bundled_pages);
    for f in files_under(&bundled_pages)? {
        if rel(&f, &bundled_pages).is_some_and(|r| listed.contains(&r.to_ascii_lowercase())) {
            p.delete.push(f);
        }
    }
    // WebView2's user data folder for the manual window: all of it is the
    // browser engine's, made for Revival alone.
    let webview = w.data_dir.join(crate::helpmap::WEBVIEW_DATA_DIR);
    p.delete.extend(files_under(&webview)?);
    let logs = w.data_dir.join("logs");
    if let Ok(rd) = fs::read_dir(&logs) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if is_log_name(&name) || name.eq_ignore_ascii_case(crate::helpmap::WINDOW_LOG) {
                p.delete.push(e.path());
            }
        }
    }
    // 6. Folders, deepest first, each removed only when empty (the install folder's are in already).
    p.dirs.push(logs);
    p.dirs.push(downloads);
    p.dirs.extend(dirs_under(&bundled_pages));
    p.dirs.push(bundled_pages);
    p.dirs.push(manual);
    p.dirs.extend(dirs_under(&webview));
    p.dirs.push(webview);
    p.dirs.push(w.data_dir.to_path_buf());
    for d in created.created_dirs.iter().rev() {
        let d = PathBuf::from(d);
        // A recorded folder that is a root, protected, or holds a protected folder is never touched.
        if is_root(&d) || w.protected.iter().any(|pr| inside(pr, &d)) {
            continue;
        }
        if !p.dirs.iter().any(|x| key(x) == key(&d)) {
            p.dirs.push(d);
        }
    }
    // The fence: every file must be inside the install or data folder, or a recorded outside path.
    let fenced = |f: &PathBuf| w.install_dir.is_some_and(|d| inside(f, d)) || inside(f, w.data_dir) || outside_ok.iter().any(|o| key(o) == key(f));
    if let Some(bad) = p.delete.iter().chain(p.saves.iter()).find(|f| !fenced(f)) {
        return Err(Error::Verify(format!("Remove planned a file outside Revival's folders ({}); nothing was removed", bad.display())));
    }
    p.bytes = p.delete.iter().filter_map(|f| fs::metadata(f).ok()).map(|m| m.len()).sum();
    Ok(p)
}

/// A free name for `name` in `dir`: the name itself, else `stem (2).ext`, `stem (3).ext`, ...
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.to_string(), String::new()),
    };
    (2..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).expect("an unbounded range always finds a free name")
}

/// Carry out `plan`. With `saves_to` set, each save is moved there (created if needed) under a
/// free name, never overwriting; with `None`, saves are deleted. Files are removed one at a time;
/// folders only when empty. Failures are collected, not fatal.
pub fn execute(plan: &RemovePlan, saves_to: Option<&Path>) -> RemoveOutcome {
    let mut out = RemoveOutcome::default();
    match saves_to {
        Some(dir) if !plan.saves.is_empty() => {
            if let Err(e) = fs::create_dir_all(dir) {
                for s in &plan.saves {
                    out.failed.push((s.clone(), format!("could not create {}: {e}", dir.display())));
                }
            } else {
                for s in &plan.saves {
                    let name = s.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let to = free_name(dir, &name);
                    // A rename fails across drives; copy and then delete in that case.
                    let moved = fs::rename(s, &to).or_else(|_| fs::copy(s, &to).and_then(|_| fs::remove_file(s)));
                    match moved {
                        Ok(()) => out.moved.push((s.clone(), to)),
                        Err(e) => out.failed.push((s.clone(), e.to_string())),
                    }
                }
            }
        }
        Some(_) => {}
        None => {
            for s in &plan.saves {
                match fs::remove_file(s) {
                    Ok(()) => out.deleted += 1,
                    Err(e) => out.failed.push((s.clone(), e.to_string())),
                }
            }
        }
    }
    for f in &plan.delete {
        match fs::remove_file(f) {
            Ok(()) => out.deleted += 1,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => out.failed.push((f.clone(), e.to_string())),
        }
    }
    for d in &plan.dirs {
        // remove_dir only removes an empty folder; a folder that is gone already is fine.
        match fs::remove_dir(d) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => out.dirs_left.push(d.clone()),
        }
    }
    out
}
