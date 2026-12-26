//! The mod layer: Revival's side of installing a mod loader beside the game.
//!
//! The loader is a separate 32-bit DLL, `injector.dll`, that the game program loads at start
//! because Revival adds it to the program's imports. It is not in public releases yet: a build of
//! Revival carries it only when `resources/injector.dll` was present at build time
//! (`cfg(modlayer_embedded)`, see `install.rs`), and every other build installs no mod layer at
//! all. This module is the same in both kinds of build and holds no part of the loader.
//!
//! What Revival does for the loader, all from the untouched game program at every rebuild:
//! - [`add_loader`]: one more import in a section of its own, `.lncm`, after the picture-fit
//!   helper's, and a 1 MB stack reserve (the loader runs on the game's first thread, which the
//!   game gives 48 KB);
//! - [`record_text`]: `mods\revival.txt`, which names the edition, the SHA-256 of the game
//!   program exactly as built, and each installed mod with its DLL's SHA-256. The loader hashes
//!   the program it finds itself in and loads nothing unless the two agree, so it can never
//!   change a game program Revival did not build;
//! - [`game_outputs`]: the files in the game folder that are the mod layer's, so Uninstall can
//!   take exactly those away.
//!
//! [`set_setting`] is the edit the Mods tab of Revival's Settings screen makes in `settings.toml`,
//! the mods' own settings file: one value changed, every other byte kept.
//!
//! Nothing here executes code; it reads and writes bytes and text in memory.

#![forbid(unsafe_code)]

use crate::error::{Error, Result};
use crate::pe::Pe;

/// The loader's file name beside the game, and the name the game program imports.
pub const LOADER_DLL: &str = "injector.dll";
/// The one function the game program imports from the loader. The game never calls it; the
/// import is what makes Windows load the DLL.
pub const LOADER_EXPORT: &str = "InjectorVersion";
/// Name of the section [`add_loader`] adds.
pub const SECTION_NAME: &str = ".lncm";
/// The stack reserve [`add_loader`] sets, in bytes (1 MB).
pub const STACK_RESERVE: u32 = 0x10_0000;
/// The folder beside the game that holds the mods and Revival's record.
pub const MODS_DIR: &str = "mods";
/// Revival's record inside [`MODS_DIR`].
pub const RECORD_FILE: &str = "revival.txt";
/// The mods' settings file beside the game, made by the loader at the first start with a mod.
pub const SETTINGS_FILE: &str = "settings.toml";
/// The loader's log beside the game, begun again at every start.
pub const LOG_FILE: &str = "mods.log";
/// The version of the loader's record and mod lists this Revival writes for.
pub const LOADER_VERSION: u32 = 2;
/// The editions the loader knows, by their ids in `patches/editions.toml`.
pub const EDITIONS: [&str; 3] = ["1.00a-en", "1.10a-en", "gog-1.1-en"];

/// One mod Revival installs: `mods\<name>.dll` and its SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledMod {
    /// Lower-case letters, digits and `_` ([`is_mod_name`]).
    pub name: String,
    /// SHA-256 of the DLL, lower-case hex.
    pub sha256: String,
}

/// What a mod offers, as Revival knows it without loading the 32-bit DLL: written by the build
/// that makes the mod (`tools/build-modlayer.sh --embed-mod`, from the mod's own `about!` line
/// and `settings!` list) and embedded beside its DLL, where the Mods tab
/// reads it; [`Description::parse`] refuses anything that tab or [`set_setting`] could not use.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Description {
    /// The mod's name: its DLL is `mods\<name>.dll` and its section in `settings.toml` `[<name>]`.
    pub name: String,
    /// One line saying what the mod does.
    pub about: String,
    /// The tick box's label on the Mods tab of Settings, in plain words ("Exit at once"); the
    /// name when absent. From the mod's `[package.metadata.revival]` table.
    #[serde(default)]
    pub title: Option<String>,
    /// The mod's group on the Mods tab, one of [`GROUPS`] but the last; "Other" when absent.
    #[serde(default)]
    pub group: Option<String>,
    /// The line under the tick box, "ON: ... OFF: ..."; the `about` line when absent.
    #[serde(default)]
    pub note: Option<String>,
    /// The editions the mod has addresses for, as the record names them ([`EDITIONS`]); every
    /// edition when absent.
    #[serde(default)]
    pub editions: Option<Vec<String>>,
    /// The mod's own settings, in its order (every mod also has `enabled`, which is not listed).
    #[serde(default, rename = "setting")]
    pub settings: Vec<SettingDescription>,
}

/// The groups of the Mods tab, in the order its list shows them. A description names one of
/// the first four; one that names none is in the last.
pub const GROUPS: [&str; 5] = ["Balance", "Tweaks", "Quality of life", "Time savers", "Other"];

/// Whether a mod is on when `settings.toml` has no `enabled` line for it: the loader's own
/// default (it loads every mod whose section does not say `enabled = false`).
pub const ENABLED_BY_DEFAULT: bool = true;

/// The most settings a mod may have of its own (the Mods tab gives each mod room for that many).
pub const MAX_SETTINGS: usize = 31;

/// The descriptions of a fixture build: made-up mods for looking at the Mods tab, listed by
/// build.rs from the folder `CYBERSTORM_MODS_FIXTURE` names (`tests/fixtures/mods-tab/`). Empty
/// in every other build. They have no DLL and are never installed: only the Settings screen reads
/// them, and tools/release.sh refuses to run while the variable is set.
pub const FIXTURE: &[&str] = include!(concat!(env!("OUT_DIR"), "/modlayer_fixture.rs"));

/// One setting of a mod ([`Description`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingDescription {
    /// Its key in the mod's section of `settings.toml`.
    pub name: String,
    /// What it does, for the player; may hold several lines.
    pub help: String,
    /// The values to choose from; `["false", "true"]` for a tick box.
    pub choices: Vec<String>,
    /// The value it has until the player changes it, one of `choices`.
    pub default: String,
}

impl SettingDescription {
    /// True for a yes-or-no setting, written `true` or `false` in the file.
    pub fn is_yes_or_no(&self) -> bool {
        self.choices == ["false", "true"]
    }

    /// A choice as [`set_setting`] writes it: `true`/`false`, or the word in quotes.
    pub fn written(&self, choice: &str) -> String {
        if self.is_yes_or_no() { choice.to_string() } else { format!("\"{choice}\"") }
    }
}

