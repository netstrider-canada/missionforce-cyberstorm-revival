//! Resource and control ids shared by the Rust dialog code and the `.rc` templates.
//!
//! This file is the source of truth. `resources/ids.h` carries the same names and values as
//! `#define`s for windres; the tests at the bottom parse both files (and `resources/dialogs.rc`)
//! and fail when they drift, so a renumbered control can never silently break a dialog.
//!
//! Ranges: icon 1, bitmap 2, dialogs 100..199, controls 1000..1999 (each dialog's in
//! its own blocks, as the headings below show), timers and messages are not resources and live in `mod.rs`.

// --- Icon --------------------------------------------------------------------------------
/// The application icon (16 to 256 px in `resources/app.ico`, built by `tools/make-art.sh`).
pub const IDI_APP: u16 = 1;
/// The Welcome screen's banner picture (`resources/banner.bmp`, built by `tools/make-art.sh`).
pub const IDB_BANNER: u16 = 2;

// --- Dialog templates --------------------------------------------------------------------
/// The first screen: the actions, each with a line saying what it does.
pub const IDD_WELCOME: u16 = 100;
/// Installing from the disc or a folder copy of it.
pub const IDD_INSTALL: u16 = 101;
/// Settings, in six tabs: Your game, Picture, Sound, Cybrids, Manual, Updates; a seventh, Mods, in builds with a mod.
pub const IDD_SETTINGS: u16 = 102;
/// Shown while the game runs.
pub const IDD_PLAY: u16 = 103;
/// Building the problem report and opening the GitHub issue.
pub const IDD_REPORT: u16 = 104;
/// Removing everything Revival made.
pub const IDD_REMOVE: u16 = 105;
/// Credits and licences.
pub const IDD_CREDITS: u16 = 106;
/// The Mods tab's scrolling pane in Settings: an empty child dialog that
/// Settings fills with each mod's tick box, note and settings at run time.
pub const IDD_MODS_PANE: u16 = 107;

// --- Welcome -----------------------------------------------------------------------------
/// The banner picture across the top of Welcome (a static control showing IDB_BANNER).
pub const IDC_WELCOME_BANNER: u16 = 1008;
/// Install...
pub const IDC_WELCOME_INSTALL: u16 = 1001;
/// Play (disabled until an install exists).
pub const IDC_WELCOME_PLAY: u16 = 1002;
/// Settings... (disabled until an install exists).
pub const IDC_WELCOME_SETTINGS: u16 = 1003;
/// Quit.
pub const IDC_WELCOME_QUIT: u16 = 1005;
/// Uninstall... (always enabled: Revival makes its log folder the moment it starts).
pub const IDC_WELCOME_REMOVE: u16 = 1006;
/// Project page (opens the GitHub page in the browser).
pub const IDC_WELCOME_PROJECT: u16 = 1007;
/// Music off / Music on (present only in a build with a track).
pub const IDC_WELCOME_MUSIC: u16 = 1004;
/// The line beside it, a link control naming the tune and its composer.
pub const IDC_WELCOME_MUSIC_NOTE: u16 = 1009;
/// Credits... (opens the Credits screen).
pub const IDC_WELCOME_CREDITS: u16 = 1010;
/// The line at the top of Welcome: "Use this launcher to:", or news of a new version with an
/// Update link, or the state of rebuilding the game for a new version.
pub const IDC_WELCOME_NOTICE: u16 = 1011;
/// Game manual (opens the manual chosen in Settings).
pub const IDC_WELCOME_MANUAL: u16 = 1012;

