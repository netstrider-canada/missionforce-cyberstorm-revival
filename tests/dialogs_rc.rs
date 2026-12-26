//! Checks over the dialog templates in `resources/dialogs.rc` that a person would otherwise only
//! find by pressing keys: no two controls in one dialog share a keyboard shortcut (`&S`). A
//! shared one makes Alt+letter press whichever comes first; in Settings, Alt+S meant for
//! "Picture scale" pressed Save (found 2026-11-18).

use std::collections::BTreeMap;

/// Every quoted string on a template line, in order.
/// A doubled quote (`""`) inside a string is one quote character, as the resource compiler reads it.
fn quoted(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut inside) = (Vec::new(), String::new(), false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, inside) {
            ('"', true) if chars.peek() == Some(&'"') => {
                chars.next();
                cur.push('"');
            }
            ('"', true) => {
                out.push(std::mem::take(&mut cur));
                inside = false;
            }
            ('"', false) => inside = true,
            (c, true) => cur.push(c),
            _ => {}
        }
    }
    out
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
            let text = text.as_str();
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
    assert!(dialogs >= 7, "expected at least seven dialogs, found {dialogs}");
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
/// `w / 4` average characters. Measured under Wine by tools/review-shots.sh: Welcome's 56-character Play
/// note fills about nine tenths of its 232-unit box (58 characters by this rule), so the rule
/// keeps the slack that wrapping at word ends needs without flagging texts that fit.
fn lines_needed(chars: usize, w: u32) -> u32 {
    let per_line = (w / 4).max(1) as usize;
    chars.div_ceil(per_line) as u32
}

/// Fixed texts the rule above gives more lines than they were measured to take: (text, box width
/// in dialog units it was measured in, lines it took). A narrower box than measured is checked by
/// the rule again. The Manual tab's first note (2026-12-09): 136 characters in a
/// 268-unit box, three lines by the rule, measured on two at 96, 120 and 144 dpi (under Wine by
/// tools/review-shots.sh), with about a fifth of the second line spare at 96 dpi.
const MEASURED: &[(&str, u32, u32)] = &[("The RBXIT manual in a modern window. Opens the help page for the game screen you currently have open. Works offline. Windows 10 and 11.", 268, 2)];

/// Every fixed `LTEXT "..." , id, x, y, w, h` in the templates whose text needs more lines than
/// its box is high (a line is 8 dialog units): (text, lines needed, lines that fit). Shared
/// `#define`d coordinates (`CREDITS_Y`) do not matter here: only width and height are read.
fn overflowing(rc: &str) -> Vec<(String, u32, u32)> {
    overflowing_with(rc, MEASURED)
}