impl Description {
    /// Read a mod's description and check it: a plain mod name, one line of `about`, and for each
    /// setting a plain name other than `enabled`, used once, at least one choice, each a plain
    /// word used once, and a default that is one of them.
    pub fn parse(text: &str) -> Result<Description> {
        let d: Description = toml::from_str(text).map_err(|e| Error::Format(format!("a mod's description cannot be read: {e}")))?;
        let bad = |what: String| Err(Error::Format(format!("the description of the mod {:?}: {what}", d.name)));
        if !is_mod_name(&d.name) {
            return bad("its name is not plain".into());
        }
        if d.about.trim().is_empty() || d.about.contains(['\n', '\r']) {
            return bad("it needs one line saying what it does".into());
        }
        if d.settings.len() > MAX_SETTINGS {
            return bad(format!("it has more than {MAX_SETTINGS} settings"));
        }
        let mut seen: Vec<&str> = Vec::new();
        for s in &d.settings {
            if !is_mod_name(&s.name) || s.name == "enabled" || seen.contains(&s.name.as_str()) {
                return bad(format!("{:?} cannot be a setting's name here", s.name));
            }
            seen.push(&s.name);
            let word_ok = |c: &String| !c.is_empty() && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b' ');
            let unique = s.choices.iter().enumerate().all(|(i, c)| !s.choices[..i].contains(c));
            if s.choices.is_empty() || !s.choices.iter().all(word_ok) || !unique {
                return bad(format!("the choices of {} are not plain words, each used once", s.name));
            }
            if !s.choices.contains(&s.default) {
                return bad(format!("the default of {} is not one of its choices", s.name));
            }
            if s.help.trim().is_empty() {
                return bad(format!("{} needs a line of help, which is its label", s.name));
            }
        }
        let one_line = |t: &Option<String>| t.as_ref().is_none_or(|t| !t.trim().is_empty() && !t.contains(['\n', '\r']));
        if !one_line(&d.title) || !one_line(&d.note) {
            return bad("its title and note must each be one line".into());
        }
        if d.group.as_deref().is_some_and(|g| !GROUPS[..GROUPS.len() - 1].contains(&g)) {
            return bad(format!("its group must be one of {:?}", &GROUPS[..GROUPS.len() - 1]));
        }
        if let Some(e) = &d.editions {
            let unique = e.iter().enumerate().all(|(i, x)| !e[..i].contains(x));
            if e.is_empty() || !unique || !e.iter().all(|x| EDITIONS.contains(&x.as_str())) {
                return bad(format!("its editions must be some of {EDITIONS:?}, each once"));
            }
        }
        Ok(d)
    }

    /// The tick box's label: the title, or the name.
    pub fn title(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.name)
    }

    /// The mod's group, one of [`GROUPS`].
    pub fn group(&self) -> &str {
        self.group.as_deref().unwrap_or(GROUPS[GROUPS.len() - 1])
    }

    /// The line under the tick box: the note, or the `about` line.
    pub fn note(&self) -> &str {
        self.note.as_deref().unwrap_or(&self.about)
    }

    /// Whether the mod has addresses for `edition` (a record name such as `gog-1.1-en`).
    pub fn is_for(&self, edition: &str) -> bool {
        self.editions.as_ref().is_none_or(|e| e.iter().any(|x| x == edition))
    }
}

/// One mod's values on the Mods tab: whether it is on, and the number of the chosen choice of
/// each of its settings, in the description's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModValues {
    /// The mod is on (`enabled` is not `false`).
    pub on: bool,
    /// For each setting, the index of its value in its `choices`.
    pub settings: Vec<usize>,
}

/// What the Mods tab of Settings shows and what its Save writes, without any window: the mods
/// in name order with the values read from `settings.toml`
/// and the values the player has chosen since. Values are read as the loader reads them: a mod
/// is on unless its section says `enabled = false`, and a setting that is missing or holds no
/// choice of it has its default.
#[derive(Debug, Clone)]
pub struct ModsTab {
    /// The edition of the player's game, as the record names it.
    pub edition: String,
    /// The mods, in name order.
    pub mods: Vec<Description>,
    /// The values as `settings.toml` holds them (the defaults when it is missing or broken).
    pub saved: Vec<ModValues>,
    /// The values on the screen.
    pub now: Vec<ModValues>,
    /// `settings.toml` has a mistake in it (it is not TOML, or not UTF-8): nothing can be changed
    /// and Save writes nothing to it, until [`ModsTab::fresh_file`] replaces it on the player's word.
    pub broken: bool,
}

impl ModsTab {
    /// The tab for `mods` on a game of `edition`, with `file` the bytes of `settings.toml`
    /// (`None` when there is no such file yet).
    pub fn load(mut mods: Vec<Description>, edition: &str, file: Option<&[u8]>) -> ModsTab {
        mods.sort_by(|a, b| a.name.cmp(&b.name));
        let table = match file.map(std::str::from_utf8) {
            None => Some(toml::Table::new()),
            Some(Ok(text)) => text.trim_start_matches('\u{feff}').parse::<toml::Table>().ok(),
            Some(Err(_)) => None,
        };
        let broken = table.is_none();
        let table = table.unwrap_or_default();
        let saved: Vec<ModValues> = mods.iter().map(|d| read_values(d, table.get(&d.name))).collect();
        ModsTab { edition: edition.to_string(), now: saved.clone(), saved, mods, broken }
    }

    /// Whether mod `i` has addresses for the player's game.
    pub fn is_for_game(&self, i: usize) -> bool {
        self.mods[i].is_for(&self.edition)
    }

    /// Whether mod `i` is shown ticked: on, and for the player's game.
    pub fn ticked(&self, i: usize) -> bool {
        self.is_for_game(i) && self.now[i].on
    }

    /// How many mods are ticked.
    pub fn on_count(&self) -> usize {
        (0..self.mods.len()).filter(|&i| self.ticked(i)).count()
    }

    /// The lines of the group list, in order: "All mods" first when two or more groups have a
    /// mod, then each group that has one, in [`GROUPS`] order; each as (name, mods ticked, mods).
    pub fn groups(&self) -> Vec<(String, usize, usize)> {
        let mut out: Vec<(String, usize, usize)> = Vec::new();
        for g in GROUPS {
            let of: Vec<usize> = (0..self.mods.len()).filter(|&i| self.mods[i].group() == g).collect();
            if !of.is_empty() {
                out.push((g.to_string(), of.iter().filter(|&&i| self.ticked(i)).count(), of.len()));
            }
        }
        if out.len() >= 2 {
            out.insert(0, ("All mods".to_string(), self.on_count(), self.mods.len()));
        }
        out
    }

    /// The mods shown for the group list's line `name`, in name order.
    pub fn mods_of(&self, name: &str) -> Vec<usize> {
        (0..self.mods.len()).filter(|&i| name == "All mods" || self.mods[i].group() == name).collect()
    }

