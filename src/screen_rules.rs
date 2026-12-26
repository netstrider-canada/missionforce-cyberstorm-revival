//! The launcher screens' rules that need no window, kept here so the host `cargo test` checks
//! them, as `install_flow` does for the Install screen. The screens themselves (`ui::*`) are
//! Windows only and call these functions; nothing here touches a window, a file or the system.
//!
//! - Welcome's banner: [`crop`], the part of the picture that fits the banner's control.
//! - Shared words: [`clock`] for a running time and [`exit_code_text`] for the game's exit code.
//! - Settings: [`alt_letter`] of a control's text, [`next_page`] for Ctrl+Tab and [`volume`] (the
//!   typed music volume's check).
//! - Play: [`play_log_line`] (the log's line when the game ends) and [`play_stopped_text`] (what
//!   the screen says after an unexpected stop).
//! - Report a problem: [`report_problem`], the "what went wrong" part of the issue title.
//! - Remove: [`megabytes`], [`sentence_list`] and [`by_folder`], the pieces of its messages.

use std::path::PathBuf;

/// The source rectangle (x, y, w, h) of a `sw` x `sh` picture that has the shape of a `dw` x
/// `dh` control: the full height or width, centred, so nothing is squashed. Nonsense sizes (zero
/// or below) give the whole picture rather than dividing by zero.
pub fn crop(sw: i32, sh: i32, dw: i32, dh: i32) -> (i32, i32, i32, i32) {
    if dw <= 0 || dh <= 0 || sw <= 0 || sh <= 0 {
        return (0, 0, sw.max(0), sh.max(0));
    }
    // Compare sw/sh with dw/dh without floating point: sw*dh against dw*sh.
    if i64::from(sw) * i64::from(dh) > i64::from(dw) * i64::from(sh) {
        let w = ((i64::from(sh) * i64::from(dw)) / i64::from(dh)) as i32;
        ((sw - w) / 2, 0, w, sh)
    } else {
        let hh = ((i64::from(sw) * i64::from(dh)) / i64::from(dw)) as i32;
        (0, (sh - hh) / 2, sw, hh)
    }
}

/// `m:ss`, or `h:mm:ss` past an hour.
pub fn clock(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

/// An exit code as the user sees it, with the hex form Windows crash codes are known by.
pub fn exit_code_text(code: i32) -> String {
    if code < 0 || code > 0xFFFF {
        format!("{code} (0x{:08X})", code as u32)
    } else {
        code.to_string()
    }
}

/// The Alt letter (lower case) of a control text, after its single `&` (`&&` is a literal `&`).
pub fn alt_letter(text: &str) -> Option<char> {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => {}
                k => return k.map(|k| k.to_ascii_lowercase()),
            }
        }
    }
    None
}

/// The page Ctrl+Tab (or Ctrl+Shift+Tab, `back`) moves to from page `now` of `count` pages,
/// wrapping round at either end. A count of 0 is taken as 1.
pub fn next_page(now: usize, count: usize, back: bool) -> usize {
    let n = count.max(1);
    if back { (now + n - 1) % n } else { (now + 1) % n }
}

/// The music volume typed in Settings: a whole number from 0 to 100 (spaces around it allowed),
/// or None, for which Settings asks again.
pub fn volume(text: &str) -> Option<u32> {
    text.trim().parse::<u32>().ok().filter(|v| *v <= 100)
}

/// The log's line when the game ended after `seconds` with `exit_code`, with the game window's
/// size when it was measured.
pub fn play_log_line(seconds: u64, exit_code: i32, client_size: Option<(i32, i32)>) -> String {
    let mut line = format!("The game closed after {} with exit code {}.", clock(seconds), exit_code_text(exit_code));
    if let Some((cw, ch)) = client_size {
        line.push_str(&format!(" Game window: {cw} x {ch}."));
    }
    line
}

/// What Play says when the game stopped with a non-zero `exit_code` after `seconds`.
pub fn play_stopped_text(seconds: u64, exit_code: i32) -> String {
    format!(
        "The game stopped unexpectedly after {} (error code {}).\n\nReport a problem collects what is needed to look into it.",
        clock(seconds),
        exit_code_text(exit_code)
    )
}

/// The "what went wrong" part of a problem report's title: "before installing" with nothing
/// installed, the exit code after a non-zero exit, otherwise nothing.
pub fn report_problem(installed: bool, exit: Option<i32>) -> String {
    match (installed, exit) {
        (false, _) => "before installing".to_string(),
        (true, Some(c)) if c != 0 => format!("exit code {}", exit_code_text(c)),
        _ => String::new(),
    }
}

/// Size in megabytes, rounded, as a player reads it.
pub fn megabytes(bytes: u64) -> String {
    format!("{} MB", (bytes + 512 * 1024) / (1024 * 1024))
}

