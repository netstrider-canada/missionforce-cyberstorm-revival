//! Screen 6, Remove (IDD_REMOVE, design leg 6, D6.5): says what will go, offers to keep the
//! saved games (ticked by default), and on Remove carries out [`crate::remove::plan`] and tells
//! the player what happened. Cancel is the default button, so Enter never removes by accident.

use super::App;
use super::ids::*;
use super::win::{self, Screen};
use crate::created::{self, Created};
use crate::remove::{self, RemovePlan, Where};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::HWND;

struct RemoveScreen {
    text: String,
    has_saves: bool,
    /// Set when the player pressed Remove: whether to keep the saves.
    chosen: Option<bool>,
}

impl Screen for RemoveScreen {
    fn init(&mut self, h: HWND) {
        win::set_text(h, IDC_REMOVE_TEXT, &self.text);
        win::set_check(h, IDC_REMOVE_KEEP, self.has_saves);
        win::visible(h, IDC_REMOVE_KEEP, self.has_saves);
        win::set_default(h, IDC_REMOVE_CANCEL);
        win::focus(h, IDC_REMOVE_CANCEL);
    }

    fn command(&mut self, h: HWND, id: u16, _code: u16) {
        match id {
            IDC_REMOVE_GO => {
                self.chosen = Some(self.has_saves && win::is_checked(h, IDC_REMOVE_KEEP));
                win::end(h, 1);
            }
            IDC_REMOVE_CANCEL | win::ID_CANCEL => win::end(h, 0),
            _ => {}
        }
    }
}

/// Size in megabytes, rounded, as a player reads it.
fn megabytes(bytes: u64) -> String {
    format!("{} MB", (bytes + 512 * 1024) / (1024 * 1024))
}

/// Join items as a sentence does: "a", "a and b", "a, b and c".
fn sentence_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What the dialog says will happen.
fn describe(plan: &RemovePlan, install_dir: Option<&Path>, created: &Created) -> String {
    let mut parts = Vec::new();
    if let Some(d) = install_dir {
        parts.push(format!("the game in {}", d.display()));
    }
    parts.push("the launcher's settings and logs".to_string());
    if plan.update_file {
        parts.push("Sierra's update file".to_string());
    }
    let planned = |p: &str| plan.delete.iter().any(|d| d.to_string_lossy().eq_ignore_ascii_case(p));
    if created.desktop_shortcut.as_deref().is_some_and(planned) {
        parts.push("the desktop shortcut".to_string());
    }
    let reports = created.reports.iter().filter(|r| planned(&r.path)).count();
    if reports > 0 {
        parts.push(format!("{reports} problem report{} on your Desktop", if reports == 1 { "" } else { "s" }));
    }
    let mut t = format!(
        "This uninstalls everything this launcher installed: {} ({} in all). Nothing else on your PC is touched.",
        sentence_list(&parts),
        megabytes(plan.bytes)
    );
    t.push_str(&match plan.saves.len() {
        0 => "\n\nNo saved games were found.".to_string(),
        n => format!("\n\n{n} saved game{} found.", if n == 1 { " was" } else { "s were" }),
    });
    if !plan.kept.is_empty() {
        t.push_str(&format!(
            "\n\n{} file{} the launcher did not make will be left where {}.",
            plan.kept.len(),
            if plan.kept.len() == 1 { "" } else { "s" },
            if plan.kept.len() == 1 { "it is" } else { "they are" }
        ));
    }
    t
}

/// Files grouped by folder, one line each, so a long list does not wrap into a jumble: the
/// folder, then its few file names or how many files.
fn by_folder(files: &[PathBuf]) -> Vec<String> {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for f in files {
        let dir = f.parent().map(|d| d.display().to_string()).unwrap_or_default();
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match groups.iter_mut().find(|(d, _)| *d == dir) {
            Some((_, names)) => names.push(name),
            None => groups.push((dir, vec![name])),
        }
    }
    groups
        .into_iter()
        .map(|(dir, names)| match names.len() {
            1..=3 => format!("{dir}\\ {}", names.join(", ")),
            n => format!("{dir}\\ ({n} files)"),
        })
        .collect()
}