    /// The edits Save makes, in order: (section, key, value as written) for every value that
    /// differs from the file, never for a mod that is not for the player's game, and none at all
    /// while the file is broken.
    pub fn edits(&self) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        if self.broken {
            return out;
        }
        for (i, d) in self.mods.iter().enumerate().filter(|&(i, _)| self.is_for_game(i)) {
            let (was, now) = (&self.saved[i], &self.now[i]);
            if was.on != now.on {
                out.push((d.name.clone(), "enabled".to_string(), now.on.to_string()));
            }
            for (k, s) in d.settings.iter().enumerate() {
                if was.settings[k] != now.settings[k] {
                    out.push((d.name.clone(), s.name.clone(), s.written(&s.choices[now.settings[k]])));
                }
            }
        }
        out
    }

    /// How many values differ from the file (the number of edits Save makes).
    pub fn changed_count(&self) -> usize {
        self.edits().len()
    }

    /// The status line: "N mods. M on.", and " K changed since the last Save." when K is not 0.
    pub fn status(&self) -> String {
        let mut s = format!("{} mod{}. {} on.", self.mods.len(), if self.mods.len() == 1 { "" } else { "s" }, self.on_count());
        let k = self.changed_count();
        if k > 0 {
            s.push_str(&format!(" {k} changed since the last Save."));
        }
        s
    }

    /// Use recommended settings: every mod for the player's game and every setting back to its
    /// default. (While the file is broken nothing changes.)
    pub fn recommend(&mut self) {
        if self.broken {
            return;
        }
        for (i, d) in self.mods.iter().enumerate() {
            if d.is_for(&self.edition) {
                self.now[i] = defaults(d);
            }
        }
    }

    /// The text of `settings.toml` after Save: `text` (the file as it is, empty when missing)
    /// with every edit of [`ModsTab::edits`] made by [`set_setting`], every other byte kept.
    pub fn apply(&self, text: &str) -> Result<String> {
        self.edits().iter().try_fold(text.to_string(), |t, (s, k, v)| set_setting(&t, s, k, v))
    }

    /// A fresh `settings.toml` for the Mods page's own "Use recommended settings" on a broken file: every mod for the
    /// player's game with its defaults.
    pub fn fresh_file(&self) -> Result<String> {
        let mut t = String::from("# Settings for the mods. Changes apply the next time you start the game.\r\n# Written by Revival's Settings, with every mod's default.\r\n");
        for d in self.mods.iter().filter(|d| d.is_for(&self.edition)) {
            let v = defaults(d);
            t = set_setting(&t, &d.name, "enabled", &v.on.to_string())?;
            for (k, s) in d.settings.iter().enumerate() {
                t = set_setting(&t, &d.name, &s.name, &s.written(&s.choices[v.settings[k]]))?;
            }
        }
        Ok(t)
    }
}

/// A mod's default values: on as the loader has it, each setting at its default.
fn defaults(d: &Description) -> ModValues {
    ModValues { on: ENABLED_BY_DEFAULT, settings: d.settings.iter().map(|s| s.choices.iter().position(|c| *c == s.default).unwrap_or(0)).collect() }
}

/// A mod's values from its section in `settings.toml` (`None` when it has none), read as the
/// loader reads them.
fn read_values(d: &Description, section: Option<&toml::Value>) -> ModValues {
    let mut v = defaults(d);
    let Some(section) = section.and_then(toml::Value::as_table) else { return v };
    // The loader reads `enabled` like any yes-or-no setting, so a quoted "false" in any case is
    // off too (the loader's own test, `values_are_read_as_the_mods_tab_reads_them`, has this file).
    if written(section.get("enabled")).as_deref() == Some("false") {
        v.on = false;
    }
    for (k, s) in d.settings.iter().enumerate() {
        if let Some(i) = written(section.get(&s.name)).and_then(|w| s.choices.iter().position(|c| *c == w)) {
            v.settings[k] = i;
        }
    }
    v
}

/// A value of `settings.toml` as the loader compares it with a setting's choices: a word trimmed
/// and in lower case, or `true` / `false`; `None` for anything else.
fn written(value: Option<&toml::Value>) -> Option<String> {
    match value {
        Some(toml::Value::String(t)) => Some(t.trim().to_lowercase()),
        Some(toml::Value::Boolean(b)) => Some(b.to_string()),
        _ => None,
    }
}

/// Add the loader to a game program that already has every other change: the import of
/// [`LOADER_EXPORT`] from [`LOADER_DLL`] in a new last section [`SECTION_NAME`], and the
/// [`STACK_RESERVE`]. Refuses a program that already imports the loader.
pub fn add_loader(bytes: &mut Vec<u8>) -> Result<()> {
    if has_loader(bytes)? {
        return Err(Error::Verify(format!("the executable already imports {LOADER_DLL}")));
    }
    Pe::add_import_in(bytes, SECTION_NAME, LOADER_DLL, &[LOADER_EXPORT])?;
    Pe::set_stack_reserve(bytes, STACK_RESERVE)
}

/// True when the program imports [`LOADER_DLL`].
pub fn has_loader(bytes: &[u8]) -> Result<bool> {
    Ok(Pe::imports(bytes)?.iter().any(|(dll, _)| dll.eq_ignore_ascii_case(LOADER_DLL)))
}

/// True for a name a mod may have: 1 to 40 lower-case letters, digits and `_`, so it is safe
/// as a file name and as a section of the settings file.
pub fn is_mod_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 40 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The text of `mods\revival.txt` for a game program of `edition` whose bytes hash to
/// `game_sha256`, with `mods` in load order. Refuses an edition the loader does not know, a
/// hash that is not one, and a mod name that is not plain.
pub fn record_text(edition: &str, game_sha256: &str, mods: &[InstalledMod]) -> Result<String> {
    if !EDITIONS.contains(&edition) {
        return Err(Error::Unsupported(format!("the mod loader does not know the edition {edition:?}")));
    }
    if !is_sha256(game_sha256) || mods.iter().any(|m| !is_sha256(&m.sha256)) {
        return Err(Error::Format("a hash for the mod loader's record is not a SHA-256".into()));
    }
    if let Some(m) = mods.iter().find(|m| !is_mod_name(&m.name)) {
        return Err(Error::Format(format!("{:?} is not a mod's name", m.name)));
    }
    let mut out = String::from(
        "# Written by MissionForce: CyberStorm Revival each time it builds the game.\r\n\
         # The mod loader checks the game against it. Do not edit: use Revival's Settings.\r\n",
    );
    out.push_str(&format!("loader = {LOADER_VERSION}\r\nedition = {edition}\r\ngame_sha256 = {}\r\n", game_sha256.to_ascii_lowercase()));
    for m in mods {
        out.push_str(&format!("mod = {} {}\r\n", m.name, m.sha256.to_ascii_lowercase()));
    }
    Ok(out)
}