// --- Install -----------------------------------------------------------------------------
// Install 1100..1139: one template, five pages of controls shown and hidden; every Alt+letter
// in it must be unique across pages.
/// The page heading (every page).
pub const IDC_INSTALL_HEAD: u16 = 1100;
/// Where is your game?: the first source row (radio).
pub const IDC_INSTALL_ROW1: u16 = 1101;
/// The second source row.
pub const IDC_INSTALL_ROW2: u16 = 1102;
/// The third source row.
pub const IDC_INSTALL_ROW3: u16 = 1103;
/// The fourth source row (at most three found sources, then Somewhere else).
pub const IDC_INSTALL_ROW4: u16 = 1104;
/// The nothing-found text, shown instead of the rows.
pub const IDC_INSTALL_NONE: u16 = 1105;
/// The hint under the rows.
pub const IDC_INSTALL_HINT: u16 = 1106;
/// Look again.
pub const IDC_INSTALL_LOOK: u16 = 1107;
/// Pick a folder... / Pick the folder myself...
pub const IDC_INSTALL_PICK: u16 = 1108;
/// Where should it go?: the folder box.
pub const IDC_INSTALL_DEST: u16 = 1110;
/// Change... (the folder picker).
pub const IDC_INSTALL_CHANGE: u16 = 1111;
/// The note under the folder box (plain, or red with the reason it cannot work).
pub const IDC_INSTALL_DEST_NOTE: u16 = 1112;
/// Add Sierra's update?: No, keep the original game (radio).
pub const IDC_INSTALL_UPD_NO: u16 = 1120;
/// Yes (radio).
pub const IDC_INSTALL_UPD_YES: u16 = 1121;
/// How the update is got, under Yes.
pub const IDC_INSTALL_UPD_NOTE: u16 = 1122;
/// I already have the patch file...
pub const IDC_INSTALL_UPD_FILE: u16 = 1123;
/// Installing...: the progress bar.
pub const IDC_INSTALL_PROGRESS: u16 = 1125;
/// The status under the bar.
pub const IDC_INSTALL_STATUS: u16 = 1126;
/// Done: the Desktop shortcut tick box.
pub const IDC_INSTALL_SHORTCUT: u16 = 1130;
/// Done: the note.
pub const IDC_INSTALL_DONE_NOTE: u16 = 1131;
/// Done: "Automatically check for new versions of Revival" (unticked).
pub const IDC_INSTALL_UPDATES: u16 = 1132;
/// Done: the line under it saying what the check sends.
pub const IDC_INSTALL_UPDATES_NOTE: u16 = 1133;
/// < Back.
pub const IDC_INSTALL_BACK: u16 = 1135;
/// Next >.
pub const IDC_INSTALL_NEXT: u16 = 1136;
/// Install.
pub const IDC_INSTALL_GO: u16 = 1137;
/// Finish.
pub const IDC_INSTALL_FINISH: u16 = 1138;
/// Cancel.
pub const IDC_INSTALL_CANCEL: u16 = 1139;