/// Join items as a sentence does: "a", "a and b", "a, b and c".
pub fn sentence_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Files grouped by folder, one line each, so a long list does not wrap into a jumble: the
/// folder, then its few file names or how many files. Folders keep the order they first appear.
pub fn by_folder(files: &[PathBuf]) -> Vec<String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_keeps_the_shape_of_the_control() {
        // A wider picture than the control: full height, centred.
        assert_eq!(crop(1400, 200, 490, 70), (0, 0, 1400, 200));
        assert_eq!(crop(1400, 200, 490, 140), (350, 0, 700, 200));
        // A taller one: full width, centred.
        assert_eq!(crop(1400, 200, 980, 70), (0, 50, 1400, 100));
        // Nonsense sizes do not divide by zero.
        assert_eq!(crop(1400, 200, 0, 70), (0, 0, 1400, 200));
    }

    #[test]
    fn clock_shows_minutes_then_hours() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(65), "1:05");
        assert_eq!(clock(3599), "59:59");
        assert_eq!(clock(3600), "1:00:00");
        assert_eq!(clock(3 * 3600 + 7 * 60 + 9), "3:07:09");
    }

    #[test]
    fn exit_codes_show_crash_codes_in_hex_too() {
        assert_eq!(exit_code_text(0), "0");
        assert_eq!(exit_code_text(3), "3");
        assert_eq!(exit_code_text(0xFFFF), "65535");
        assert_eq!(exit_code_text(0x1_0000), "65536 (0x00010000)");
        // An access violation, as Windows reports it.
        assert_eq!(exit_code_text(-1073741819), "-1073741819 (0xC0000005)");
    }

    #[test]
    fn the_alt_letter_follows_the_single_ampersand() {
        assert_eq!(alt_letter("&Save"), Some('s'));
        assert_eq!(alt_letter("Play &Intro"), Some('i'));
        assert_eq!(alt_letter("Sound && &Music"), Some('m'));
        assert_eq!(alt_letter("Sound && music"), None);
        assert_eq!(alt_letter("No letter"), None);
        assert_eq!(alt_letter("Ends with &"), None);
    }

    #[test]
    fn ctrl_tab_wraps_round_the_pages() {
        assert_eq!(next_page(0, 7, false), 1);
        assert_eq!(next_page(6, 7, false), 0);
        assert_eq!(next_page(0, 7, true), 6);
        assert_eq!(next_page(3, 7, true), 2);
        // A build without the Mods tab has six.
        assert_eq!(next_page(5, 6, false), 0);
        // No tabs counted: stays on the only page rather than dividing by zero.
        assert_eq!(next_page(0, 0, false), 0);
        assert_eq!(next_page(0, 0, true), 0);
    }

    #[test]
    fn the_volume_is_a_whole_number_from_0_to_100() {
        assert_eq!(volume("0"), Some(0));
        assert_eq!(volume(" 75 "), Some(75));
        assert_eq!(volume("100"), Some(100));
        for bad in ["101", "-1", "", "  ", "50%", "7.5", "ten", "99999999999"] {
            assert_eq!(volume(bad), None, "{bad:?} was accepted");
        }
    }

    #[test]
    fn play_says_how_the_game_ended() {
        assert_eq!(play_log_line(65, 0, None), "The game closed after 1:05 with exit code 0.");
        assert_eq!(
            play_log_line(3600, -1073741819, Some((640, 480))),
            "The game closed after 1:00:00 with exit code -1073741819 (0xC0000005). Game window: 640 x 480."
        );
        assert_eq!(
            play_stopped_text(9, 2),
            "The game stopped unexpectedly after 0:09 (error code 2).\n\nReport a problem collects what is needed to look into it."
        );
    }

    #[test]
    fn the_report_title_names_what_went_wrong() {
        assert_eq!(report_problem(false, None), "before installing");
        assert_eq!(report_problem(false, Some(3)), "before installing");
        assert_eq!(report_problem(true, Some(3)), "exit code 3");
        assert_eq!(report_problem(true, Some(-1073741819)), "exit code -1073741819 (0xC0000005)");
        assert_eq!(report_problem(true, Some(0)), "");
        assert_eq!(report_problem(true, None), "");
    }

    #[test]
    fn remove_words_read_as_a_sentence() {
        assert_eq!(megabytes(0), "0 MB");
        assert_eq!(megabytes(512 * 1024 - 1), "0 MB");
        assert_eq!(megabytes(512 * 1024), "1 MB");
        assert_eq!(megabytes(150 * 1024 * 1024), "150 MB");
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(sentence_list(&s(&[])), "");
        assert_eq!(sentence_list(&s(&["a"])), "a");
        assert_eq!(sentence_list(&s(&["a", "b"])), "a and b");
        assert_eq!(sentence_list(&s(&["a", "b", "c"])), "a, b and c");
    }

    #[test]
    fn files_are_listed_by_folder() {
        // Paths are built with the host's own separator, so the test reads the same on any host;
        // the line itself always ends the folder with a backslash, as Windows shows it.
        let a = PathBuf::from("game");
        let b = PathBuf::from("logs");
        let files = vec![a.join("one.txt"), b.join("1.log"), a.join("two.txt"), b.join("2.log"), b.join("3.log"), b.join("4.log")];
        assert_eq!(by_folder(&files), vec!["game\\ one.txt, two.txt".to_string(), "logs\\ (4 files)".to_string()]);
        let three = vec![b.join("1.log"), b.join("2.log"), b.join("3.log")];
        assert_eq!(by_folder(&three), vec!["logs\\ 1.log, 2.log, 3.log".to_string()]);
        assert!(by_folder(&[]).is_empty());
    }
}