/// The mod names in a record's text, in order; lines that are not a well-formed `mod` line are
/// skipped (Uninstall reads this, and must never be led to a file by a damaged record: a name
/// that is not plain is not returned).
pub fn record_mods(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("mod"))
        .filter_map(|l| l.trim_start().strip_prefix('='))
        .filter_map(|l| l.split_whitespace().next().map(str::to_string))
        .filter(|n| is_mod_name(n))
        .collect()
}

/// The mod layer's files in the game folder, as paths relative to it with `\`: the loader, the
/// settings file, the log, the record, and the DLL of each mod the record (its text, when the
/// file exists) names. Uninstall deletes exactly these; any other file in `mods\` is the
/// player's and is kept.
pub fn game_outputs(record: Option<&str>) -> Vec<String> {
    let mut out = vec![LOADER_DLL.to_string(), SETTINGS_FILE.to_string(), LOG_FILE.to_string(), format!("{MODS_DIR}\\{RECORD_FILE}")];
    for name in record.map(record_mods).unwrap_or_default() {
        out.push(format!("{MODS_DIR}\\{name}.dll"));
    }
    out
}

/// Change one value in the text of the mods' settings file and keep every other byte: the
/// player's comments, spacing, order, unknown sections and line ends. `value` is written as
/// given, so the caller passes `true`, `false` or a quoted word such as `"smooth"`.
///
/// - The key exists in `[section]`: only its value is replaced (a comment after it is kept).
/// - The section exists without the key: the key is added as the section's last line.
/// - No such section: the section and the key are added at the end of the file.
///
/// Refuses a section or key that is not a plain name and a value that could break the line,
/// so a caller's mistake cannot damage the file.
pub fn set_setting(text: &str, section: &str, key: &str, value: &str) -> Result<String> {
    if !is_mod_name(section) || !is_mod_name(key) {
        return Err(Error::Format(format!("{section:?} or {key:?} is not a plain settings name")));
    }
    let ok_value = matches!(value, "true" | "false")
        || (value.len() >= 2
            && value.starts_with('"')
            && value.ends_with('"')
            && value[1..value.len() - 1].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b' '));
    if !ok_value {
        return Err(Error::Format(format!("{value:?} is not true, false or a quoted word")));
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    // Split into lines that keep their own line end, so rejoining gives back the same bytes.
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let header = |l: &str| -> Option<String> {
        let t = l.trim();
        let t = t.split('#').next().unwrap_or("").trim();
        t.strip_prefix('[').and_then(|r| r.strip_suffix(']')).map(|n| n.trim().to_string())
    };
    let start = lines.iter().position(|l| header(l).as_deref() == Some(section));
    let Some(start) = start else {
        // A new section at the end, after a blank line.
        let mut out = text.to_string();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(eol);
        }
        if !out.is_empty() {
            out.push_str(eol);
        }
        out.push_str(&format!("[{section}]{eol}{key} = {value}{eol}"));
        return Ok(out);
    };
    let end = lines.iter().enumerate().skip(start + 1).find(|(_, l)| header(l).is_some()).map(|(i, _)| i).unwrap_or(lines.len());
    for line in lines.iter_mut().take(end).skip(start + 1) {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix(key) else { continue };
        let Some(after_eq) = rest.trim_start().strip_prefix('=') else { continue };
        // Keep the indent, the spacing round "=", a comment after the value and the line end.
        let indent = &line[..line.len() - trimmed.len()];
        let body = after_eq.trim_end_matches(['\r', '\n']);
        let line_end = &after_eq[body.len()..];
        let comment = match comment_start(body) {
            Some(i) => format!(" {}", body[i..].trim_end()),
            None => String::new(),
        };
        *line = format!("{indent}{key} = {value}{comment}{line_end}");
        return Ok(lines.concat());
    }
    // The key is new: after the section's last line that is not blank.
    let mut at = end;
    while at > start + 1 && lines[at - 1].trim().is_empty() {
        at -= 1;
    }
    if !lines[at - 1].ends_with('\n') {
        lines[at - 1].push_str(eol);
    }
    lines.insert(at, format!("{key} = {value}{eol}"));
    Ok(lines.concat())
}