// --- Settings ----------------------------------------------------------------------------
/// Full screen radio button (first of the pair).
pub const IDC_SET_FULLSCREEN: u16 = 1032;
/// Window radio button (second of the pair).
pub const IDC_SET_WINDOW: u16 = 1033;
/// Bigger battlefield (extra terrain) check box.
pub const IDC_SET_EXTRA_TERRAIN: u16 = 1034;
/// Hint text on the menu bar check box.
pub const IDC_SET_HINT_ON_MENU: u16 = 1035;
/// Play intro check box.
pub const IDC_SET_PLAY_INTRO: u16 = 1036;
/// Music drop-down (On / Off).
pub const IDC_SET_MUSIC: u16 = 1037;
/// Music volume edit box, 0..100.
pub const IDC_SET_VOLUME: u16 = 1038;
/// Colour cycling fix check box.
pub const IDC_SET_COLOUR_FIX: u16 = 1039;
/// Status line ("Applying the settings...").
pub const IDC_SET_STATUS: u16 = 1040;
/// Save.
pub const IDC_SET_SAVE: u16 = 1041;
/// Cancel.
pub const IDC_SET_CANCEL: u16 = 1042;
/// Use recommended settings: put the starting settings back in the controls (not saved yet).
pub const IDC_SET_RECOMMENDED: u16 = 1043;
/// The read-only "Your CyberStorm game version" line (the update is chosen only at install),
/// with "Your detected screen size: W x H" on the line below it in the same box.
pub const IDC_SET_VERSION: u16 = 1044;
/// "Automatically check for new versions of Revival".
pub const IDC_SET_UPDATES: u16 = 1045;
/// The line under it saying what the check sends.
pub const IDC_SET_UPDATES_NOTE: u16 = 1046;
/// "Apply a smoothing filter" check box.
pub const IDC_SET_SMOOTH: u16 = 1047;
/// "Enable buying and selling of Cybrids" check box (`cybrids_for_sale`).
pub const IDC_SET_CYBRIDS: u16 = 1048;
/// "Enable Cybrid customization" check box (`cybrid_refit`);
/// enabled only while [`IDC_SET_CYBRIDS`] is ticked.
pub const IDC_SET_CYBRID_REFIT: u16 = 1049;
// Settings 1200..1223: added with the tabs. Every note and label has an id so a
// page change can show and hide it.
/// The tab control across the top: Your game, Picture, Sound, Cybrids, Manual, Updates, and Mods in builds with a mod.
pub const IDC_SET_TABS: u16 = 1200;
/// Picture: "The picture is made as large as your screen or window allows."
pub const IDC_SET_PICTURE_NOTE: u16 = 1201;
/// Picture: the line under Apply a smoothing filter.
pub const IDC_SET_SMOOTH_NOTE: u16 = 1202;
/// Picture: the line under Animate water and lights.
pub const IDC_SET_COLOUR_FIX_NOTE: u16 = 1203;
/// Picture: the line under Show a bigger battlefield.
pub const IDC_SET_EXTRA_TERRAIN_NOTE: u16 = 1204;
/// Picture: the line under Show hints in the menu bar.
pub const IDC_SET_HINT_NOTE: u16 = 1205;
/// Sound: the "Music:" label.
pub const IDC_SET_MUSIC_NOTE: u16 = 1206;
/// Sound: the "Volume:" label.
pub const IDC_SET_VOLUME_NOTE: u16 = 1207;
/// Sound: "0 to 100" after the volume box.
pub const IDC_SET_VOLUME_RANGE_NOTE: u16 = 1208;
/// Cybrids: the line at the top of the page.
pub const IDC_SET_CYBRIDS_INTRO_NOTE: u16 = 1209;
/// Cybrids: the line under the buying and selling box.
pub const IDC_SET_CYBRIDS_NOTE: u16 = 1210;
/// Cybrids: the line under the customization box.
pub const IDC_SET_CYBRID_REFIT_NOTE: u16 = 1211;
/// Sound: the line under Play the opening movie.
pub const IDC_SET_PLAY_INTRO_NOTE: u16 = 1214;
/// Your game: the line pointing at the other tabs.
pub const IDC_SET_TABS_NOTE: u16 = 1215;
/// Your game: the line about the Use recommended settings button.
pub const IDC_SET_RECOMMENDED_NOTE: u16 = 1216;
/// Your game: the line about Save.
pub const IDC_SET_SAVE_NOTE: u16 = 1217;
/// Manual: "Revival's offline RBXIT manual (recommended)" radio (`manual = "revival"`);
/// the default.
pub const IDC_SET_MANUAL_REVIVAL: u16 = 1218;
/// Manual: the line under it.
pub const IDC_SET_MANUAL_REVIVAL_NOTE: u16 = 1219;
/// Manual: "Online CyberStorm Museum manual" radio.
pub const IDC_SET_MANUAL_ONLINE: u16 = 1220;
/// Manual: the line under it.
pub const IDC_SET_MANUAL_ONLINE_NOTE: u16 = 1221;
/// Manual: the line above the two choices.
pub const IDC_SET_MANUAL_NOTE: u16 = 1222;
/// Cybrids: the note under the buying and selling box's line (only kills made with 0.3.0 or later count).
pub const IDC_SET_CYBRIDS_KILLS_NOTE: u16 = 1223;
// Settings 1224..1228: the Mods tab, shown only when the build carries a mod.
/// Mods: the line at the top of the page.
pub const IDC_SET_MODS_INTRO: u16 = 1224;
/// Mods: the list of groups down the left, each with "on / all".
pub const IDC_SET_MODS_GROUPS: u16 = 1225;
/// Mods: the place of the scrolling pane; at run time the pane itself ([`IDD_MODS_PANE`]) takes
/// this id and this place.
pub const IDC_SET_MODS_PANE: u16 = 1226;
/// Mods: the line shown instead of the pane when settings.toml has a mistake in it.
pub const IDC_SET_MODS_BROKEN: u16 = 1227;
/// Mods: "Use recommended settings", shown with that line: replaces the broken file with a
/// fresh one (the shared IDC_SET_RECOMMENDED is hidden on the page meanwhile).
pub const IDC_SET_MODS_DEFAULTS: u16 = 1228;

