//! Checks over the dialog templates in `resources/dialogs.rc` that a person would otherwise only
//! find by pressing keys: no two controls in one dialog share a keyboard shortcut (`&S`). A
//! shared one makes Alt+letter press whichever comes first; in Settings, Alt+S meant for
//! "Picture scale" pressed Save (found 2026-11-18).

use std::collections::BTreeMap;

/// Every quoted string on a template line, in order.
fn quoted(line: &str) -> Vec<&str> {
    line.split('"').skip(1).step_by(2).collect()
}

/// For each dialog, shortcut letter (lower case) -> the control texts that use it.
fn shortcuts(rc: &str) -> BTreeMap<String, BTreeMap<char, Vec<String>>> {
    let mut out: BTreeMap<String, BTreeMap<char, Vec<String>>> = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in rc.lines() {
        if let Some(name) = line.split_whitespace().next().filter(|w| w.starts_with("IDD_")) {
            if line.contains("DIALOGEX") {
                current = Some(name.to_string());
                continue;
            }
        }
        let Some(dlg) = &current else { continue };
        // CAPTION lines are window titles, which carry no shortcut.
        if line.trim_start().starts_with("CAPTION") {
            continue;
        }
        for text in quoted(line) {
            let mut chars = text.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '&' {
                    match chars.next() {
                        Some('&') | None => {}
                        Some(k) => out.entry(dlg.clone()).or_default().entry(k.to_ascii_lowercase()).or_default().push(text.to_string()),
                    }
                }
            }
        }
    }
    out
}

#[test]
fn no_dialog_has_two_controls_on_one_shortcut() {
    let rc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/dialogs.rc")).unwrap();
    let all = shortcuts(&rc);
    // Count the templates themselves: a dialog with no Alt letter (Credits) has no entry above.
    let dialogs = rc.lines().filter(|l| l.split_whitespace().nth(1) == Some("DIALOGEX")).count();
    assert!(dialogs >= 7, "expected the seven dialogs, found {dialogs}");
    let clashes: Vec<String> = all
        .iter()
        .flat_map(|(dlg, keys)| keys.iter().filter(|(_, t)| t.len() > 1).map(move |(k, t)| format!("{dlg}: &{k} on {t:?}")))
        .collect();
    assert!(clashes.is_empty(), "shared shortcuts: {clashes:#?}");
}

#[test]
fn the_check_sees_a_clash() {
    let rc = "IDD_X DIALOGEX 0, 0, 10, 10\nBEGIN\n LTEXT \"Picture &scale:\", -1\n PUSHBUTTON \"&Save\", 1\nEND\n";
    let all = shortcuts(rc);
    assert_eq!(all["IDD_X"][&'s'].len(), 2);
}

/// Lines of text a fixed `LTEXT` of `chars` characters needs in a box `w` dialog units wide.
/// A dialog unit is a quarter of the font's average character width, so a line holds about
/// `w / 4` average characters. Measured on the lane (2026-11-20): Welcome's 56-character Play
/// note fills about nine tenths of its 232-unit box (58 characters by this rule), so the rule
/// keeps the slack that wrapping at word ends needs without flagging texts that fit.
fn lines_needed(chars: usize, w: u32) -> u32 {
    let per_line = (w / 4).max(1) as usize;
    chars.div_ceil(per_line) as u32
}

/// Fixed texts the rule above calls two lines but that were measured on one line, with the box
/// width (dialog units) they were measured in. Settings' "On:" line (design leg 19, Settings
/// layout, 2026-12-03): 70 characters in a 268-unit box, 1.04 times the rule's 67, yet it ends
/// 58 px short of its box at 100 %, 80 px at 125 % and 124 px at 150 % (lane screenshots). A
/// narrower box than measured is checked by the rule again.
const MEASURED_ONE_LINE: &[(&str, u32)] = &[("On: smoothing filter applied, less jagged, but some sharp details lost", 268)];