/// Where a `#` comment starts in the value part of a line, outside any quoted text.
fn comment_start(body: &str) -> Option<usize> {
    let mut quoted = false;
    for (i, c) in body.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return Some(i),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const H1: &str = "0599c17267f6c93179dbc7cbb56e5877129abd7d6cfe9b24a01865a2313add83";
    const H2: &str = "1C0E2D5E1FD82A7D804963E8245F80C164859B8BDDA19C8B359CA584D1C905FA";

    /// The synthetic program of `pe.rs`'s tests, with a 48 KB stack like the game's and an
    /// import directory holding nothing yet.
    fn program() -> Vec<u8> {
        let mut b = crate::pe::tests::synthetic();
        let opt = 0x80 + 24;
        b[opt + 72..opt + 76].copy_from_slice(&0xc000u32.to_le_bytes());
        b[opt + 76..opt + 80].copy_from_slice(&0xc000u32.to_le_bytes());
        b
    }

    #[test]
    fn adds_the_loader_after_the_fit_helper() {
        let mut b = program();
        Pe::add_import(&mut b, "CSFIT.DLL", &["fit_size"]).unwrap();
        assert!(!has_loader(&b).unwrap());
        let before = b.clone();
        add_loader(&mut b).unwrap();
        assert!(has_loader(&b).unwrap());
        assert_eq!(
            Pe::imports(&b).unwrap(),
            vec![("CSFIT.DLL".to_string(), vec!["fit_size".to_string()]), (LOADER_DLL.to_string(), vec![LOADER_EXPORT.to_string()])]
        );
        assert_eq!(Pe::parse(&b).unwrap().sections.last().unwrap().name, SECTION_NAME);
        assert_eq!(Pe::stack_reserve(&b).unwrap(), STACK_RESERVE);
        assert_eq!(Pe::stack_reserve(&before).unwrap(), 0xc000);
        // A second time is refused, and nothing is changed by the refusal.
        let again = b.clone();
        assert!(add_loader(&mut b).is_err());
        assert_eq!(b, again);
        // A second section of the same name is refused too, whatever it would import.
        assert!(Pe::add_import_in(&mut b, SECTION_NAME, "OTHER.DLL", &["x"]).is_err());
        // An import with no DLL name or no function is refused before anything is written.
        assert!(Pe::add_import_in(&mut b, ".lncx", "", &["x"]).is_err());
        assert!(Pe::add_import_in(&mut b, ".lncx", "OTHER.DLL", &[]).is_err());
        assert_eq!(b, again);
    }

    #[test]
    fn the_record_is_what_the_loader_reads() {
        let mods = [InstalledMod { name: "direct_exit".into(), sha256: H2.into() }];
        let text = record_text("gog-1.1-en", H1, &mods).unwrap();
        let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(lines, ["loader = 2", "edition = gog-1.1-en", &format!("game_sha256 = {H1}"), &format!("mod = direct_exit {}", H2.to_ascii_lowercase())]);
        assert!(text.ends_with("\r\n"));
        assert_eq!(record_mods(&text), ["direct_exit"]);
        assert_eq!(record_text("1.00a-en", H1, &[]).unwrap().lines().filter(|l| l.starts_with("mod")).count(), 0);
    }

    #[test]
    fn a_wrong_record_is_never_written() {
        assert!(record_text("1.00b-fr", H1, &[]).is_err(), "an edition the loader does not know");
        assert!(record_text("gog-1.1-en", "abc", &[]).is_err(), "not a hash");
        for bad in ["", "Direct", "..", "a\\b", "a/b", "a.dll", "a b"] {
            let m = [InstalledMod { name: bad.into(), sha256: H2.into() }];
            assert!(record_text("gog-1.1-en", H1, &m).is_err(), "{bad:?}");
        }
        let m = [InstalledMod { name: "ok".into(), sha256: "12".into() }];
        assert!(record_text("gog-1.1-en", H1, &m).is_err(), "a mod's hash that is not one");
    }

    #[test]
    fn uninstall_takes_only_the_layers_files() {
        assert_eq!(game_outputs(None), ["injector.dll", "settings.toml", "mods.log", "mods\\revival.txt"]);
        let text = format!("loader = 2\r\nmod = direct_exit {H1}\r\nmod = ..\\..\\CSTORM {H1}\r\nmod=fit_zoom {H1}\r\nmodern = 1\r\n");
        assert_eq!(
            game_outputs(Some(&text)),
            ["injector.dll", "settings.toml", "mods.log", "mods\\revival.txt", "mods\\direct_exit.dll", "mods\\fit_zoom.dll"],
            "a name with a path in it is never followed"
        );
    }

    #[test]
    fn set_setting_changes_one_value_and_keeps_the_rest() {
        let text = "# Settings for the mods.\r\n\r\n# Exit at once.\r\n[direct_exit]\r\nenabled = true\r\n\r\n# Fit.\r\n[fit_zoom]\r\nenabled = true\r\n\r\n# How it looks.\r\n# Choose from: \"sharp\", \"smooth\"\r\nlook = \"sharp\"   # my choice\r\n\r\n[my_own_section]\r\nx = 1\r\n";
        let out = set_setting(text, "fit_zoom", "look", "\"smooth\"").unwrap();
        assert_eq!(out, text.replace("look = \"sharp\"   # my choice", "look = \"smooth\" # my choice"));
        let out = set_setting(text, "direct_exit", "enabled", "false").unwrap();
        assert_eq!(out, text.replacen("enabled = true", "enabled = false", 1));
        // The same key in a later section is not the one changed.
        assert!(out.contains("[fit_zoom]\r\nenabled = true"));
        // Setting a value to what it already is changes nothing.
        assert_eq!(set_setting(text, "fit_zoom", "enabled", "true").unwrap(), text);
    }

    #[test]
    fn set_setting_adds_what_is_missing() {
        let text = "[direct_exit]\nenabled = true\n\n[other]\nx = 1\n";
        // A new key goes at the end of its section, before the blank line.
        assert_eq!(set_setting(text, "direct_exit", "speed", "\"fast\"").unwrap(), "[direct_exit]\nenabled = true\nspeed = \"fast\"\n\n[other]\nx = 1\n");
        // A new section goes at the end.
        assert_eq!(set_setting(text, "fit_zoom", "enabled", "false").unwrap(), format!("{text}\n[fit_zoom]\nenabled = false\n"));
        // An empty file, and a file with no line end on its last line.
        assert_eq!(set_setting("", "a", "enabled", "true").unwrap(), "[a]\nenabled = true\n");
        assert_eq!(set_setting("[a]\nenabled = true", "a", "b", "false").unwrap(), "[a]\nenabled = true\nb = false\n");
        // A new section after a last line with no line end: the line is ended first.
        assert_eq!(set_setting("[a]\nenabled = true", "b", "enabled", "false").unwrap(), "[a]\nenabled = true\n\n[b]\nenabled = false\n");
        // A key whose name only starts the same is not mistaken for it.
        assert_eq!(set_setting("[a]\nenabled_more = true\n", "a", "enabled", "false").unwrap(), "[a]\nenabled_more = true\nenabled = false\n");
    }

    #[test]
    fn a_description_is_read() {
        // The shape the describe tool prints for a mod with no settings of its own.
        let d = Description::parse("name = \"quick_quit\"\nabout = \"Leaves at once.\"\n").unwrap();
        assert_eq!(d.name, "quick_quit");
        assert_eq!(d.about, "Leaves at once.");
        assert!(d.settings.is_empty());
        let text = "name = \"fit_zoom\"\nabout = \"Fits the picture.\"\n\n[[setting]]\nname = \"look\"\nhelp = \"How it looks.\\nSmooth blurs a little.\"\nchoices = [\"sharp\", \"smooth\"]\ndefault = \"smooth\"\n\n[[setting]]\nname = \"wide_battles\"\nhelp = \"More map.\"\nchoices = [\"false\", \"true\"]\ndefault = \"false\"\n";
        let d = Description::parse(text).unwrap();
        assert_eq!(d.settings.len(), 2);
        assert_eq!(d.settings[0].help, "How it looks.\nSmooth blurs a little.");
        assert_eq!(d.settings[0].choices, ["sharp", "smooth"]);
        assert!(!d.settings[0].is_yes_or_no() && d.settings[1].is_yes_or_no());
        // What it writes is what set_setting accepts.
        assert_eq!(d.settings[0].written("smooth"), "\"smooth\"");
        assert_eq!(d.settings[1].written("true"), "true");
        let file = set_setting("", &d.name, &d.settings[0].name, &d.settings[0].written("sharp")).unwrap();
        assert_eq!(file, "[fit_zoom]\nlook = \"sharp\"\n");
    }

    #[test]
    fn a_wrong_description_is_refused() {
        let base = "name = \"m\"\nabout = \"Does a thing.\"\n";
        let setting = |name: &str, choices: &str, default: &str| format!("{base}[[setting]]\nname = \"{name}\"\nhelp = \"h\"\nchoices = {choices}\ndefault = \"{default}\"\n");
        let cases = [
            ("not toml", "name = ".to_string()),
            ("a path as the name", "name = \"..\\\\x\"\nabout = \"a\"\n".to_string()),
            ("no about", "name = \"m\"\n".to_string()),
            ("an empty about", "name = \"m\"\nabout = \" \"\n".to_string()),
            ("two lines of about", "name = \"m\"\nabout = \"a\\nb\"\n".to_string()),
            ("a field nobody reads", format!("{base}colour = \"red\"\n")),
            ("enabled is every mod's own", setting("enabled", "[\"false\", \"true\"]", "true")),
            ("a name that is not plain", setting("Look", "[\"a\"]", "a")),
            ("no choices", setting("look", "[]", "a")),
            ("a choice that could break the file", setting("look", "[\"a\\\"b\"]", "a\"b")),
            ("a choice twice", setting("look", "[\"a\", \"a\"]", "a")),
            ("a default not among the choices", setting("look", "[\"a\", \"b\"]", "c")),
            ("a setting twice", format!("{}[[setting]]\nname = \"look\"\nhelp = \"h\"\nchoices = [\"a\"]\ndefault = \"a\"\n", setting("look", "[\"a\"]", "a"))),
        ];
        for (why, text) in cases {
            assert!(Description::parse(&text).is_err(), "{why}: {text}");
        }
        // The control: the same shape, right, is read.
        assert!(Description::parse(&setting("look", "[\"a\", \"b\"]", "b")).is_ok());
        // At most MAX_SETTINGS settings (the Mods tab's pane has room for that many per mod).
        let many = |n: usize| (0..n).fold(base.to_string(), |t, k| format!("{t}[[setting]]\nname = \"s{k}\"\nhelp = \"h\"\nchoices = [\"a\"]\ndefault = \"a\"\n"));
        assert!(Description::parse(&many(MAX_SETTINGS)).is_ok());
        assert!(Description::parse(&many(MAX_SETTINGS + 1)).is_err(), "one setting too many");
    }

    /// A description for the tab's tests: `name` in `group` (None: Other), for `editions`
    /// (None: all), with `settings` as "name|help|choice,choice|default".
    fn desc(name: &str, group: Option<&str>, editions: Option<&[&str]>, settings: &[&str]) -> Description {
        let mut t = format!("name = \"{name}\"\nabout = \"About {name}.\"\n");
        if let Some(g) = group {
            t += &format!("group = \"{g}\"\n");
        }
        if let Some(e) = editions {
            t += &format!("editions = [{}]\n", e.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(", "));
        }
        for s in settings {
            let f: Vec<&str> = s.split('|').collect();
            let choices: Vec<String> = f[2].split(',').map(|c| format!("\"{c}\"")).collect();
            t += &format!("[[setting]]\nname = \"{}\"\nhelp = \"{}\"\nchoices = [{}]\ndefault = \"{}\"\n", f[0], f[1], choices.join(", "), f[3]);
        }
        Description::parse(&t).unwrap()
    }

    #[test]
    fn the_tabs_fields_are_read_with_their_defaults() {
        let d = Description::parse("name = \"m\"\nabout = \"Does a thing.\"\n").unwrap();
        assert_eq!((d.title(), d.group(), d.note()), ("m", "Other", "Does a thing."));
        assert!(EDITIONS.iter().all(|e| d.is_for(e)), "no editions line: every edition");
        let d = Description::parse("name = \"m\"\nabout = \"a\"\ntitle = \"Exit at once\"\ngroup = \"Time savers\"\nnote = \"ON: x. OFF: y.\"\neditions = [\"gog-1.1-en\", \"1.10a-en\"]\n").unwrap();
        assert_eq!((d.title(), d.group(), d.note()), ("Exit at once", "Time savers", "ON: x. OFF: y."));
        assert!(d.is_for("gog-1.1-en") && d.is_for("1.10a-en") && !d.is_for("1.00a-en"));
        let base = "name = \"m\"\nabout = \"a\"\n";
        for (why, extra) in [
            ("a group that is not one of the four", "group = \"Fun\"\n"),
            ("Other is not written, it is the absence of a group", "group = \"Other\"\n"),
            ("an edition the record does not name", "editions = [\"gog\"]\n"),
            ("no edition at all", "editions = []\n"),
            ("an edition twice", "editions = [\"1.00a-en\", \"1.00a-en\"]\n"),
            ("a title of two lines", "title = \"a\\nb\"\n"),
            ("an empty note", "note = \" \"\n"),
        ] {
            assert!(Description::parse(&format!("{base}{extra}")).is_err(), "{why}");
        }
        let no_help = format!("{base}[[setting]]\nname = \"k\"\nhelp = \"\"\nchoices = [\"a\"]\ndefault = \"a\"\n");
        assert!(Description::parse(&no_help).is_err(), "a setting needs help, its label");
    }

    #[test]
    fn the_tab_reads_values_as_the_loader_does() {
        let mods = vec![
            desc("b_off", None, None, &[]),
            desc("a_look", None, None, &["look|Look:|sharp,smooth|sharp", "wide|Wide|false,true|false", "odd|Odd|x,y|y"]),
            desc("c_string_false", None, None, &[]),
            desc("d_missing", None, None, &[]),
        ];
        let file = "[b_off]\nenabled = false\n[a_look]\nlook = \" Smooth \"\nwide = true\nodd = 3\n[c_string_false]\nenabled = \"false\"\n";
        let t = ModsTab::load(mods, "gog-1.1-en", Some(file.as_bytes()));
        assert!(!t.broken);
        assert_eq!(t.mods.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["a_look", "b_off", "c_string_false", "d_missing"], "name order");
        assert_eq!(t.saved[0], ModValues { on: true, settings: vec![1, 1, 1] }, "a word in any case and spacing, a tick, and a wrong value at its default");
        assert!(!t.saved[1].on, "enabled = false is off");
        // The loader's side of this file is its own test, values_are_read_as_the_mods_tab_reads_them
        // (vendor/cs-merger/injector/src/config.rs, run by tools/modlayer-unit-test.sh).
        assert!(!t.saved[2].on, "a quoted \"false\" is off too: the loader loads that mod, then leaves it off");
        assert!(t.saved[3].on, "no section: the loader's default, on");
        assert_eq!(t.now, t.saved);
        assert_eq!(t.changed_count(), 0);
        // No file at all: every default.
        let t = ModsTab::load(vec![desc("m", None, None, &["k|K|a,b|b"])], "gog-1.1-en", None);
        assert_eq!(t.saved, [ModValues { on: true, settings: vec![1] }]);
        assert!(!t.broken);
    }

    #[test]
    fn the_group_list_counts_what_is_on() {
        let mods = vec![
            desc("q1", Some("Quality of life"), None, &[]),
            desc("t1", Some("Time savers"), None, &[]),
            desc("t2", Some("Time savers"), Some(&["1.00a-en"]), &[]),
            desc("b1", Some("Balance"), None, &[]),
            desc("o1", None, None, &[]),
        ];
        let file = "[q1]\nenabled = false\n";
        let t = ModsTab::load(mods.clone(), "gog-1.1-en", Some(file.as_bytes()));
        let rows: Vec<(String, usize, usize)> = t.groups();
        let want = [("All mods", 3, 5), ("Balance", 1, 1), ("Quality of life", 0, 1), ("Time savers", 1, 2), ("Other", 1, 1)];
        assert_eq!(rows, want.map(|(n, a, b)| (n.to_string(), a, b)), "a mod not for the game is counted in all, never in on");
        assert!(!t.ticked(t.mods.iter().position(|d| d.name == "t2").unwrap()), "shown unticked");
        assert_eq!(t.mods_of("Time savers").iter().map(|&i| t.mods[i].name.as_str()).collect::<Vec<_>>(), ["t1", "t2"]);
        assert_eq!(t.mods_of("All mods").len(), 5);
        assert_eq!(t.status(), "5 mods. 3 on.");
        // One group only: no All mods line.
        let one = ModsTab::load(vec![mods[1].clone()], "gog-1.1-en", None);
        assert_eq!(one.groups(), [("Time savers".to_string(), 1, 1)]);
        assert_eq!(one.status(), "1 mod. 1 on.");
    }

    #[test]
    fn save_writes_only_what_changed() {
        let mods = vec![
            desc("a_look", Some("Tweaks"), None, &["look|Look:|sharp,smooth|sharp", "wide|Wide|false,true|false"]),
            desc("b_exit", Some("Time savers"), None, &[]),
            desc("c_disc", Some("Balance"), Some(&["1.00a-en"]), &[]),
        ];
        let file = "# The player's own comment.\r\n[b_exit]\r\nenabled = true # mine\r\n\r\n[other]\r\nx = 1\r\n";
        let mut t = ModsTab::load(mods, "gog-1.1-en", Some(file.as_bytes()));
        assert!(t.edits().is_empty());
        assert_eq!(t.apply(file).unwrap(), file, "nothing changed: not a byte written");
        // Ticking a box off and on again is no change.
        t.now[1].on = false;
        t.now[1].on = true;
        assert_eq!(t.changed_count(), 0);
        // Two real changes and one to a mod not for this game.
        t.now[1].on = false;
        t.now[0].settings[0] = 1;
        t.now[2].on = false;
        t.now[2].settings = vec![];
        assert_eq!(
            t.edits(),
            [("a_look".into(), "look".into(), "\"smooth\"".into()), ("b_exit".into(), "enabled".into(), "false".into())]
        );
        assert_eq!(t.status(), "3 mods. 1 on. 2 changed since the last Save.");
        let out = t.apply(file).unwrap();
        assert_eq!(out, "# The player's own comment.\r\n[b_exit]\r\nenabled = false # mine\r\n\r\n[other]\r\nx = 1\r\n\r\n[a_look]\r\nlook = \"smooth\"\r\n");
        assert!(!out.contains("c_disc"), "nothing for a mod that is not for the game");
        // What was written reads back as what was chosen.
        let again = ModsTab::load(t.mods.clone(), "gog-1.1-en", Some(out.as_bytes()));
        assert_eq!(again.saved[..2], t.now[..2]);
        // Use recommended settings puts back the defaults, so nothing differs from a file that has them.
        t.recommend();
        assert_eq!(t.now[0], ModValues { on: true, settings: vec![0, 0] });
        assert!(t.now[1].on);
        assert_eq!(t.edits(), [] as [(String, String, String); 0], "the file already holds the defaults (b_exit on, a_look missing)");
        assert!(!t.now[2].on, "a mod not for the game is left as it was");
    }

    #[test]
    fn a_broken_file_is_never_written() {
        let mods = vec![desc("a", None, None, &["look|Look:|sharp,smooth|smooth"]), desc("z", None, Some(&["1.00a-en"]), &[])];
        for bad in [&b"[a\nenabled = tru"[..], &b"[a]\nenabled = \xff\n"[..]] {
            let mut t = ModsTab::load(mods.clone(), "gog-1.1-en", Some(bad));
            assert!(t.broken, "{bad:?}");
            assert_eq!(t.saved[0], ModValues { on: true, settings: vec![1] }, "the loader's defaults while broken");
            t.now[0].on = false;
            t.recommend();
            assert!(t.edits().is_empty() && t.changed_count() == 0, "nothing to write");
        }
        // Use recommended settings on a broken file: a fresh file that reads back whole, with the defaults, and only
        // the mods for the game.
        let t = ModsTab::load(mods.clone(), "gog-1.1-en", Some(b"oops"));
        let fresh = t.fresh_file().unwrap();
        assert!(fresh.contains("[a]\r\nenabled = true\r\nlook = \"smooth\"\r\n") && !fresh.contains("[z]"), "{fresh}");
        let back = ModsTab::load(mods, "gog-1.1-en", Some(fresh.as_bytes()));
        assert!(!back.broken);
        assert_eq!(back.saved[0], ModValues { on: true, settings: vec![1] });
        // The control: a good file is not broken.
        assert!(!ModsTab::load(vec![], "gog-1.1-en", Some(b"[a]\nenabled = true\n")).broken);
    }

    #[test]
    fn the_fixture_is_the_mockups_shape() {
        // Only a fixture build lists any.
        assert_eq!(FIXTURE.is_empty(), !cfg!(mods_fixture));
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/mods-tab");
        // The made-up mods stay out of the public copy until the mod layer itself is public, so
        // there this test has nothing to read: it says so and passes.
        if !std::path::Path::new(dir).is_dir() {
            eprintln!("skipped: {dir} is not in this copy of the source");
            return;
        }
        let mut mods = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let text = std::fs::read_to_string(e.path()).unwrap();
            let d = Description::parse(&text).unwrap_or_else(|err| panic!("{}: {err}", e.path().display()));
            assert_eq!(e.file_name().to_string_lossy(), format!("{}.toml", d.name), "file named after its mod");
            mods.push(d);
        }
        assert!((12..=16).contains(&mods.len()), "about 14 mods: {}", mods.len());
        for g in &GROUPS[..4] {
            assert!(mods.iter().any(|d| d.group() == *g), "a mod in {g}");
        }
        assert!(mods.iter().all(|d| d.title.is_some() && d.note.is_some()));
        assert!(mods.iter().any(|d| d.settings.iter().any(|s| !s.is_yes_or_no())), "a list setting");
        assert!(mods.iter().any(|d| d.settings.iter().any(SettingDescription::is_yes_or_no)), "a tick-box setting");
        assert!(mods.iter().any(|d| !d.is_for("gog-1.1-en")), "a mod not for GOG 1.1");
    }

    #[test]
    fn set_setting_refuses_what_could_damage_the_file() {
        for (s, k, v) in [("a b", "k", "true"), ("a", "k]", "true"), ("a", "k", "maybe"), ("a", "k", "\"x\"\n[b]"), ("a", "k", "\"un\"closed\""), ("", "k", "true")] {
            assert!(set_setting("", s, k, v).is_err(), "{s:?} {k:?} {v:?}");
        }
    }
}