// --- Play --------------------------------------------------------------------------------
/// "Running... 1:23", then the exit result.
pub const IDC_PLAY_STATE: u16 = 1050;
/// Report a problem... (hidden unless the game exited with a non-zero code).
pub const IDC_PLAY_REPORT: u16 = 1051;
/// Quit / Close (disabled while the game runs).
pub const IDC_PLAY_QUIT: u16 = 1052;

// --- Report ------------------------------------------------------------------------------
/// What the report contains.
pub const IDC_REPORT_INFO: u16 = 1060;
/// Create report.
pub const IDC_REPORT_CREATE: u16 = 1061;
/// The zip's path (or why there is none), once created.
pub const IDC_REPORT_PATH: u16 = 1062;
/// Open folder.
pub const IDC_REPORT_OPEN_FOLDER: u16 = 1063;
/// Open GitHub issue.
pub const IDC_REPORT_OPEN_ISSUE: u16 = 1064;
/// The one manual step: drag the zip into the issue.
pub const IDC_REPORT_STEP: u16 = 1065;
/// Close.
pub const IDC_REPORT_CLOSE: u16 = 1066;

// --- Remove ------------------------------------------------------------------------------
/// What will be removed, in plain words.
pub const IDC_REMOVE_TEXT: u16 = 1070;
/// "Keep my saved games" check box (ticked by default; hidden when there are none).
pub const IDC_REMOVE_KEEP: u16 = 1071;
/// Remove.
pub const IDC_REMOVE_GO: u16 = 1072;
/// Cancel (the default button).
pub const IDC_REMOVE_CANCEL: u16 = 1073;

// --- Credits ------------------------------------------------------------
/// The line above the text: name, version, licence, the project link.
pub const IDC_CREDITS_HEAD: u16 = 1080;
/// The read-only text box holding the credits and every licence.
pub const IDC_CREDITS_TEXT: u16 = 1081;
/// Close (the default button).
pub const IDC_CREDITS_CLOSE: u16 = 1082;

#[cfg(test)]
mod tests {
    //! Drift checks between this file, `resources/ids.h` and `resources/dialogs.rc`. Pure text
    //! parsing, so they also run on a Linux host: `rustc --edition 2024 --test src/ui/ids.rs`.
    use std::collections::BTreeMap;

    const IDS_RS: &str = include_str!("ids.rs");
    const IDS_H: &str = include_str!("../../resources/ids.h");
    const DIALOGS_RC: &str = include_str!("../../resources/dialogs.rc");
    const APP_RC: &str = include_str!("../../resources/app.rc");