/// Every fixed `LTEXT "..." , id, x, y, w, h` in the templates whose text needs more lines than
/// its box is high (a line is 8 dialog units): (text, lines needed, lines that fit). Shared
/// `#define`d coordinates (`CREDITS_Y`) do not matter here: only width and height are read.
fn overflowing(rc: &str) -> Vec<(String, u32, u32)> {
    let mut out = Vec::new();
    for line in rc.lines() {
        let t = line.trim_start();
        if !t.starts_with("LTEXT") {
            continue;
        }
        let Some(text) = quoted(t).into_iter().next().filter(|s| !s.is_empty()) else { continue };
        let rest = t.rsplit('"').next().unwrap_or("");
        let nums: Vec<u32> = rest.split(',').filter_map(|f| f.trim().split_whitespace().next()?.parse().ok()).collect();
        // ", id, x, y, w, h[, style]": the last four numbers before any style are x, y, w, h.
        if nums.len() < 4 {
            continue;
        }
        let (w, h) = (nums[nums.len() - 2], nums[nums.len() - 1]);
        let (need, fit) = (lines_needed(text.chars().count(), w), (h + 1) / 8);
        let measured = MEASURED_ONE_LINE.iter().any(|&(m, mw)| m == text && w >= mw);
        if need > fit.max(1) && !measured {
            out.push((text.to_string(), need, fit));
        }
    }
    out
}

#[test]
fn every_fixed_text_fits_its_box() {
    let rc = include_str!("../resources/dialogs.rc");
    let over = overflowing(rc);
    assert!(over.is_empty(), "texts longer than their boxes (would be clipped): {over:#?}");
}

#[test]
fn the_fit_check_sees_a_clipped_text() {
    // The Game manual note as first built (2026-11-20): three lines in a two-line box.
    let rc = "    LTEXT           \"Open the game's manual (the Herc Commander's Guide) in your browser; the game's own Help button no longer works on Windows 10 and 11.\", -1, 98, 174, 232, 18\n";
    assert_eq!(overflowing(rc).len(), 1);
    let ok = "    LTEXT           \"Read the game's manual (the Herc Commander's Guide) in your browser.\", -1, 98, 174, 232, 18\n";
    assert!(overflowing(ok).is_empty());
    // A measured one-line text is let through only at the width it was measured in.
    let on = "    LTEXT           \"On: smoothing filter applied, less jagged, but some sharp details lost\", -1, 22, 83, 268, 8\n";
    assert!(overflowing(on).is_empty());
    assert_eq!(overflowing(&on.replace("268, 8", "250, 8")).len(), 1, "a narrower box is checked again");
}

/// The tallest the Settings dialog may be, in dialog units: its leg 19 height, so the window can
/// never grow. On real Windows 11 (2026-12-04, the Windows lane) 312 units is 614 px outer at
/// 100 % (585 px inside, 1.875 px a unit), which fits a 768 px screen at 100 % and a 1080 px
/// screen at every scale; at 125 % it comes to about 800 px (worked out, not measured), taller
/// than a 768 px screen. The owner accepted that limit for this release (the public README says
/// so); a row added later must make room elsewhere, or this fails before the window gets taller.
const SETTINGS_MAX_HEIGHT: u32 = 312;

/// The height of dialog `dlg` in dialog units, from its `DIALOGEX x, y, w, h` line.
fn dialog_height(rc: &str, dlg: &str) -> Option<u32> {
    let line = rc.lines().find(|l| l.starts_with(&format!("{dlg} DIALOGEX")))?;
    line.rsplit(',').next()?.trim().parse().ok()
}

#[test]
fn the_settings_window_does_not_grow() {
    let h = dialog_height(include_str!("../resources/dialogs.rc"), "IDD_SETTINGS").expect("IDD_SETTINGS height");
    assert!(h <= SETTINGS_MAX_HEIGHT, "Settings is {h} units tall; over {SETTINGS_MAX_HEIGHT} the window is taller than leg 19 left it");
}