/// [`overflowing`] with `measured` as the list of measured texts (text, width, lines).
fn overflowing_with(rc: &str, measured: &[(&str, u32, u32)]) -> Vec<(String, u32, u32)> {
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
        let rule = lines_needed(text.chars().count(), w);
        // A measured text needs the lines it was measured to take, at that width or wider.
        let need = measured.iter().find(|&&(m, mw, _)| m == text && w >= mw).map_or(rule, |&(_, _, l)| l.min(rule));
        let fit = (h + 1) / 8;
        if need > fit.max(1) {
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
    // A measured one-line text is let through only at the width it was measured in (the
    // smooth filter line, measured on one line at 268 units).
    let text = "On: smoothing filter applied, less jagged, but some sharp details lost";
    let on = format!("    LTEXT           \"{text}\", -1, 22, 83, 268, 8\n");
    assert_eq!(overflowing(&on).len(), 1, "two lines by the rule");
    assert!(overflowing_with(&on, &[(text, 268, 1)]).is_empty());
    assert_eq!(overflowing_with(&on.replace("268, 8", "250, 8"), &[(text, 268, 1)]).len(), 1, "a narrower box is checked again");
    // A text measured on two lines fits a two-line box, but not a one-line box.
    let two = format!("    LTEXT           \"{text}\", -1, 22, 83, 268, 16\n");
    assert!(overflowing_with(&two, &[(text, 268, 2)]).is_empty());
    assert_eq!(overflowing_with(&on, &[(text, 268, 2)]).len(), 1, "two measured lines do not fit one");
}

/// The tallest the Settings dialog may be, in dialog units: Save and Cancel must
/// be on screen on a 1366 x 768 screen at 125 %. One unit is about 2.34 px there (1.875 px
/// measured on real Windows 11 at 100 %, 2026-12-04, times 1.25; worked out, not measured), so
/// 260 units is about 610 px inside, and a 768 px screen less its taskbar and the title bar
/// leaves about 670 px. A row added later goes on a page with room, or this fails before the
/// window gets taller. (The cap was once 312, which came to about 800 px at 125 %.)
const SETTINGS_MAX_HEIGHT: u32 = 260;

/// The height of dialog `dlg` in dialog units, from its `DIALOGEX x, y, w, h` line.
fn dialog_height(rc: &str, dlg: &str) -> Option<u32> {
    let line = rc.lines().find(|l| l.starts_with(&format!("{dlg} DIALOGEX")))?;
    line.rsplit(',').next()?.trim().parse().ok()
}

#[test]
fn the_settings_window_does_not_grow() {
    let h = dialog_height(include_str!("../resources/dialogs.rc"), "IDD_SETTINGS").expect("IDD_SETTINGS height");
    assert!(h <= SETTINGS_MAX_HEIGHT, "Settings is {h} units tall; over {SETTINGS_MAX_HEIGHT} the window is taller than a 1366 x 768 screen at 125 % allows");
}

#[test]
fn the_height_check_reads_the_dialog_line() {
    let old = "IDD_SETTINGS DIALOGEX 0, 0, 300, 375\nBEGIN\nEND\n";
    assert_eq!(dialog_height(old, "IDD_SETTINGS"), Some(375));
    assert!(dialog_height(old, "IDD_SETTINGS").unwrap() > SETTINGS_MAX_HEIGHT, "the old 375-unit Settings window must fail");
    let one_more = "IDD_SETTINGS DIALOGEX 0, 0, 300, 261\nBEGIN\nEND\n";
    assert!(dialog_height(one_more, "IDD_SETTINGS").unwrap() > SETTINGS_MAX_HEIGHT, "one unit taller must fail");
}

/// On Welcome, each button's note must start at the button's top edge, the same y as the button
/// (top aligned: a note 3 units lower, level with the label, looked worse).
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

/// The Cybrids page of Settings:
/// the top line, then each tick line followed by its explanation line (the first box's with its
/// NOTE on old saves).
const CYBRID_TEXT: [&str; 6] = [
    "These OPTIONAL settings allow you to reverse-engineer defeated Cybrids and deploy them as part of your fleet.",
    "&Enable buying and selling of Cybrids",
    "ON: You can buy and sell Cybrid Hercs IF you have destroyed at least one of that kind in the past AND your rank allows it. OFF: No player-Cybrids.",
    "NOTE: Only Cybrids destroyed with Revival 0.3.0 or later count, as any save game before at least 0.3.0 did NOT count types of kills.",
    "Enable &Cybrid customization",
    "ON: You can refit any part of your Cybrids with equipment your rank allows EXCEPT its battery. OFF: Player-Cybrids cannot be refit.",
];

/// The Alt letters of the two Cybrid boxes and the index of their line in [`CYBRID_TEXT`].
const CYBRID_KEYS: [(char, usize); 2] = [('e', 1), ('c', 4)];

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
        .filter_map(|l| quoted(l).into_iter().next())
        .collect()
}

