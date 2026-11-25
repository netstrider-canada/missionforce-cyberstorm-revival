//! The step-by-step Install screen's decisions and words that need no window (design leg 8), kept
//! here so the host `cargo test` checks them: which pages a source visits, the update question's
//! default, the progress line, the Done page's note, and path shortening for the radio rows.
//! The screen itself is `ui::install_screen` (Windows only).

/// What each install step does, as the Installing page says it (leg 8, 5.4; wording approved
/// 2026-11-19), in the order of `install::STEP_NAMES` (which stays as the log and the report name
/// the steps). Step 2's words depend on the source: see [`doing`].
pub const STEP_DOING: [&str; 12] = [
    "Find the game files",
    "Copy your CD game files to your destination",
    "Get Sierra 1.1 update",
    "Check which version this is",
    "Make the game folder",
    "Fix saving and loading",
    "Fix the sound",
    "Fix the game program",
    "Set up the music",
    "Write the game settings",
    "Copy the help files",
    "Record the install",
];

/// Where the game is read from, for the words of step 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// A CD in a drive.
    Cd,
    /// A folder copy of the CD.
    CdCopy,
    /// The game as GOG installed it.
    Gog,
}

/// The Installing page's words for `step` (1..=12) when reading from `from`; empty past the table.
pub fn doing(step: u8, from: From) -> &'static str {
    match (step, from) {
        (2, From::Gog) => "Copy your GOG game files to your destination",
        (2, From::CdCopy) => "Copy your game files to your destination",
        (n, _) => STEP_DOING.get(usize::from(n.max(1)) - 1).copied().unwrap_or(""),
    }
}

/// The Installing page's status: `Step 7: Fix the sound`, then the detail on its own line when
/// there is one. The step keeps its number when an earlier one was skipped.
pub fn status_line(doing: &str, step: u8, detail: &str) -> String {
    let mut s = format!("Step {step}: {doing}");
    if !detail.is_empty() {
        s.push('\n');
        s.push_str(detail);
    }
    s
}

/// A size in the units Windows Explorer shows (1 MB = 1024 x 1024 bytes): whole MB below 1 GB,
/// then GB with one decimal below 10 GB and whole GB above.
pub fn size_words(bytes: u64) -> String {
    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * MB;
    if bytes < GB {
        format!("{} MB", bytes.div_ceil(MB))
    } else if bytes < 10 * GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else {
        format!("{} GB", bytes / GB)
    }
}

/// The folder page's space line (wording approved 2026-11-19), and whether the drive has room.
/// The need is rounded up to the next 10 MB, as it is an estimate.
pub fn space_line(need: u64, free: u64) -> (String, bool) {
    const TEN_MB: u64 = 10 * 1024 * 1024;
    let about = size_words(need.div_ceil(TEN_MB) * TEN_MB);
    if free >= need {
        (format!("Needs about {about}. This drive has {} free.", size_words(free)), true)
    } else {
        (format!("Not enough space: CyberStorm needs about {about}, and this drive has {} free.", size_words(free)), false)
    }
}

/// Whether a source of edition `id` gets the "Add Sierra's official 1.1 update?" page: only the
/// English v1.00 the update applies to (`install::UPDATE_FROM`). GOG's copy and a disc already
/// at 1.1 skip it, and the folder page's button then reads Install.
pub fn needs_update_page(id: &str) -> bool {
    id == "1.00a-en"
}

/// The update question's first answer (leg 8, section 8): an existing install's own choice when
/// installing again over it (a repair must not flip it), otherwise `fresh_default` (on, per
/// the 2026-11-19 decision; `install::OFFICIAL_UPDATE_DEFAULT`).
pub fn update_default(existing: Option<bool>, fresh_default: bool) -> bool {
    existing.unwrap_or(fresh_default)
}

/// The Done page's line when Sierra's update could not be added.
pub const DONE_UPDATE_FAILED: &str = "Sierra's update could not be added, so this is the original v1.00 game. Install again to try once more.";
/// The Done page's line when music is on but no CD track could be read.
pub const DONE_NO_MUSIC: &str = "The music could not be read from your CD on this drive, so the game will play without music. \
Installing again from another drive may bring it back.";
/// The Done page's last line, always shown.
pub const DONE_PLAY: &str = "Press Play on the first screen to start the game.";

/// The Done page's note: the update-failed line, the no-music line, then the Play line, each only
/// when it applies but the last.
pub fn done_note(update_failed: bool, no_music: bool) -> String {
    let mut lines = Vec::new();
    if update_failed {
        lines.push(DONE_UPDATE_FAILED);
    }
    if no_music {
        lines.push(DONE_NO_MUSIC);
    }
    lines.push(DONE_PLAY);
    lines.join("\n\n")
}