/// The arithmetic of the Mods tab's scrolling pane (`ui/mods_pane.rs`), kept here so it is tested
/// on any host: every scroll lands on a whole mod, so the pane's top never shows a line cut in
/// half. All values are pixels of the pane's content, from its top.
pub mod pane_scroll {
    /// The positions the pane may scroll to, and its content's height for the scroll bar, for content
    /// `height` pixels tall in a pane `page` pixels tall. `blocks` are the tops of the mods, in order;
    /// `rows` the tops of every line of controls (a tick box, a note, a list setting). A position is a
    /// mod's top, so the pane's top never cuts a line; inside a mod taller than the pane its rows
    /// count too, so every line can still be reached. The last position is the first one that shows
    /// the content's end; when that leaves less than a pane below it, the content is lengthened with
    /// blank space (the returned height) so the scroll bar can reach it.
    pub fn stops(blocks: &[i32], rows: &[i32], height: i32, page: i32) -> (Vec<i32>, i32) {
        if height <= page || page <= 0 {
            return (vec![0], height);
        }
        let mut st: Vec<i32> = vec![0];
        for (k, &top) in blocks.iter().enumerate() {
            st.push(top);
            let end = blocks.get(k + 1).copied().unwrap_or(height);
            if end - top > page {
                st.extend(rows.iter().copied().filter(|&r| r > top && r < end));
            }
        }
        st.sort_unstable();
        st.dedup();
        let need = height - page;
        let last = st.iter().copied().find(|&s| s >= need).unwrap_or(need);
        st.retain(|&s| s < last);
        st.push(last);
        (st, height.max(last + page))
    }