/// What is wrong with the Cybrids page in `rc`'s Settings dialog: the lines of [`CYBRID_TEXT`]
/// must follow each other character for character, and each box's Alt letter
/// ([`CYBRID_KEYS`]) must be on that box and nothing else.
fn cybrid_text_problems(rc: &str) -> Vec<String> {
    let want: Vec<String> = CYBRID_TEXT.iter().map(|s| s.to_string()).collect();
    let n = want.len();
    let mut out = Vec::new();
    let got = dialog_texts(rc, "IDD_SETTINGS");
    match got.iter().position(|t| *t == want[0]) {
        None => out.push(format!("IDD_SETTINGS lacks {:?}", want[0])),
        Some(i) => {
            if got.get(i..i + n).map(<[String]>::to_vec) != Some(want.clone()) {
                out.push(format!("IDD_SETTINGS has {:?}, expected {:?}", got.get(i..(i + n).min(got.len())), want));
            }
        }
    }
    let keys = shortcuts(rc);
    for (k, line) in CYBRID_KEYS {
        let text = &want[line];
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
    let missing = rc.replacen(&format!("\"{}\"", CYBRID_TEXT[2]), "\"\"", 1);
    assert_eq!(cybrid_text_problems(&missing).len(), 1, "a missing explanation line");
    let changed = rc.replacen("Enable &Cybrid customization", "Enable &Cybrid customisation", 1);
    assert!(!cybrid_text_problems(&changed).is_empty(), "one character changed");
    let moved = rc.replacen("&Enable buying", "Enable &buying", 1);
    assert!(!cybrid_text_problems(&moved).is_empty(), "the Alt letter moved");
}

/// A settings note the maintainer keeps on his side (not in this repo), read from the file named by
/// `REVIVAL_SETTINGS_DESIGN`. Without it this is `None`, and the checks that use it return at once and check nothing.
fn settings_design() -> Option<String> {
    std::fs::read_to_string(std::env::var_os("REVIVAL_SETTINGS_DESIGN")?).ok()
}

/// The text above matches the maintainer's settings note, when `REVIVAL_SETTINGS_DESIGN` names it; otherwise this checks nothing.
#[test]
fn the_cybrid_text_is_the_designs() {
    let Some(md) = settings_design() else { return };
    assert_eq!(fenced_after(&md, "### The Cybrids page"), CYBRID_TEXT.iter().map(|s| s.to_string()).collect::<Vec<_>>());
}

/// A control line of a dialog template: its id name and its x, y, width and height in dialog
/// units.
#[derive(Debug, Clone, PartialEq)]
struct Ctl {
    id: String,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// The controls with a named id in dialog `dlg`, in template order. Drops the quoted texts
/// (caption, class), then reads the id and the first four numbers after it as x, y, w, h (a
/// `CONTROL` line's style between them is skipped, as it is not a number).
fn controls(rc: &str, dlg: &str) -> Vec<Ctl> {
    let mut out = Vec::new();
    for line in rc.lines().skip_while(|l| !l.starts_with(&format!("{dlg} DIALOGEX"))).take_while(|l| l.trim() != "END") {
        let t = line.trim_start();
        if t.starts_with("/*") || !t.contains("IDC_") {
            continue;
        }
        // Drop the quoted texts (caption, class), then the keyword: what is left is the fields.
        let code: String = t.split('"').step_by(2).collect::<Vec<_>>().join(" ");
        let rest = code.split_once(char::is_whitespace).map_or("", |(_, r)| r);
        let fields: Vec<&str> = rest.split(',').map(str::trim).filter(|f| !f.is_empty()).collect();
        let Some(i) = fields.iter().position(|f| f.starts_with("IDC_")) else { continue };
        let nums: Vec<u32> = fields[i + 1..].iter().filter_map(|f| f.parse().ok()).take(4).collect();
        if nums.len() == 4 {
            out.push(Ctl { id: fields[i].to_string(), x: nums[0], y: nums[1], w: nums[2], h: nums[3] });
        }
    }
    out
}

/// The pages of Settings as `settings_screen.rs` lists them in `PAGES`: each page's tab text
/// and its control ids, read as text (the screen is Windows-only code).
fn pages(src: &str) -> Vec<(String, Vec<String>)> {
    let block = src.split_once("const PAGES").map_or("", |(_, r)| r);
    let block = block.split_once("];").map_or("", |(b, _)| b);
    block
        .lines()
        .filter(|l| l.trim_start().starts_with("(\""))
        .map(|l| {
            let name = quoted(l).into_iter().next().unwrap_or_default();
            let ids = l.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|t| t.starts_with("IDC_")).map(str::to_string).collect();
            (name, ids)
        })
        .collect()
}

/// The controls of Settings that sit outside the pages: the tab control, the
/// status line and the three buttons.
const SHARED: [&str; 5] = ["IDC_SET_TABS", "IDC_SET_STATUS", "IDC_SET_RECOMMENDED", "IDC_SET_SAVE", "IDC_SET_CANCEL"];

/// Controls of one page that share a place because only one of them is ever shown (the mod
/// layer design: the Mods pane, or the line and button for a settings.toml with a mistake in it;
/// settings_screen.rs `show_page` shows one or the other).
const ALTERNATES: [(&str, &str); 2] = [("IDC_SET_MODS_PANE", "IDC_SET_MODS_BROKEN"), ("IDC_SET_MODS_PANE", "IDC_SET_MODS_DEFAULTS")];

/// The tab's page area: the tab control less its tab row (16 units, room for one row of Segoe UI
/// 9 tabs) and a 4-unit margin inside its other edges, as (left, top, right, bottom).
fn page_area(tab: &Ctl) -> (u32, u32, u32, u32) {
    (tab.x + 4, tab.y + 16, tab.x + tab.w - 4, tab.y + tab.h - 4)
}

/// What is wrong with the tabbed Settings layout in template `rc` and page table `src`: a
/// control on no page or on two, a page id the template lacks, a page control outside the page
/// area, two controls of one page overlapping, or a shared control not below the tab control.
fn settings_layout_problems(rc: &str, src: &str) -> Vec<String> {
    let ctls = controls(rc, "IDD_SETTINGS");
    let pages = pages(src);
    let mut out = Vec::new();
    if pages.len() != 7 {
        out.push(format!("expected seven pages, found {:?}", pages.iter().map(|p| &p.0).collect::<Vec<_>>()));
    }
    let Some(tab) = ctls.iter().find(|c| c.id == "IDC_SET_TABS") else {
        return vec!["IDD_SETTINGS has no IDC_SET_TABS".into()];
    };
    for c in &ctls {
        let on: Vec<&str> = pages.iter().filter(|(_, ids)| ids.contains(&c.id)).map(|(n, _)| n.as_str()).collect();
        let shared = SHARED.contains(&c.id.as_str());
        if shared != on.is_empty() || on.len() > 1 {
            out.push(format!("{} is on pages {on:?}{}", c.id, if shared { " but is shared" } else { "" }));
        }
        if shared && c.id != "IDC_SET_TABS" && c.y < tab.y + tab.h {
            out.push(format!("{} (y {}) is not below the tab control (bottom {})", c.id, c.y, tab.y + tab.h));
        }
    }
    let (l, t, r, b) = page_area(tab);
    for (name, ids) in &pages {
        let on: Vec<&Ctl> = ids.iter().filter_map(|id| ctls.iter().find(|c| &c.id == id).or_else(|| {
            out.push(format!("{name}: {id} is not in IDD_SETTINGS"));
            None
        })).collect();
        for c in &on {
            // A drop-down list's height is its open list's; its closed box is about 12 units.
            let h = if c.id == "IDC_SET_MUSIC" { 12 } else { c.h };
            if c.x < l || c.y < t || c.x + c.w > r || c.y + h > b {
                out.push(format!("{name}: {} ({}, {}, {}, {h}) is outside the page area ({l}, {t}) to ({r}, {b})", c.id, c.x, c.y, c.w));
            }
        }
        for (i, a) in on.iter().enumerate() {
            for c in &on[i + 1..] {
                let (ah, ch) = (if a.id == "IDC_SET_MUSIC" { 12 } else { a.h }, if c.id == "IDC_SET_MUSIC" { 12 } else { c.h });
                let alternates = ALTERNATES.iter().any(|(x, y)| (a.id == *x && c.id == *y) || (a.id == *y && c.id == *x));
                if !alternates && a.x < c.x + c.w && c.x < a.x + a.w && a.y < c.y + ch && c.y < a.y + ah {
                    out.push(format!("{name}: {} and {} overlap", a.id, c.id));
                }
            }
        }
    }
    out
}

const SETTINGS_SCREEN: &str = include_str!("../src/ui/settings_screen.rs");

#[test]
fn every_settings_control_is_on_one_page_inside_the_tabs() {
    let p = settings_layout_problems(include_str!("../resources/dialogs.rc"), SETTINGS_SCREEN);
    assert!(p.is_empty(), "{p:#?}");
}

#[test]
fn the_layout_check_sees_a_misplaced_control() {
    let rc = include_str!("../resources/dialogs.rc");
    assert_eq!(pages(SETTINGS_SCREEN).len(), 7, "PAGES read as text");
    assert!(controls(rc, "IDD_SETTINGS").iter().any(|c| c.id == "IDC_SET_MUSIC" && c.x == 46), "a COMBOBOX line is read");
    // A control on no page.
    let orphan = SETTINGS_SCREEN.replacen("IDC_SET_HINT_NOTE]", "]", 1);
    assert!(settings_layout_problems(rc, &orphan).iter().any(|p| p.contains("IDC_SET_HINT_NOTE")), "a control on no page");
    // A control on two pages.
    let twice = SETTINGS_SCREEN.replacen("&[IDC_SET_UPDATES,", "&[IDC_SET_SMOOTH, IDC_SET_UPDATES,", 1);
    assert!(settings_layout_problems(rc, &twice).iter().any(|p| p.contains("IDC_SET_SMOOTH is on pages")), "a control on two pages");
    // Two controls of one page overlapping.
    let overlap = rc.replacen("IDC_SET_HINT_NOTE, 22, 145", "IDC_SET_HINT_NOTE, 22, 139", 1);
    assert!(settings_layout_problems(&overlap, SETTINGS_SCREEN).iter().any(|p| p.contains("overlap")), "an overlap");
    // A control past the page area's bottom.
    let low = rc.replacen("IDC_SET_HINT_NOTE, 22, 145", "IDC_SET_HINT_NOTE, 22, 180", 1);
    assert!(settings_layout_problems(&low, SETTINGS_SCREEN).iter().any(|p| p.contains("outside the page area")), "below the page area");
    // Two Mods controls that are not alternates overlapping (the intro moved onto the groups).
    let mods = rc.replacen("IDC_SET_MODS_INTRO, 10, 24", "IDC_SET_MODS_INTRO, 10, 40", 1);
    assert!(settings_layout_problems(&mods, SETTINGS_SCREEN).iter().any(|p| p.contains("IDC_SET_MODS_INTRO and IDC_SET_MODS_GROUPS overlap")), "an overlap on Mods");
    // The broken-file button moved onto the groups.
    let btn = rc.replacen("IDC_SET_MODS_DEFAULTS, 96, 64", "IDC_SET_MODS_DEFAULTS, 60, 64", 1);
    assert!(settings_layout_problems(&btn, SETTINGS_SCREEN).iter().any(|p| p.contains("overlap")), "an alternate is still checked against the rest");
    // A shared button moved up into the tabs.
    let up = rc.replacen("IDC_SET_SAVE, 165, 204", "IDC_SET_SAVE, 165, 150", 1);
    assert!(settings_layout_problems(&up, SETTINGS_SCREEN).iter().any(|p| p.contains("not below the tab control")), "a button inside the tabs");
}

/// What is wrong with the Picture, Sound and Updates boxes against `want` (box, note, box, note...;
/// the test below reads them from the maintainer's settings note named by `REVIVAL_SETTINGS_DESIGN`,
/// and returns at once, checking nothing, without it): each box in `rc`'s Settings must be followed
/// by its note. The Updates note is set at run time from Welcome's `NOTE_UPDATES` (shared with Install), so it is looked for in `welcome` instead.
fn box_text_problems(want: &[String], rc: &str, welcome: &str) -> Vec<String> {
    let got = dialog_texts(rc, "IDD_SETTINGS");
    let mut out = Vec::new();
    for pair in want.chunks(2) {
        let [label, note] = pair else {
            out.push(format!("{pair:?} has no note"));
            continue;
        };
        match got.iter().position(|t| t == label) {
            None => out.push(format!("IDD_SETTINGS lacks {label:?}")),
            Some(i) if got.get(i + 1) == Some(note) => {}
            Some(i) if got.get(i + 1).is_some_and(String::is_empty) && welcome.contains(&format!("\"{note}\"")) => {}
            Some(i) => out.push(format!("{label:?} is followed by {:?}, expected {note:?}", got.get(i + 1))),
        }
    }
    out
}

#[test]
fn the_other_boxes_use_the_designs_text() {
    let Some(md) = settings_design() else { return };
    let want = fenced_after(&md, "### The Picture, Sound and Updates boxes");
    assert_eq!(want.len(), 12, "six boxes and their notes: {want:#?}");
    let (rc, welcome) = (include_str!("../resources/dialogs.rc"), include_str!("../src/ui/welcome.rs"));
    let p = box_text_problems(&want, rc, welcome);
    assert!(p.is_empty(), "{p:#?}");
    // A changed note is seen.
    let changed = rc.replacen("They are static.", "They are still.", 1);
    assert_eq!(box_text_problems(&want, &changed, welcome).len(), 1, "a changed note");
}

/// The fixed lines of the Your game page.
const YOUR_GAME_TEXT: [&str; 3] = [
    "Please use the tabs above to customize each part of Revival: Picture, Sound, Cybrids, Manual and (Automatic) Updates.",
    "Use the \"Use recommended settings\" button to select all recommended Revival settings.",
    "Press Save to re-apply your selected Revival settings to your copy of CyberStorm.",
];

/// The Your game page is the first page, with the lines above in it.
#[test]
fn the_first_page_is_your_game() {
    let p = pages(SETTINGS_SCREEN);
    assert_eq!(p.first().map(|(n, _)| n.as_str()), Some("Your game"));
    assert_eq!(p[0].1, ["IDC_SET_VERSION", "IDC_SET_TABS_NOTE", "IDC_SET_RECOMMENDED_NOTE", "IDC_SET_SAVE_NOTE"]);
    let texts = dialog_texts(include_str!("../resources/dialogs.rc"), "IDD_SETTINGS");
    for want in YOUR_GAME_TEXT {
        assert!(texts.iter().any(|t| t == want), "IDD_SETTINGS lacks {want:?}");
    }
    // The two lines filled in at run time, as settings_screen.rs writes them.
    for want in ["Your CyberStorm game version: {v}. To change it, install again.", "Your detected screen size: {w} x {hgt}"] {
        assert!(SETTINGS_SCREEN.contains(want), "settings_screen.rs lacks {want:?}");
    }
    // A doubled quote in the resource file reads as one quote.
    assert_eq!(quoted("LTEXT \"a \"\"b\"\" c\", -1"), ["a \"b\" c"]);
}

/// The Manual page, in
/// template order: the line asking for the choice, then the two choices, each followed by its
/// note, matches the maintainer's settings note when `REVIVAL_SETTINGS_DESIGN` names it (else checks nothing).
#[test]
fn the_manual_page_uses_the_designs_text() {
    let Some(md) = settings_design() else { return };
    let want = fenced_after(&md, "### The Manual page");
    assert_eq!(want.len(), 5, "{want:#?}");
    let got = dialog_texts(include_str!("../resources/dialogs.rc"), "IDD_SETTINGS");
    let i = got.iter().position(|t| *t == want[0]).expect("the Manual page's first line");
    assert_eq!(got[i..i + 5], want[..]);
    assert_eq!(pages(SETTINGS_SCREEN)[4].0, "Manual", "Manual sits between Cybrids and Updates");
    // The two choices carry Alt+I and Alt+N, each on nothing else (the window-wide check covers
    // the rest).
    let keys = shortcuts(include_str!("../resources/dialogs.rc"));
    assert_eq!(keys["IDD_SETTINGS"][&'i'], [want[1].clone()]);
    assert_eq!(keys["IDD_SETTINGS"][&'n'], [want[3].clone()]);
}


/// The Mods page: the seventh and last page, with
/// the expected lines and places, and no Alt letter on any of its controls (the mods' own labels,
/// made at run time, carry none either: an ampersand in one is doubled, so it shows as text).
#[test]
fn the_mods_page_is_the_designs() {
    let rc = include_str!("../resources/dialogs.rc");
    let p = pages(SETTINGS_SCREEN);
    assert_eq!(p.last().map(|(n, ids)| (n.as_str(), ids.len())), Some(("Mods", 5)));
    let texts = dialog_texts(rc, "IDD_SETTINGS");
    for want in [
        "Mods are OPTIONAL changes to the game. Tick the ones you want, then press Save.",
        "The mods settings file (settings.toml) has a mistake in it, so nothing here can be changed.",
        "Use recommended settings",
    ] {
        assert!(texts.iter().any(|t| t == want), "IDD_SETTINGS lacks {want:?}");
    }
    let ctls = controls(rc, "IDD_SETTINGS");
    let at = |id: &str| ctls.iter().find(|c| c.id == id).map(|c| (c.x, c.y, c.w, c.h)).unwrap();
    assert_eq!(at("IDC_SET_MODS_INTRO"), (10, 24, 280, 16));
    assert_eq!(at("IDC_SET_MODS_GROUPS"), (10, 44, 80, 138));
    assert_eq!(at("IDC_SET_MODS_PANE"), (96, 44, 194, 138));
    let keys = shortcuts(rc);
    for t in texts.iter().filter(|t| t.starts_with("Mods are") || t.starts_with("The mods") || *t == "Use recommended settings") {
        assert!(!keys["IDD_SETTINGS"].values().flatten().any(|k| k == t), "{t:?} carries an Alt letter");
    }
    let pane = include_str!("../src/ui/mods_pane.rs");
    assert_eq!(pane.matches(".replace('&', \"&&\")").count(), 2, "both kinds of tick-box label double an ampersand");
    // The pane's template is a child that scrolls and lets Tab through.
    let tpl: Vec<&str> = rc.lines().skip_while(|l| !l.starts_with("IDD_MODS_PANE DIALOGEX")).take(2).collect();
    assert_eq!(tpl.first().copied(), Some("IDD_MODS_PANE DIALOGEX 0, 0, 194, 138"), "the pane's size is IDC_SET_MODS_PANE's");
    assert!(tpl[1].contains("DS_CONTROL") && tpl[1].contains("WS_CHILD") && tpl[1].contains("WS_VSCROLL"), "{tpl:?}");
}

/// The Settings window's outer size in pixels at `scale` (1.0 = 100 %), for a dialog of `w` x `h`
/// units: a unit is about 1.75 px across and 1.875 px down at 100 % (Segoe UI 9: measured down on
/// Windows 11, 2026-12-04; across worked out from its average character width of 7 px), plus a
/// 31 px title bar and 8 px of frame at 100 %, all scaled.
fn window_px(w: u32, h: u32, scale: f64) -> (f64, f64) {
    (f64::from(w) * 1.75 * scale + 16.0 * scale, f64::from(h) * 1.875 * scale + 31.0 * scale + 8.0 * scale)
}

/// Whether a window of `px` fits a 1366 x 768 screen at `scale` less its taskbar (40 px at 100 %).
fn fits_1366(px: (f64, f64), scale: f64) -> bool {
    px.0 <= 1366.0 && px.1 <= 768.0 - 40.0 * scale
}

/// The Settings window, with its seventh tab, still fits a 1366 x 768 screen at 100, 125 and 150 %.
#[test]
fn settings_fits_a_1366_by_768_screen() {
    let rc = include_str!("../resources/dialogs.rc");
    let line = rc.lines().find(|l| l.starts_with("IDD_SETTINGS DIALOGEX")).unwrap();
    let nums: Vec<u32> = line.split(',').filter_map(|f| f.trim().parse().ok()).collect();
    let (w, h) = (nums[nums.len() - 2], nums[nums.len() - 1]);
    for scale in [1.0, 1.25, 1.5] {
        let px = window_px(w, h, scale);
        assert!(fits_1366(px, scale), "at {}%: {px:?} px does not fit 1366 x 768", scale * 100.0);
    }
    // The control: a window 30 units taller does not fit at 150 %.
    assert!(!fits_1366(window_px(w, h + 30, 1.5), 1.5));
}