#[test]
fn the_height_check_reads_the_dialog_line() {
    let old = "IDD_SETTINGS DIALOGEX 0, 0, 300, 375\nBEGIN\nEND\n";
    assert_eq!(dialog_height(old, "IDD_SETTINGS"), Some(375));
    assert!(dialog_height(old, "IDD_SETTINGS").unwrap() > SETTINGS_MAX_HEIGHT, "the 375-unit window of W2b must fail");
    let one_more = "IDD_SETTINGS DIALOGEX 0, 0, 300, 313\nBEGIN\nEND\n";
    assert!(dialog_height(one_more, "IDD_SETTINGS").unwrap() > SETTINGS_MAX_HEIGHT, "one unit taller must fail");
}

/// On Welcome, each button's note must start at the button's top edge, the same y as the button
/// (the maintainer, 2026-11-21: top aligned; a note 3 units lower, level with the label, looked worse).
/// Returns (button line, note's y, the y it should have) for each row that is off.
fn welcome_misaligned(rc: &str) -> Vec<(String, String, String)> {
    let block: Vec<&str> = rc
        .lines()
        .skip_while(|l| !l.starts_with("IDD_WELCOME"))
        .take_while(|l| l.trim() != "END")
        .collect();
    // The y of a control line: the field right after its x (10 for a button, 98 for a note);
    // a style after the size, such as WS_DISABLED, does not move it.
    let y = |l: &str| -> String {
        let f: Vec<&str> = l.rsplit('"').next().unwrap_or("").split(',').map(str::trim).collect();
        let x = f.iter().position(|v| *v == "10" || *v == "98").expect("no x position");
        f[x + 1].to_string()
    };
    let mut out = Vec::new();
    for (i, l) in block.iter().enumerate() {
        let t = l.trim_start();
        let is_row_button = (t.starts_with("PUSHBUTTON") || t.starts_with("DEFPUSHBUTTON")) && l.contains(", 10,");
        if !is_row_button {
            continue;
        }
        // The note is the next LTEXT or link control at x 98 (an #ifdef line may sit between).
        let Some(note) = block[i + 1..].iter().find(|n| n.contains(", 98,")) else { continue };
        let (b, n) = (y(l), y(note));
        if n != b {
            out.push((t.split_whitespace().take(2).collect::<Vec<_>>().join(" "), n, b));
        }
    }
    out
}

#[test]
fn every_welcome_note_is_top_aligned_with_its_button() {
    let off = welcome_misaligned(include_str!("../resources/dialogs.rc"));
    assert!(off.is_empty(), "notes not top aligned with their button: {off:#?}");
}

#[test]
fn the_alignment_check_sees_a_note_below_the_button_top() {
    let rc = "IDD_WELCOME DIALOGEX 0, 0, 340, 100\nBEGIN\n    PUSHBUTTON      \"&Install...\", IDC_WELCOME_INSTALL, 10, 58, 80, 16\n    LTEXT           \"Install it.\", -1, 98, 61, 232, 34\n    PUSHBUTTON      \"&Quit\", IDC_WELCOME_QUIT, 10, QUIT_Y, 80, 16\n    LTEXT           \"Close it.\", -1, 98, QUIT_Y, 232, 9\nEND\n";
    let off = welcome_misaligned(rc);
    assert_eq!(off.len(), 1, "{off:?}");
    assert_eq!((off[0].1.as_str(), off[0].2.as_str()), ("61", "58"));
}

/// The two Cybrid choices on Settings, as the maintainer wrote them (2026-12-03; design leg 19,
/// "The two Revival choices"): each tick line followed by its explanation line.
const CYBRID_TEXT: [&str; 4] = [
    "EXPERIMENTAL: Buy and sell &Cybrid Hercs in the Herc Bay",
    "You can buy and sell Cybrid Hercs IF you have destroyed at least one of that kind in the past and your rank allows it.",
    "EXPERIMENTAL: &Let me customize my Cybrids",
    "Off: player Cybrids cannot be refit. On: you can refit any part of your Cybrids that your rank allows, except its battery.",
];