    /// `pub const NAME: u16 = 123;` lines of this file.
    fn rs_ids() -> BTreeMap<String, u32> {
        let mut m = BTreeMap::new();
        for line in IDS_RS.lines() {
            let Some(rest) = line.trim().strip_prefix("pub const ") else { continue };
            let (name, rest) = rest.split_once(':').expect("const without a type");
            let value = rest.split_once('=').expect("const without a value").1;
            let value = value.trim().trim_end_matches(';').trim();
            let v: u32 = value.parse().expect("id is not a decimal number");
            assert!(m.insert(name.trim().to_string(), v).is_none(), "{name} defined twice");
        }
        m
    }

    /// `#define NAME 123` lines of ids.h.
    fn h_ids() -> BTreeMap<String, u32> {
        let mut m = BTreeMap::new();
        for line in IDS_H.lines() {
            let mut it = line.split_whitespace();
            if it.next() != Some("#define") {
                continue;
            }
            let name = it.next().expect("#define without a name");
            if name == "CYBERSTORM_IDS_H" {
                continue; // the include guard
            }
            let v: u32 = it.next().expect("#define without a value").parse().expect("not decimal");
            assert!(m.insert(name.to_string(), v).is_none(), "{name} defined twice in ids.h");
        }
        m
    }

    /// Every identifier token starting with one of our prefixes in an .rc text, comments
    /// stripped (`//` lines and `/* */` blocks).
    fn rc_refs(rc: &str) -> Vec<String> {
        let mut text = String::new();
        let mut rest = rc;
        while let Some(i) = rest.find("/*") {
            text.push_str(&rest[..i]);
            rest = rest[i..].split_once("*/").map_or("", |(_, r)| r);
        }
        text.push_str(rest);
        let mut out = Vec::new();
        for line in text.lines() {
            let line = line.split("//").next().unwrap_or("");
            // String literals are captions, not ids: drop them.
            let code: String =
                line.split('"').enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, s)| s).collect();
            for tok in code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                if ["IDD_", "IDC_", "IDI_", "IDB_"].iter().any(|p| tok.starts_with(p)) {
                    out.push(tok.to_string());
                }
            }
        }
        out
    }

    #[test]
    fn ids_h_matches_ids_rs() {
        let (rs, h) = (rs_ids(), h_ids());
        assert!(rs.len() > 30, "parsed only {} ids from ids.rs", rs.len());
        assert_eq!(rs, h, "resources/ids.h and src/ui/ids.rs differ");
    }

    #[test]
    fn ids_are_unique() {
        let mut seen = BTreeMap::new();
        for (name, v) in rs_ids() {
            // Dialog and icon ids live in separate resource namespaces from control ids, but
            // keeping every value unique makes a mixed-up id impossible rather than subtle.
            if let Some(other) = seen.insert(v, name.clone()) {
                panic!("{name} and {other} share the value {v}");
            }
        }
    }

    #[test]
    fn rc_files_reference_only_defined_ids() {
        let h = h_ids();
        for (file, text) in [("dialogs.rc", DIALOGS_RC), ("app.rc", APP_RC)] {
            for r in rc_refs(text) {
                assert!(h.contains_key(&r), "{file} uses {r}, which ids.h does not define");
            }
        }
    }

    #[test]
    fn every_id_is_used_in_a_template() {
        let used: Vec<String> = rc_refs(DIALOGS_RC).into_iter().chain(rc_refs(APP_RC)).collect();
        for name in rs_ids().keys() {
            assert!(used.contains(name), "{name} is defined but no .rc template uses it");
        }
    }

    #[test]
    fn negative_control_catches_an_undefined_id() {
        // The parser must see an id inside a control line and ignore one inside a caption.
        let refs = rc_refs("PUSHBUTTON \"IDC_NOT_AN_ID\", IDC_MADE_UP, 1, 2, 3, 4 // IDC_C\n");
        assert_eq!(refs, vec!["IDC_MADE_UP".to_string()]);
        assert!(!h_ids().contains_key("IDC_MADE_UP"));
    }
}