    /// The position one step from `pos` in direction `dir` (positive: down): the next or the previous
    /// of `stops`, staying at the end when there is none.
    pub fn step(stops: &[i32], pos: i32, dir: i32) -> i32 {
        if dir > 0 {
            stops.iter().copied().find(|&s| s > pos).unwrap_or_else(|| stops.last().copied().unwrap_or(0))
        } else {
            stops.iter().rev().copied().find(|&s| s < pos).unwrap_or(0)
        }
    }

    /// The position a page from `pos` in direction `dir`: the farthest of `stops` within a pane
    /// `page` pixels tall, so nothing is skipped, or one step when no stop is that near.
    pub fn page_step(stops: &[i32], pos: i32, page: i32, dir: i32) -> i32 {
        let within = if dir > 0 {
            stops.iter().rev().copied().find(|&s| s > pos && s <= pos + page)
        } else {
            stops.iter().copied().find(|&s| s < pos && s >= pos - page)
        };
        within.unwrap_or_else(|| step(stops, pos, dir))
    }

    /// The one of `stops` nearest `to` (the scroll bar's thumb dragged there).
    pub fn nearest(stops: &[i32], to: i32) -> i32 {
        stops.iter().copied().min_by_key(|&s| (s - to).abs()).unwrap_or(0)
    }