/// What the closing message says.
fn summary(out: &remove::RemoveOutcome, plan: &RemovePlan, exe: Option<PathBuf>) -> String {
    let mut t = String::from("Uninstalled.");
    if !out.moved.is_empty() {
        let dir = out.moved[0].1.parent().map(|p| p.display().to_string()).unwrap_or_default();
        t.push_str(&if out.moved.len() == 1 { format!("\n\nYour saved game is in {dir}.") } else { format!("\n\nYour {} saved games are in {dir}.", out.moved.len()) });
    }
    let list = |items: Vec<String>| items.iter().take(8).map(|s| format!("\n  {s}")).collect::<String>() + if items.len() > 8 { "\n  ..." } else { "" };
    if !plan.kept.is_empty() {
        t.push_str(if plan.kept.len() == 1 { "\n\nKept, because the launcher did not make it:" } else { "\n\nKept, because the launcher did not make them:" });
        t.push_str(&list(by_folder(&plan.kept)));
    }
    if !plan.kept_outside.is_empty() {
        t.push_str(if plan.kept_outside.len() == 1 { "\n\nKept, because it changed since the launcher made it:" } else { "\n\nKept, because they changed since the launcher made them:" });
        t.push_str(&list(plan.kept_outside.iter().map(|(p, _)| p.display().to_string()).collect()));
    }
    if !out.failed.is_empty() {
        t.push_str("\n\nCould not be removed (close any program using them and run Uninstall again):");
        t.push_str(&list(out.failed.iter().map(|(p, why)| format!("{} ({why})", p.display())).collect()));
    }
    match exe {
        Some(e) => t.push_str(&format!(
            "\n\nThe launcher itself is the file you ran, {}. Delete it whenever you like.",
            e.display()
        )),
        None => t.push_str("\n\nThe launcher itself is the file you ran. Delete it whenever you like."),
    }
    t
}

/// Show Remove. Returns true when the removal ran (Revival should then quit without writing
/// anything more), false when the player cancelled or Remove refused.
pub fn show(app: &App) -> bool {
    let Some(record) = created::record_path() else {
        win::error_box(None, "Revival cannot find its own folder (LOCALAPPDATA is not set), so nothing was removed.");
        return false;
    };
    let data_dir = record.parent().map(Path::to_path_buf).unwrap_or_default();
    let created = match Created::load(&record) {
        Ok(c) => c,
        Err(e) => {
            win::error_box(None, &format!("Revival's list of what it made could not be read, so nothing was removed.\n\n{e}"));
            return false;
        }
    };
    // An install folder the player has already deleted by hand leaves only Revival's own files.
    let install_dir = app.install_dir.as_deref().filter(|d| d.exists());
    let protected = super::protected_folders();
    let w = Where { install_dir, data_dir: &data_dir, protected: &protected };
    let plan = match remove::plan(&w, &created) {
        Ok(p) => p,
        Err(e) => {
            app.error("ui/remove", &format!("refused: {e}"));
            win::error_box(None, &format!("{e}"));
            return false;
        }
    };
    // Copies of Revival's own program an update left beside it (design leg 12): its by name, so
    // Uninstall takes them with everything else. Revival's running file itself is never touched.
    let mut plan = plan;
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        for name in crate::update_check::EXE_LEFTOVERS {
            let p = dir.join(name);
            if let Ok(m) = std::fs::metadata(&p) {
                plan.bytes += m.len();
                plan.delete.push(p);
            }
        }
    }
    let screen = RemoveScreen { text: describe(&plan, install_dir, &created), has_saves: !plan.saves.is_empty(), chosen: None };
    let (_, screen) = win::show(IDD_REMOVE, screen);
    let Some(keep) = screen.chosen else { return false };
    let saves_to = if keep {
        match super::documents_dir() {
            Ok(d) => Some(d.join(remove::SAVES_FOLDER)),
            Err(e) => {
                win::error_box(None, &format!("Your saved games could not be kept ({e}), so nothing was removed."));
                return false;
            }
        }
    } else {
        None
    };
    let out = remove::execute(&plan, saves_to.as_deref());
    win::info_box(None, &summary(&out, &plan, std::env::current_exe().ok()));
    true
}