/// The non-blank lines of the fenced `text` block after the heading `heading` in markdown `md`.
fn fenced_after(md: &str, heading: &str) -> Vec<String> {
    md.lines()
        .skip_while(|l| l.trim() != heading)
        .skip_while(|l| l.trim() != "```text")
        .skip(1)
        .take_while(|l| l.trim() != "```")
        .filter(|l| !l.trim().is_empty())
        .map(str::to_string)
        .collect()
}

/// The quoted texts of the controls of dialog `dlg`, in template order.
fn dialog_texts(rc: &str, dlg: &str) -> Vec<String> {
    rc.lines()
        .skip_while(|l| !l.starts_with(&format!("{dlg} DIALOGEX")))
        .take_while(|l| l.trim() != "END")
        .filter(|l| !l.trim_start().starts_with("CAPTION") && !l.trim_start().starts_with("FONT"))
        .filter_map(|l| quoted(l).into_iter().next().map(str::to_string))
        .collect()
}

/// What is wrong with the Cybrid choices in `rc`'s Settings dialog: the four lines of
/// [`CYBRID_TEXT`] must follow each other character for character, and Alt+C and Alt+L must be
/// on the two tick lines and nothing else.
fn cybrid_text_problems(rc: &str) -> Vec<String> {
    let want: Vec<String> = CYBRID_TEXT.iter().map(|s| s.to_string()).collect();
    let mut out = Vec::new();
    let got = dialog_texts(rc, "IDD_SETTINGS");
    match got.iter().position(|t| *t == want[0]) {
        None => out.push(format!("IDD_SETTINGS lacks {:?}", want[0])),
        Some(i) => {
            if got.get(i..i + 4).map(<[String]>::to_vec) != Some(want.clone()) {
                out.push(format!("IDD_SETTINGS has {:?}, expected {:?}", got.get(i..(i + 4).min(got.len())), want));
            }
        }
    }
    let keys = shortcuts(rc);
    for (k, text) in [('c', &want[0]), ('l', &want[2])] {
        if keys.get("IDD_SETTINGS").and_then(|m| m.get(&k)) != Some(&vec![text.clone()]) {
            out.push(format!("Alt+{k} is not only on {text:?}"));
        }
    }
    out
}

#[test]
fn the_cybrid_choices_use_the_maintainers_text() {
    let p = cybrid_text_problems(include_str!("../resources/dialogs.rc"));
    assert!(p.is_empty(), "{p:#?}");
}

#[test]
fn the_cybrid_text_check_sees_a_missing_or_changed_line() {
    let rc = include_str!("../resources/dialogs.rc");
    let missing = rc.replacen(&format!("\"{}\"", CYBRID_TEXT[1]), "\"\"", 1);
    assert_eq!(cybrid_text_problems(&missing).len(), 1, "a missing explanation line");
    let changed = rc.replacen("&Let me customize my Cybrids", "&Let me customise my Cybrids", 1);
    assert!(!cybrid_text_problems(&changed).is_empty(), "one character changed");
    let moved = rc.replacen("&Cybrid Hercs", "Cybrid &Hercs", 1);
    assert!(!cybrid_text_problems(&moved).is_empty(), "the Alt letter moved");
}

/// The text above is the design's, where the design is present (the private working copy; the
/// design is not exported, so the public copy skips this).
#[test]
fn the_cybrid_text_is_the_designs() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/investigation/leg19-design.md");
    let Ok(md) = std::fs::read_to_string(path) else { return };
    assert_eq!(fenced_after(&md, "## The two Revival choices"), CYBRID_TEXT.iter().map(|s| s.to_string()).collect::<Vec<_>>());
}