    /// The rows to bring into view for a control from `top` to `bottom`: the whole mod it belongs
    /// to (from its top to the next mod's, or `height` for the last), when that fits a pane `page`
    /// tall, so a focused tick box comes with its note and settings; otherwise just the control.
    pub fn whole_mod(blocks: &[i32], height: i32, page: i32, top: i32, bottom: i32) -> (i32, i32) {
        let k = blocks.iter().rposition(|&b| b <= top);
        let Some(k) = k else { return (top, bottom) };
        let end = blocks.get(k + 1).copied().unwrap_or(height);
        if end - blocks[k] <= page { (blocks[k].min(top), end.max(bottom)) } else { (top, bottom) }
    }

    /// The position that brings a control from content row `top` to `bottom` into a pane `page` tall
    /// now at `pos`, or `None` when it is in view: the nearest of `stops` that shows it whole, or, for
    /// one too tall for that, its top.
    pub fn into_view_pos(stops: &[i32], pos: i32, page: i32, top: i32, bottom: i32) -> Option<i32> {
        let at_or_above = |y: i32| stops.iter().rev().copied().find(|&s| s <= y).unwrap_or(0);
        if top < pos {
            Some(at_or_above(top))
        } else if bottom > pos + page {
            Some(stops.iter().copied().find(|&s| s >= bottom - page && s <= top).unwrap_or_else(|| at_or_above(top)))
        } else {
            None
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Scrolling lands on whole mods: every stop is a mod's top (or a line inside a mod taller
        /// than the pane), the last stop shows the end, and the content is lengthened when the last
        /// mod could not otherwise reach the pane's top.
        #[test]
        fn scrolling_lands_on_whole_mods() {
            // Four mods of 80 px, lines every 20 px, in a pane 150 px tall.
            let blocks = [0, 80, 160, 240];
            let rows: Vec<i32> = (0..16).map(|k| k * 20).collect();
            let (st, extent) = stops(&blocks, &rows, 320, 150);
            assert_eq!(st, [0, 80, 160, 240]);
            assert_eq!(extent, 390, "blank space so the last mod reaches the top");
            assert_eq!(step(&st, 0, 1), 80);
            assert_eq!(step(&st, 80, -1), 0);
            assert_eq!(step(&st, 240, 1), 240);
            assert_eq!(page_step(&st, 0, 150, 1), 80, "a page never skips a mod");
            assert_eq!(page_step(&st, 240, 150, -1), 160);
            assert_eq!(nearest(&st, 130), 160);
            // A focused control at 250..270 from the top: the first mod's top that shows it whole.
            assert_eq!(into_view_pos(&st, 0, 150, 250, 270), Some(160));
            assert_eq!(into_view_pos(&st, 160, 150, 170, 190), None, "already in view");
            assert_eq!(into_view_pos(&st, 160, 150, 90, 110), Some(80));
            // Focus on a mod's tick box shows the whole mod when it fits.
            assert_eq!(whole_mod(&blocks, 320, 150, 240, 260), (240, 320));
            assert_eq!(whole_mod(&blocks, 320, 150, 100, 120), (80, 160));
            assert_eq!(whole_mod(&[0, 200], 240, 150, 40, 60), (40, 60), "a mod taller than the pane: the control alone");
            // Content that fits needs no scrolling at all.
            assert_eq!(stops(&blocks[..1], &rows[..4], 80, 150), (vec![0], 80));
            // A mod taller than the pane: its own lines become stops, so nothing is out of reach.
            let (st, extent) = stops(&[0, 200], &[0, 40, 80, 120, 160, 200, 220], 240, 150);
            assert_eq!(st, [0, 40, 80, 120], "120 already shows the end");
            assert_eq!(extent, 270);
            // Ending exactly on a stop needs no blank space.
            let (st, extent) = stops(&[0, 80, 170], &[0, 80, 170], 250, 170);
            assert_eq!((st, extent), (vec![0, 80], 250));
        }
    }
}