/// `text` shortened to at most `max` characters by replacing its middle with `...`, keeping the
/// start and the end (a path's drive and last folders say the most). Text that fits is returned
/// as it is.
pub fn shorten_middle(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max || max < 5 {
        return text.to_string();
    }
    let keep = max - 3;
    let head = keep / 2;
    let tail = keep - head;
    let mut s: String = chars[..head].iter().collect();
    s.push_str("...");
    s.extend(&chars[chars.len() - tail..]);
    s
}

/// `text` with every `&` doubled, so a control that reads `&` as a keyboard shortcut marker
/// (a radio button) shows a path holding one as it is.
pub fn literal_amp(text: &str) -> String {
    text.replace('&', "&&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doing_words_follow_the_source() {
        assert_eq!(doing(2, From::Cd), "Copy your CD game files to your destination");
        assert_eq!(doing(2, From::Gog), "Copy your GOG game files to your destination");
        assert_eq!(doing(2, From::CdCopy), "Copy your game files to your destination");
        assert_eq!(doing(3, From::Cd), "Get Sierra 1.1 update");
        assert_eq!(doing(7, From::Gog), "Fix the sound");
        assert_eq!(doing(12, From::Cd), "Record the install");
        assert_eq!(doing(13, From::Cd), "");
        assert_eq!(STEP_DOING.len(), 12);
    }

    #[test]
    fn status_line_names_the_step_then_the_detail() {
        assert_eq!(status_line("Fix the sound", 7, ""), "Step 7: Fix the sound");
        assert_eq!(status_line("Copy your CD game files to your destination", 2, "512 of 900 MB"),
            "Step 2: Copy your CD game files to your destination\n512 of 900 MB");
    }

    #[test]
    fn space_line_reads_like_explorer_and_refuses_a_full_drive() {
        const MB: u64 = 1024 * 1024;
        assert_eq!(size_words(120 * MB), "120 MB");
        assert_eq!(size_words(1536 * MB), "1.5 GB");
        assert_eq!(size_words(389 * 1024 * MB + 7), "389 GB");
        let need = 2 * 290_780_792 + 64 * MB;
        assert_eq!(space_line(need, 389 * 1024 * MB), ("Needs about 620 MB. This drive has 389 GB free.".to_string(), true));
        assert_eq!(
            space_line(need, 120 * MB),
            ("Not enough space: CyberStorm needs about 620 MB, and this drive has 120 MB free.".to_string(), false)
        );
        assert!(space_line(need, need).1, "exactly enough is enough");
        assert!(!space_line(need, need - 1).1);
    }

    #[test]
    fn only_the_original_english_game_gets_the_update_page() {
        assert!(needs_update_page("1.00a-en"));
        assert!(!needs_update_page("1.10a-en"));
        assert!(!needs_update_page("gog-1.1-en"));
        assert!(!needs_update_page(""));
    }

    #[test]
    fn the_update_default_keeps_an_existing_choice() {
        assert!(update_default(None, true), "a fresh install starts with the update on");
        assert!(!update_default(Some(false), true), "a repair keeps No");
        assert!(update_default(Some(true), true), "a repair keeps Yes");
    }

    #[test]
    fn done_note_lines_in_order() {
        assert_eq!(done_note(false, false), DONE_PLAY);
        assert_eq!(done_note(true, false), format!("{DONE_UPDATE_FAILED}\n\n{DONE_PLAY}"));
        assert_eq!(done_note(false, true), format!("{DONE_NO_MUSIC}\n\n{DONE_PLAY}"));
        assert_eq!(done_note(true, true), format!("{DONE_UPDATE_FAILED}\n\n{DONE_NO_MUSIC}\n\n{DONE_PLAY}"));
    }

    #[test]
    fn shorten_middle_keeps_both_ends() {
        assert_eq!(shorten_middle(r"C:\Games\CyberStorm", 56), r"C:\Games\CyberStorm");
        let long = r"C:\GOG Games\Some Very Long Library Folder\Another Level\MissionForce - CyberStorm";
        let s = shorten_middle(long, 40);
        assert_eq!(s.chars().count(), 40);
        assert!(s.starts_with(r"C:\GOG Games") && s.ends_with("CyberStorm") && s.contains("..."), "{s}");
        assert_eq!(shorten_middle("abcdef", 4), "abcdef", "a limit too small to hold the dots leaves the text alone");
    }

    #[test]
    fn ampersands_show_as_themselves() {
        assert_eq!(literal_amp(r"D:\Tom & Jerry\CyberStorm"), r"D:\Tom && Jerry\CyberStorm");
        assert_eq!(literal_amp("plain"), "plain");
    }
}
