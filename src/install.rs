//! The install pipeline and the game launch.
//!
//! [`run`] takes a [`Plan`] (where the disc files are, where to install, the player's
//! choices) through twelve steps, each returning a [`StepReport`] with the hashes of what it
//! read and wrote:
//!
//! 1. **Source**: a disc drive or a folder holding the disc's files (`CSTORM\CSTORM.exe`, and
//!    `ver.txt` when the disc has one; the Extra CD has none).
//! 2. **Pristine copy** to `<dest>\pristine\`, every file hashed into `manifest.sha256`. Never
//!    modified afterwards.
//! 3. **Sierra's 1.1 update**, only when the player ticked it: the update file is fetched
//!    (`fetch.rs`) and applied in memory (`update.rs`) into a second untouched layer,
//!    `pristine\update-1.10\`, with its own manifest. A failure leaves the 1.00 game and the
//!    install carries on. With the box off, a layer from an earlier install is taken away.
//! 4. **Identify the edition** from the effective `CSTORM.exe` and `CWARSDLL.DLL` (the update
//!    layer's when it exists) ([`editions::identify`]).
//! 5. **Game folder** `<dest>\game\` rebuilt from `pristine\CSTORM\` with the update layer on
//!    top, keeping every file the game or the launcher wrote there (saved games, `CSTORM.SET`,
//!    the ripped music); then the nine Cybrid picture sets in `CYBDATA1.RBX` fitted to the
//!    80 x 80 cell of the battle's bottom bar (the Cybrid ring pictures).
//! 6. **DLL fix** (the save and load crashes: patch D1, and D2 for pressing Save or Open).
//! 7. **Audio fix**: the three sound archives' ADPCM sounds decoded to PCM, checked against the
//!    sizes the community fix produces.
//! 8. **Executable**: rebuilt from the pristine copy with the edition's table (P1, P3
//!    optional, P5 music, ...) and the picture-fit cave P4, with `CSFIT.DLL` written beside it.
//! 9. **Music**: the CD's audio tracks ripped to `Music\TrackNN.ogg`, plus `WINMX.DLL` and
//!    `WINMX.ini` (ogg-winmm).
//! 10. **Settings file** `CSTORM.SET`.
//! 11. **Help files** (`MANUAL\`).
//! 12. **Record** the install in `%LOCALAPPDATA%\CyberStormRevival\install.toml` and in `<dest>\install.log`, and save
//!     `launcher.toml`.
//!
//! [`rebuild_game`] runs steps 5 to 11 again from the pristine copy whenever the settings
//! change, so the game folder is always "pristine plus the patch table". [`launch`] starts the
//! game and measures its window.
//!
//! Everything except the disc reads, the Vorbis encoder and the launch is plain
//! Rust and file I/O, so the pipeline runs on a Linux host against an extracted copy of the disc
//! (`tests/install_pure.rs`). The Windows-only parts are behind `#[cfg(windows)]`.

use crate::cstorm_set::{self, CstormSet};
use crate::editions::{self, Edition};
use crate::error::{Error, Result};
use crate::logging::{self, Logger};
use crate::patch::{self, Patch};
use crate::pe::Pe;
use crate::settings::{Music, Settings};
use crate::{cave, fetch, modlayer, picture, rbx, update, wax};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The step names, in order, as the Install screen shows them.
pub const STEP_NAMES: [&str; 12] = [
    "Find the game files",
    "Copy the disc",
    "Sierra's 1.1 update",
    "Identify the edition",
    "Make the game folder",
    "Fix saving and loading",
    "Fix the sound",
    "Fix the game program",
    "Music",
    "Game settings",
    "Help files",
    "Record the install",
];

/// The install record's file name, in %LOCALAPPDATA%\CyberStormRevival (see [`record_path`]).
pub const RECORD_FILE: &str = "install.toml";
/// This launcher's version, recorded in the install record and the logs.
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Window class of the game's main window (`docs/investigation/leg2-engine.md`), used to measure its client size.
pub const GAME_WINDOW_CLASS: &str = "CYBRID_GAMEWIND";
/// The folder offered when the default destination is refused.
pub const SUGGESTED_DESTINATION: &str = r"C:\Games\CyberStorm";
/// Folder name of the untouched disc copy inside the install folder.
pub const PRISTINE: &str = "pristine";
/// Folder name of the working game inside the install folder.
pub const GAME: &str = "game";
/// The pristine copy's hash list, inside `pristine\` (and inside the update layer).
pub const MANIFEST: &str = "manifest.sha256";
/// The edition Sierra's 1.1 update applies to, and the one it makes.
pub const UPDATE_FROM: &str = "1.00a-en";
/// See [`UPDATE_FROM`].
pub const UPDATE_TO: &str = "1.10a-en";
/// The default answer of the Install screen's "Add Sierra's official 1.1 update?" question for a
/// fresh install (on by default since 2026-11-19). Only that question's
/// default: what an install *has* is still `Settings::official_update`, false when absent.
pub const OFFICIAL_UPDATE_DEFAULT: bool = true;
/// The hashes of the archives Revival rewrote (the three fixed sound archives, and
/// `CYBDATA1.RBX` with the fitted Cybrid pictures), inside the install folder, so a rebuild can
/// keep them instead of making them again.
pub const AUDIO_RECORD: &str = "audio-fix.sha256";
/// The archive holding the Cybrid picture sets Revival fits.
pub const PICTURE_ARCHIVE: &str = "CYBDATA1.RBX";
/// The install log, inside the install folder.
pub const INSTALL_LOG: &str = "install.log";
/// Vorbis quality for the ripped music (libvorbis scale; 0.6 is about 192 kbit/s).
pub const MUSIC_QUALITY: f32 = 0.6;
/// The files outside `CSTORM\` kept in the pristine copy, and whether each is required.
/// The DirectPlay DLLs are kept for possible later multiplayer work and installed nowhere.
pub const PRISTINE_EXTRAS: [(&str, bool); 6] = [
    // Not on every disc: the Extra CD ("play on-line with a friend") has none (issue 4).
    ("ver.txt", false),
    ("ENGLISH/README.WRI", false),
    ("SIERRA.INF", false),
    ("DIRECTX/DPLAY.DLL", false),
    ("DIRECTX/DPSERIAL.DLL", false),
    ("DIRECTX/DPWSOCK.DLL", false),
];
/// ogg-winmm's settings file as published (vendor/ogg-winmm/resource/winmm.ini).
const WINMM_INI: &str = include_str!("../vendor/ogg-winmm/resource/winmm.ini");

/// WINMX.DLL (our 32-bit ogg-winmm build), embedded when `resources/WINMX.DLL` was present at
/// build time: build.rs must then emit `cargo:rustc-cfg=winmx_embedded` (and declare it with
/// `cargo:rustc-check-cfg=cfg(winmx_embedded)`). Without it the DLL is read at run time from
/// beside the launcher executable, and the log says so. The `allow` covers builds made before
/// build.rs declares the cfg; once it does, the lint has nothing to report.
#[allow(unexpected_cfgs)]
mod embedded {
    /// The embedded DLL.
    #[cfg(winmx_embedded)]
    pub const WINMX: Option<&[u8]> = Some(include_bytes!("../resources/WINMX.DLL"));
    /// No DLL was embedded in this build.
    #[cfg(not(winmx_embedded))]
    pub const WINMX: Option<&[u8]> = None;
    /// The embedded fit-zoom helper (resources/CSFIT.DLL, cfg(csfit_embedded)).
    #[cfg(csfit_embedded)]
    pub const CSFIT: Option<&[u8]> = Some(include_bytes!("../resources/CSFIT.DLL"));
    /// No helper was embedded in this build.
    #[cfg(not(csfit_embedded))]
    pub const CSFIT: Option<&[u8]> = None;
    /// The embedded mod loader (resources/injector.dll, cfg(modlayer_embedded)).
    /// Mod-layer builds only: a build without it installs no mod layer.
    #[cfg(modlayer_embedded)]
    pub const MODLAYER: Option<&[u8]> = Some(include_bytes!("../resources/injector.dll"));
    /// See above.
    #[cfg(not(modlayer_embedded))]
    pub const MODLAYER: Option<&[u8]> = None;
    /// The mods embedded with the loader (resources/mods/), as
    /// (description TOML, DLL). build.rs lists them only when the loader is embedded too, so a
    /// build without the mod layer holds no byte of a mod.
    pub const MODS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/modlayer_mods.rs"));
    /// The offline help, cfg(help_embedded): mj.Jernigan's help file, Revival's
    /// help opener, the help file's licence, Revival's note, Microsoft's WebView2 loader and its
    /// licence, in the order of [`super::HELP_FILES`].
    #[cfg(help_embedded)]
    pub const HELP: Option<[&[u8]; 6]> = Some([
        include_bytes!("../resources/help/METALSTO.chm"),
        include_bytes!("../resources/MVIEWER2.EXE"),
        include_bytes!("../resources/help/RBXIT-HELP-LICENSE.txt"),
        include_bytes!("../resources/help/RBXIT-HELP-README.txt"),
        include_bytes!("../resources/WebView2Loader.dll"),
        include_bytes!("../resources/help/WebView2-LICENSE.txt"),
    ]);
    /// No offline help was embedded in this build.
    #[cfg(not(help_embedded))]
    pub const HELP: Option<[&[u8]; 6]> = None;
}
use embedded::CSFIT as CSFIT_EMBEDDED;
use embedded::MODLAYER as MODLAYER_EMBEDDED;
use embedded::MODS as MODS_EMBEDDED;
use embedded::HELP as HELP_EMBEDDED;

/// The bundled manual copy's files ([`crate::helpmap::BUNDLED_FILES`], every file of
/// [`HELP_FILES`]) and their embedded bytes, or none when this build carries no offline help: what
/// the Game manual button copies into Revival's data folder before any install.
pub fn bundled_help() -> Option<Vec<(&'static str, &'static [u8])>> {
    let help = HELP_EMBEDDED?;
    Some(HELP_FILES.iter().zip(help).filter(|(n, _)| crate::helpmap::BUNDLED_FILES.contains(n)).map(|(n, b)| (*n, b)).collect())
}

/// The files step 11 writes into the game's `MANUAL` folder, in the order of the
/// embedded bytes: the help file, the help opener (under the name the game runs), the help file's
/// licence, Revival's note on it, and the WebView2 loader with its licence.
/// The help file's pages are then unpacked into `MANUAL\pages\` ([`crate::helpmap::unpack_pages`]).
pub const HELP_FILES: [&str; 6] = [
    crate::helpmap::CHM_NAME,
    crate::helpmap::OPENER_NAME,
    crate::helpmap::LICENSE_NAME,
    crate::helpmap::README_NAME,
    crate::helpmap::LOADER_NAME,
    crate::helpmap::LOADER_LICENSE_NAME,
];

/// Whether this build of Revival carries the offline help.
pub fn has_offline_help() -> bool {
    HELP_EMBEDDED.is_some()
}

/// Whether `bytes` are a 16-bit Windows program (an `NE` header after the DOS stub): the disc's
/// own help viewer, as opposed to Revival's help opener.
pub fn is_16_bit_program(bytes: &[u8]) -> bool {
    if bytes.len() < 0x40 || !bytes.starts_with(b"MZ") {
        return false;
    }
    let at = u32::from_le_bytes([bytes[0x3c], bytes[0x3d], bytes[0x3e], bytes[0x3f]]) as usize;
    bytes.get(at..at + 2) == Some(b"NE")
}
use embedded::WINMX as WINMX_EMBEDDED;

/// Where the disc's files are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A CD-ROM drive letter holding the disc.
    Drive(char),
    /// A folder holding a copy of the disc (at least `CSTORM\CSTORM.exe`).
    Folder(PathBuf),
}

impl Source {
    /// The folder the disc's files are read from (`X:\` for a drive).
    pub fn root(&self) -> PathBuf {
        match self {
            Source::Drive(l) => PathBuf::from(format!("{}:\\", l.to_ascii_uppercase())),
            Source::Folder(p) => p.clone(),
        }
    }
}

/// Everything [`run`] needs: the source, the destination and the player's choices.
#[derive(Debug, Clone)]
pub struct Plan {
    /// Where the disc's files are.
    pub source: Source,
    /// The install folder (checked by [`check_destination`]).
    pub dest: PathBuf,
    /// Smooth the enlarged picture rather than keep sharp pixels.
    pub smooth: bool,
    /// Fill the screen (CSTORM.SET 0x24).
    pub fullscreen: bool,
    /// Extra screen real-estate (CSTORM.SET 0x18). Default on.
    pub extra_terrain: bool,
    /// Hint text on the menu bar (CSTORM.SET 0x20).
    pub hint_on_menu: bool,
    /// Play the intro movie (CSTORM.SET 0x00).
    pub play_intro: bool,
    /// Keep the game window on top (CSTORM.SET 0x2c). Default off.
    pub stay_on_top: bool,
    /// Ripped tracks or no music.
    pub music: Music,
    /// Music volume 0..=100.
    pub music_volume: u32,
    /// Apply patch P3 (terrain colour cycling). Default on.
    pub colour_cycling_fix: bool,
    /// Apply Sierra's official 1.1 update (step 3). Default off.
    pub official_update: bool,
    /// Cybrids for sale in the Herc Bay (group S). Default off.
    pub cybrids_for_sale: bool,
    /// Cybrid refit (group L). Default off; only with `cybrids_for_sale`.
    pub cybrid_refit: bool,
    /// Which manual the help opens. Default offline; carried into `launcher.toml`.
    pub manual: crate::settings::Manual,
    /// The player's own `CSTORM11.EXE` ("I already have the patch file"), used instead of a download.
    pub update_file: Option<PathBuf>,
    /// Set to true from another thread to stop the install at the next file or step.
    pub cancel: Option<Arc<AtomicBool>>,
}

impl Plan {
    /// A plan with the default choices (sharp pixels, full screen, extra terrain, intro, ripped
    /// music at full volume, colour-cycling fix on, not on top).
    pub fn new(source: Source, dest: PathBuf) -> Plan {
        Plan::from_settings(source, &Settings { install_dir: dest, ..Settings::default() })
    }

    /// A plan for installing into `settings.install_dir` with the choices in `settings`.
    ///
    /// `settings` is taken apart field by field with no `..`, so a field added to [`Settings`]
    /// stops this compiling until it is either carried into the plan (and back out in
    /// [`Plan::to_settings`]) or named here as not carried, with the reason. A reinstall over an
    /// existing install keeps every choice the player made (`plan_round_trips_through_settings`).
    pub fn from_settings(source: Source, settings: &Settings) -> Plan {
        let Settings {
            install_dir,
            // What gets installed decides the edition; the plan does not choose it.
            edition: _,
            // The 0.1.0 picture scale, no longer used: kept only so old launcher.toml files still load.
            scale: _,
            smooth,
            fullscreen,
            extra_terrain,
            hint_on_menu,
            play_intro,
            music,
            music_volume,
            colour_cycling_fix,
            official_update,
            cybrids_for_sale,
            cybrid_refit,
            manual,
            // A record of the last game run, not a choice; a new install has none.
            last_run: _,
        } = settings;
        Plan {
            source,
            dest: install_dir.clone(),
            smooth: *smooth,
            fullscreen: *fullscreen,
            extra_terrain: *extra_terrain,
            hint_on_menu: *hint_on_menu,
            play_intro: *play_intro,
            stay_on_top: false,
            music: *music,
            music_volume: *music_volume,
            colour_cycling_fix: *colour_cycling_fix,
            official_update: *official_update,
            cybrids_for_sale: *cybrids_for_sale,
            cybrid_refit: *cybrid_refit && *cybrids_for_sale,
            manual: *manual,
            update_file: None,
            cancel: None,
        }
    }

    /// The settings record this plan installs, for edition `edition`. `official_update` records
    /// what was installed (the updated edition), not what was asked for.
    pub fn to_settings(&self, edition: &str) -> Settings {
        Settings {
            install_dir: self.dest.clone(),
            edition: edition.to_string(),
            scale: 1,
            smooth: self.smooth,
            fullscreen: self.fullscreen,
            extra_terrain: self.extra_terrain,
            hint_on_menu: self.hint_on_menu,
            play_intro: self.play_intro,
            music: self.music,
            music_volume: self.music_volume,
            colour_cycling_fix: self.colour_cycling_fix,
            official_update: edition == UPDATE_TO,
            cybrids_for_sale: self.cybrids_for_sale,
            cybrid_refit: self.cybrid_refit && self.cybrids_for_sale,
            manual: self.manual,
            last_run: None,
        }
    }
}

/// The choices that shape the game folder (steps 5 to 10), from a [`Plan`] or [`Settings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameOptions {
    /// Smooth the enlarged picture (the cave table's flag).
    pub smooth: bool,
    /// CSTORM.SET 0x24.
    pub fullscreen: bool,
    /// CSTORM.SET 0x18.
    pub extra_terrain: bool,
    /// CSTORM.SET 0x20.
    pub hint_on_menu: bool,
    /// CSTORM.SET 0x00.
    pub play_intro: bool,
    /// CSTORM.SET 0x2c.
    pub stay_on_top: bool,
    /// P5 and the music files when `Tracks`.
    pub music: Music,
    /// CSTORM.SET 0x14 (0 when music is off) and WINMX.ini's CDDAVolume.
    pub music_volume: u32,
    /// P3.
    pub colour_cycling_fix: bool,
    /// Group S: the Cybrid designs in the shop (cave A and the combined table).
    pub cybrids_for_sale: bool,
    /// Group L: cave L in its refit form (only the battery row of a player's Cybrid
    /// stays shut) instead of its locked form. Honoured only with `cybrids_for_sale`.
    pub cybrid_refit: bool,
}

impl From<&Plan> for GameOptions {
    fn from(p: &Plan) -> Self {
        GameOptions {
            smooth: p.smooth,
            fullscreen: p.fullscreen,
            extra_terrain: p.extra_terrain,
            hint_on_menu: p.hint_on_menu,
            play_intro: p.play_intro,
            stay_on_top: p.stay_on_top,
            music: p.music,
            music_volume: p.music_volume.min(100),
            colour_cycling_fix: p.colour_cycling_fix,
            cybrids_for_sale: p.cybrids_for_sale,
            cybrid_refit: p.cybrid_refit && p.cybrids_for_sale,
        }
    }
}

impl From<&Settings> for GameOptions {
    fn from(s: &Settings) -> Self {
        GameOptions {
            smooth: s.smooth,
            fullscreen: s.fullscreen,
            extra_terrain: s.extra_terrain,
            hint_on_menu: s.hint_on_menu,
            play_intro: s.play_intro,
            stay_on_top: false,
            music: s.music,
            music_volume: s.music_volume.min(100),
            colour_cycling_fix: s.colour_cycling_fix,
            cybrids_for_sale: s.cybrids_for_sale,
            cybrid_refit: s.cybrid_refit && s.cybrids_for_sale,
        }
    }
}

/// Progress reported to the Install screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    /// Step number, 1..=12 (see [`STEP_NAMES`]).
    pub step: u8,
    /// Number of steps (12).
    pub steps: u8,
    /// The step's name.
    pub name: &'static str,
    /// What is happening now, in plain words ("CYBDATA4.RBX", "track 3 of 4").
    pub detail: String,
    /// How far through this step, 0.0..=1.0.
    pub fraction: f32,
    /// A message the player should see now while the install carries on (Sierra's update could
    /// not be had); the screen shows it once.
    pub warning: Option<String>,
}

/// What one step read and wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StepReport {
    /// The step's name.
    pub name: String,
    /// (file, SHA-256) of the files the step read or replaced, before it ran.
    pub hashes_before: Vec<(String, String)>,
    /// (file, SHA-256) of the files the step wrote.
    pub hashes_after: Vec<(String, String)>,
    /// Plain-words notes (what was skipped, kept, or not found).
    pub notes: Vec<String>,
}

impl StepReport {
    fn new(name: &str) -> StepReport {
        StepReport { name: name.to_string(), ..StepReport::default() }
    }
}

/// What became of Sierra's 1.1 update in an install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateResult {
    /// The player did not tick the box.
    NotAsked,
    /// The update is applied (now, or kept from an earlier install).
    Applied,
    /// The box was ticked but the files already are an updated or other edition; carries the
    /// edition's name.
    NotNeeded(String),
    /// The box was ticked and it failed; carries the message for the player. The game is the
    /// 1.00 game.
    Failed(String),
}

/// The result of a successful install.
#[derive(Debug, Clone)]
pub struct Outcome {
    /// The edition found.
    pub edition: Edition,
    /// What became of Sierra's update.
    pub update: UpdateResult,
    /// One report per step, in order.
    pub steps: Vec<StepReport>,
    /// `<dest>\game`.
    pub game_dir: PathBuf,
    /// `<dest>\install.log`.
    pub install_log: PathBuf,
    /// The settings saved to `<dest>\launcher.toml`.
    pub settings: Settings,
}

/// What happened when the game ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunOutcome {
    /// The game's exit code (a crash shows as a negative NTSTATUS, e.g. -1073741819).
    pub exit_code: i32,
    /// How long it ran, in whole seconds.
    pub seconds: u64,
    /// The first non-zero client size of the game window.
    pub client_size: Option<(i32, i32)>,
}

impl RunOutcome {
    /// The record kept in `launcher.toml`, stamped `when` (ISO 8601 UTC).
    pub fn to_last_run(&self, when: &str) -> crate::settings::LastRun {
        crate::settings::LastRun {
            exit_code: self.exit_code,
            seconds: self.seconds,
            when: when.to_string(),
            client_size: self.client_size,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Path rules
// ---------------------------------------------------------------------------------------------

/// The default install folder, `%LOCALAPPDATA%\CyberStorm`, when `LOCALAPPDATA` is set.
pub fn default_destination() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("CyberStorm"))
}

/// Refuse an install folder the 1996 game cannot live in: a path with a space anywhere, or one
/// under Program Files (which also needs administrator rights to write). The error names
/// [`SUGGESTED_DESTINATION`] as the alternative.
pub fn check_destination(dest: &Path) -> Result<()> {
    let s = dest.to_string_lossy();
    if s.trim().is_empty() {
        return Err(Error::Refused(format!("No folder was given. Pick one, such as {SUGGESTED_DESTINATION}.")));
    }
    let lower = s.replace('/', "\\").to_ascii_lowercase();
    let in_program_files = lower.split('\\').any(|c| c.starts_with("program files") || c.starts_with("progra~"))
        || ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"].iter().any(|v| {
            std::env::var(v).ok().is_some_and(|pf| {
                let pf = pf.replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase();
                !pf.is_empty() && (lower == pf || lower.starts_with(&format!("{pf}\\")))
            })
        });
    if in_program_files {
        return Err(Error::Refused(format!(
            "CyberStorm cannot go under Program Files: it writes its saved games and settings beside itself. Pick another folder, such as {SUGGESTED_DESTINATION}."
        )));
    }
    if s.contains(char::is_whitespace) {
        return Err(Error::Refused(format!(
            "This folder has a space in its name, and CyberStorm cannot run from one. Pick another, such as {SUGGESTED_DESTINATION}."
        )));
    }
    Ok(())
}

/// Refuse an install folder that already holds someone else's files: a
/// folder that is missing or empty is fine, and so is one that is already a Revival install
/// (it holds `pristine\manifest.sha256`), which a new install repairs. Anything else could
/// mix the player's own files with the game's, and Remove could then not tell them apart.
pub fn check_destination_contents(dest: &Path) -> Result<()> {
    // Never suggest the folder being refused.
    let same = dest.to_string_lossy().trim_end_matches(['\\', '/']).eq_ignore_ascii_case(SUGGESTED_DESTINATION);
    let example = if same { String::new() } else { format!(", such as {SUGGESTED_DESTINATION}") };
    let mut entries = match fs::read_dir(dest) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        // The folder is there but Windows refuses Revival access to it.
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            let pick = if same { "Pick another folder.".to_string() } else { format!("Pick another{example}.") };
            return Err(Error::Refused(format!("Revival can't use this folder because Windows won't let it write there. {pick}")));
        }
        Err(e) => return Err(Error::io(format!("reading {}", dest.display()), e)),
    };
    if entries.next().is_none() || dest.join(PRISTINE).join(MANIFEST).is_file() {
        return Ok(());
    }
    Err(Error::Refused(format!("This folder already has other files in it. Pick an empty folder or a new one{example}.")))
}

/// GOG's product id for MissionForce: CyberStorm, in its registry key and file names.
pub const GOG_PRODUCT_ID: &str = "2099484877";

/// What kind of game files a source holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    /// The disc, or a folder copy of it: `CSTORM\CSTORM.exe`, usually beside `ver.txt` (the
    /// Extra CD has none, so it is not required; the edition is checked from the file hashes).
    Disc,
    /// The game as GOG installed it: `CSTORM.EXE` and `CWARSDLL.DLL` at the root beside GOG's
    /// `goggame-2099484877.info` or a `MUSIC` folder, with no `CSTORM` folder and no `ver.txt`.
    GogFolder,
}

/// Check what `root` holds: the disc's files or a GOG copy (by shape only; the edition is
/// identified from the file hashes later).
pub fn check_source(root: &Path) -> Result<SourceKind> {
    let cstorm = find_ci(root, "CSTORM").filter(|p| p.is_dir());
    let ver = find_ci(root, "ver.txt");
    if cstorm.as_deref().and_then(|c| find_ci(c, "CSTORM.exe")).is_some() {
        return Ok(SourceKind::Disc);
    }
    let gog_marker = find_ci(root, &format!("goggame-{GOG_PRODUCT_ID}.info")).is_some() || find_ci(root, "MUSIC").is_some_and(|p| p.is_dir());
    if cstorm.is_none() && ver.is_none() && gog_marker && find_ci(root, "CSTORM.EXE").is_some() && find_ci(root, "CWARSDLL.DLL").is_some() {
        return Ok(SourceKind::GogFolder);
    }
    Err(Error::Unsupported(format!(
        "{} does not look like the CyberStorm disc or a GOG copy (neither CSTORM\\CSTORM.exe, nor GOG's CSTORM.EXE and CWARSDLL.DLL, were found)",
        root.display()
    )))
}

/// What the player is told about a GOG copy whose files Revival does not know. The two files'
/// fingerprints go to the log (see [`source_fingerprints`]), where a report carries them.
pub const UNKNOWN_GOG: &str = "This looks like a GOG copy of the game, but not one this launcher knows (GOG may have updated it). \
Please report it on the Revival project page (Project page on the first screen) and attach the newest file from \
%LOCALAPPDATA%\\CyberStormRevival\\logs.";

/// What the player is told about CD files Revival does not know (a copy someone changed, or an
/// edition nobody has reported yet). The fingerprints go to the log.
pub const UNKNOWN_DISC: &str = "These game files are not a version of CyberStorm this launcher knows. \
Please report it on the Revival project page (Project page on the first screen) and attach the newest file from \
%LOCALAPPDATA%\\CyberStormRevival\\logs.";

/// The SHA-256 of the source's `CSTORM.exe` and `CWARSDLL.DLL`, read as [`identify_source`]
/// reads them, for the log line that goes with a refusal; `None` when either cannot be read.
pub fn source_fingerprints(source: &Source, kind: SourceKind) -> Option<(String, String)> {
    let root = source.root();
    let dir = match kind {
        SourceKind::Disc => find_ci(&root, "CSTORM")?,
        SourceKind::GogFolder => root,
    };
    let read = |name: &str| find_ci(&dir, name).and_then(|p| fs::read(p).ok());
    Some((editions::sha256_hex(&read("CSTORM.exe")?), editions::sha256_hex(&read("CWARSDLL.DLL")?)))
}

/// Identify the edition a source holds, before the install starts: reads
/// `CSTORM.exe` and `CWARSDLL.DLL` from `<root>\CSTORM\` for a disc or a folder copy of it, and
/// from `<root>\` for a GOG copy. An edition Revival cannot install is an error in plain words,
/// so the Install screen refuses it on its first page. The install identifies again at step 4.
pub fn identify_source(source: &Source, kind: SourceKind) -> Result<Edition> {
    let root = source.root();
    let dir = match kind {
        SourceKind::Disc => find_ci(&root, "CSTORM").ok_or_else(|| Error::Unsupported(format!("{} has no CSTORM folder", root.display())))?,
        SourceKind::GogFolder => root.clone(),
    };
    let read = |name: &str| -> Result<Vec<u8>> {
        let p = find_ci(&dir, name).ok_or_else(|| Error::Unsupported(format!("{name} is missing from {}", dir.display())))?;
        read_file(&p)
    };
    let (exe, dll) = (read("CSTORM.exe")?, read("CWARSDLL.DLL")?);
    match editions::identify(&exe, &dll) {
        Ok(e) => Ok(e),
        Err(_) if kind == SourceKind::GogFolder => Err(Error::Refused(UNKNOWN_GOG.to_string())),
        // An edition the table knows but does not support yet keeps its own message; files the
        // table does not know at all get the plain one (their fingerprints go to the log).
        Err(e) if e.to_string().contains("not a known edition") => Err(Error::Refused(UNKNOWN_DISC.to_string())),
        Err(e) => Err(e),
    }
}

/// Refuse an install folder that is the source folder or inside it: the
/// source is only ever read, and Remove must never reach into it.
pub fn check_not_inside_source(dest: &Path, source_root: &Path) -> Result<()> {
    let norm = |p: &Path| {
        let s = p.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
        s.trim_end_matches('\\').to_string()
    };
    let (d, s) = (norm(dest), norm(source_root));
    if !s.is_empty() && (d == s || d.starts_with(&format!("{s}\\"))) {
        return Err(Error::Refused(format!(
            "This is the folder the game is read from, or inside it. Pick another folder, such as {SUGGESTED_DESTINATION}."
        )));
    }
    Ok(())
}

/// Whether a file of a GOG copy is left out of the pristine copy: GOG's own
/// bookkeeping, uninstaller, redistributables and installer leftovers, and a player's saved games
/// at the root. A deny-list, so a file a later GOG build adds is still copied. `rel` is relative
/// to the GOG folder, `\`-separated.
pub fn gog_skipped(rel: &str) -> bool {
    let lower = rel.replace('/', "\\").to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('\\').collect();
    let name = *parts.last().unwrap_or(&"");
    if parts.len() > 1 && ["app", "commonappdata", "__redist", "tmp", "support", "dosbox"].contains(&parts[0]) {
        return true;
    }
    if parts.iter().any(|p| p.starts_with("galaxy")) {
        return true;
    }
    if parts.len() == 1 {
        let root_save = (name.ends_with(".cbs") || name.ends_with(".cbm")) && name != "sample.cbm";
        let gog_file = name.starts_with("goggame-") && [".info", ".hashdb", ".ico"].iter().any(|e| name.ends_with(e));
        if root_save || gog_file || name.starts_with("unins") || name == "goglog.ini" || name == "webcache.zip" {
            return true;
        }
    }
    false
}

/// The folder GOG installed the game in, from the value GOG's installers write
/// (`HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\2099484877`, value `path`), when that folder
/// holds a GOG copy. Read-only; any failure is "not found".
#[cfg(windows)]
pub fn gog_installed_folder() -> Option<PathBuf> {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::HSTRING;
    for key in [format!(r"SOFTWARE\WOW6432Node\GOG.com\Games\{GOG_PRODUCT_ID}"), format!(r"SOFTWARE\GOG.com\Games\{GOG_PRODUCT_ID}")] {
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let ok = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                &HSTRING::from(key.as_str()),
                &HSTRING::from("path"),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
                Some(&mut len),
            )
        };
        if ok.is_ok() {
            let n = (len as usize / 2).saturating_sub(1).min(buf.len());
            let path = PathBuf::from(String::from_utf16_lossy(&buf[..n]).trim_end_matches('\0'));
            if check_source(&path).ok() == Some(SourceKind::GogFolder) {
                return Some(path);
            }
        }
    }
    None
}

/// No registry off Windows.
#[cfg(not(windows))]
pub fn gog_installed_folder() -> Option<PathBuf> {
    None
}

// ---------------------------------------------------------------------------------------------
// Pure helpers
// ---------------------------------------------------------------------------------------------

/// Whether a CSTORM.exe patch is applied for `o`: P1 always, P3 with the colour-cycling fix,
/// P5 with ripped music, P5OFF (GOG only) with music off; any other patch when it is not marked
/// optional; G3 (GOG only, added 2026-12-09) exactly when this build carries the offline
/// help ([`has_offline_help`], the condition of install step 11).
pub fn exe_patch_selected(p: &Patch, o: &GameOptions) -> bool {
    exe_patch_selected_with(p, o, has_offline_help())
}

/// [`exe_patch_selected`] with the build condition given: `offline_help` says whether the
/// offline help is installed, which alone decides G3 (Sierra's first byte of the game's help
/// routine put back on GOG). Lets a test check both builds from one.
pub fn exe_patch_selected_with(p: &Patch, o: &GameOptions, offline_help: bool) -> bool {
    match p.id.as_str() {
        "P1" => true,
        "P3" => o.colour_cycling_fix,
        "P5" => o.music == Music::Tracks,
        "P5OFF" => o.music == Music::Off,
        "G3" => offline_help,
        _ => !p.optional,
    }
}

/// The text of a shipped patch table by its file name in `patches/`.
pub fn table_text(file: &str) -> Result<&'static str> {
    match file {
        "cstorm-1.00a-en.toml" => Ok(patch::tables::CSTORM_1_00A_EN),
        "cwarsdll-1.00a-en.toml" => Ok(patch::tables::CWARSDLL_1_00A_EN),
        "cstorm-1.10a-en.toml" => Ok(patch::tables::CSTORM_1_10A_EN),
        "cwarsdll-1.10a-en.toml" => Ok(patch::tables::CWARSDLL_1_10A_EN),
        "cstorm-gog-1.1-en.toml" => Ok(patch::tables::CSTORM_GOG_1_1_EN),
        "cwarsdll-gog-1.1-en.toml" => Ok(patch::tables::CWARSDLL_GOG_1_1_EN),
        other => Err(Error::Unsupported(format!("the patch table {other:?} is not built into this build of Revival"))),
    }
}

/// The CSTORM.SET record for `o`. Starts from `existing` when it is a valid 211-byte record
/// (written earlier by the game or the launcher, so the player's sound and detail choices
/// survive), otherwise from the game's own defaults for a modern CPU installed on disk
/// ([`CstormSet::default_for`]`(4, false)`); then sets play intro, music volume (0 when music
/// is off), extra terrain, hint on menu, fill screen and stay on top.
pub fn cstorm_set_for(existing: Option<&[u8]>, o: &GameOptions) -> CstormSet {
    let mut s = existing
        .and_then(|b| CstormSet::from_bytes(b).ok())
        .unwrap_or_else(|| CstormSet::default_for(cstorm_set::MODERN_CPU_CLASS, false));
    s.set_play_intro(o.play_intro);
    s.set_music_volume(if o.music == Music::Off { 0 } else { o.music_volume });
    s.set_extra_terrain(o.extra_terrain);
    s.set_hint_on_menu(o.hint_on_menu);
    s.set_fill_screen(o.fullscreen);
    s.set_stay_on_top(o.stay_on_top);
    s
}

/// How many ripped tracks (`*.ogg`) are in `<game_dir>\Music`; 0 when the folder is missing.
pub fn music_track_count(game_dir: &Path) -> usize {
    fs::read_dir(game_dir.join("Music"))
        .map(|rd| rd.flatten().filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".ogg")).count())
        .unwrap_or(0)
}

/// `Track02.ogg` for track 2: the name ogg-winmm looks for (`Track%02d.ogg`).
pub fn track_file_name(track: u8) -> String {
    format!("Track{track:02}.ogg")
}

/// `WINMX.ini`: ogg-winmm's published settings file with `CDDAPath = Music` and
/// `CDDAVolume` set to `volume`, with Windows line endings.
pub fn winmx_ini(volume: u32) -> String {
    WINMM_INI
        .lines()
        .map(|l| {
            let key = l.split('=').next().unwrap_or("").trim();
            if !l.trim_start().starts_with(';') && key.eq_ignore_ascii_case("CDDAPath") {
                "CDDAPath = Music".to_string()
            } else if !l.trim_start().starts_with(';') && key.eq_ignore_ascii_case("CDDAVolume") {
                format!("CDDAVolume = {}", volume.min(100))
            } else {
                l.trim_end_matches('\r').to_string()
            }
        })
        .map(|l| l + "\r\n")
        .collect()
}

/// A relative path as the manifest writes it: components joined with `\`, whatever the host.
pub fn rel_string(rel: &Path) -> String {
    rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("\\")
}

/// The manifest text: one `"<hex>  <relative path>"` line per entry, in the order given, with
/// Windows line endings.
pub fn manifest_text(entries: &[(String, String)]) -> String {
    entries.iter().map(|(path, hex)| format!("{hex}  {path}\r\n")).collect()
}

/// Parse manifest text back into (relative path, hex) pairs; blank lines are skipped.
pub fn parse_manifest(text: &str) -> Result<Vec<(String, String)>> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let (hex, path) = l
                .split_once("  ")
                .ok_or_else(|| Error::Format(format!("manifest line without two spaces: {l:?}")))?;
            Ok((path.trim_end().to_string(), hex.to_string()))
        })
        .collect()
}

/// Split the game folder's files into those the pristine copy will replace and those to
/// keep (files the game or the launcher wrote: saved games, CSTORM.SET, Music\...). Relative
/// paths, compared case-insensitively as Windows does. Returns `(replace, keep)`.
pub fn split_game_files(game_files: &[String], pristine_files: &[String]) -> (Vec<String>, Vec<String>) {
    let set: HashSet<String> = pristine_files.iter().map(|p| p.to_ascii_lowercase()).collect();
    game_files.iter().cloned().partition(|g| set.contains(&g.to_ascii_lowercase()))
}

/// The audio fix for one archive: every WAX sound whose header says kind 4 (ADPCM) becomes
/// 16-bit PCM ([`wax::to_pcm`]); everything else is left as it is; the archive is repacked in
/// its original order. The result must be `expected` bytes long (the size the community fix
/// produces), else [`Error::Verify`]. Returns the new archive and how many sounds changed.
pub fn fix_audio_archive(bytes: &[u8], expected: u64) -> Result<(Vec<u8>, usize)> {
    let mut archive = rbx::Archive::parse(bytes)?;
    let mut converted = 0;
    for e in &mut archive.entries {
        if let Ok((h, _)) = wax::parse_header(&e.data) {
            if h.kind == wax::KIND_ADPCM {
                e.data = wax::to_pcm(&e.data)?;
                converted += 1;
            }
        }
    }
    let out = archive.try_write()?;
    if out.len() as u64 != expected {
        return Err(Error::Verify(format!(
            "the fixed sound archive is {} bytes, expected {expected}",
            out.len()
        )));
    }
    Ok((out, converted))
}

/// A canonical PCM WAV's (channels, sample rate, data) for a 16-bit file; anything else is
/// [`Error::Unsupported`]. Used for `Music\*.wav` copied from a folder source.
pub fn parse_wav(bytes: &[u8]) -> Result<(u16, u32, &[u8])> {
    let bad = || Error::Format("not a RIFF WAVE file".into());
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(bad());
    }
    let mut o = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    while o + 8 <= bytes.len() {
        let id = &bytes[o..o + 4];
        let len = u32::from_le_bytes([bytes[o + 4], bytes[o + 5], bytes[o + 6], bytes[o + 7]]) as usize;
        let body = o + 8;
        let end = body.checked_add(len).ok_or_else(bad)?;
        if id == b"fmt " && len >= 16 && end <= bytes.len() {
            let b = &bytes[body..];
            fmt = Some((
                u16::from_le_bytes([b[0], b[1]]),
                u16::from_le_bytes([b[2], b[3]]),
                u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
                u16::from_le_bytes([b[14], b[15]]),
            ));
        } else if id == b"data" {
            let (tag, ch, rate, bits) = fmt.ok_or_else(bad)?;
            if tag != 1 || bits != 16 || ch == 0 {
                return Err(Error::Unsupported(format!("WAV format {tag}, {bits} bits, {ch} channels (16-bit PCM only)")));
            }
            return Ok((ch, rate, &bytes[body..end.min(bytes.len())]));
        }
        o = end + (len & 1);
    }
    Err(bad())
}

/// The install log text for a set of step reports.
pub fn format_install_log(title: &str, when: &str, edition: Option<&Edition>, steps: &[StepReport], failure: Option<&str>) -> String {
    let mut s = format!("MissionForce: CyberStorm Revival {LAUNCHER_VERSION}: {title}, {when}\r\n");
    if let Some(e) = edition {
        s += &format!("Edition: {} ({})\r\n", e.id, e.name);
    }
    for r in steps {
        // Number each report by its place in the full pipeline, so a rebuild's steps keep the
        // install's numbers.
        match STEP_NAMES.iter().position(|n| *n == r.name) {
            Some(i) => s += &format!("\r\n[{}] {}\r\n", i + 1, r.name),
            None => s += &format!("\r\n[-] {}\r\n", r.name),
        }
        for n in &r.notes {
            s += &format!("  note:   {n}\r\n");
        }
        for (f, h) in &r.hashes_before {
            s += &format!("  before: {h}  {f}\r\n");
        }
        for (f, h) in &r.hashes_after {
            s += &format!("  after:  {h}  {f}\r\n");
        }
    }
    if let Some(f) = failure {
        s += &format!("\r\nSTOPPED: {f}\r\n");
    }
    s
}

// ---------------------------------------------------------------------------------------------
// File helpers
// ---------------------------------------------------------------------------------------------

/// `dir\name`, matched case-insensitively when the exact name is absent (a copy of the disc
/// made on a case-sensitive file system may have changed the case).
pub(crate) fn find_ci(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.exists() {
        return Some(exact);
    }
    fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(name))
    })
}

/// [`find_ci`] for a `/`-separated relative path.
fn find_rel_ci(root: &Path, rel: &str) -> Option<PathBuf> {
    rel.split('/').try_fold(root.to_path_buf(), |dir, part| find_ci(&dir, part))
}

/// Every file under `dir`, as paths relative to it, sorted.
fn walk(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let here = dir.join(&rel);
        let rd = fs::read_dir(&here).map_err(|e| Error::io(format!("listing {}", here.display()), e))?;
        for entry in rd {
            let entry = entry.map_err(|e| Error::io(format!("listing {}", here.display()), e))?;
            let ft = entry.file_type().map_err(|e| Error::io(format!("reading {}", entry.path().display()), e))?;
            let r = rel.join(entry.file_name());
            if ft.is_dir() {
                stack.push(r);
            } else {
                out.push(r);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// SHA-256 of a file, streamed.
fn hash_file(path: &Path) -> Result<String> {
    let mut f = File::open(path).map_err(|e| Error::io(format!("reading {}", path.display()), e))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| Error::io(format!("reading {}", path.display()), e))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Write `bytes` to `path`, creating its folder.
fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| Error::io(format!("creating {}", p.display()), e))?;
    }
    fs::write(path, bytes).map_err(|e| Error::io(format!("writing {}", path.display()), e))
}

fn read_file(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|e| Error::io(format!("reading {}", path.display()), e))
}

/// Shared state of one pipeline run: folders, progress, cancellation and the log.
struct Ctx<'a> {
    dest: PathBuf,
    pristine: PathBuf,
    game: PathBuf,
    progress: &'a mut dyn FnMut(Progress),
    cancel: Option<Arc<AtomicBool>>,
    logger: Option<Logger>,
    step: u8,
}

impl<'a> Ctx<'a> {
    fn new(dest: &Path, progress: &'a mut dyn FnMut(Progress), cancel: Option<Arc<AtomicBool>>) -> Ctx<'a> {
        let logger = logging::default_dir().and_then(|d| Logger::open(&d).ok()).map(|l| l.with_install_dir(dest));
        Ctx {
            dest: dest.to_path_buf(),
            pristine: dest.join(PRISTINE),
            game: dest.join(GAME),
            progress,
            cancel,
            logger,
            step: 0,
        }
    }

    fn name(&self) -> &'static str {
        STEP_NAMES[usize::from(self.step.max(1)) - 1]
    }

    /// `pristine\update-1.10\`, the update layer.
    fn layer(&self) -> PathBuf {
        self.pristine.join(update::LAYER)
    }

    /// The file the game folder gets for `name` (a name inside `CSTORM\`, no folders): the
    /// update layer's when the layer is complete (it has its manifest), else the disc's.
    fn effective(&self, name: &str) -> Option<PathBuf> {
        let layer = self.layer();
        if layer.join(MANIFEST).is_file() {
            if let Some(p) = find_ci(&layer, name) {
                return Some(p);
            }
        }
        find_ci(&self.pristine.join("CSTORM"), name)
    }

    fn begin(&mut self, step: u8) -> Result<StepReport> {
        self.check_cancel()?;
        self.step = step;
        self.tell(0.0, "");
        Ok(StepReport::new(self.name()))
    }

    fn tell(&mut self, fraction: f32, detail: &str) {
        let p = Progress {
            step: self.step,
            steps: STEP_NAMES.len() as u8,
            name: self.name(),
            detail: detail.to_string(),
            fraction: fraction.clamp(0.0, 1.0),
            warning: None,
        };
        (self.progress)(p);
    }

    /// Tell the screen something the player should see now, while the install carries on.
    fn warn(&mut self, msg: &str) {
        let p = Progress {
            step: self.step,
            steps: STEP_NAMES.len() as u8,
            name: self.name(),
            detail: String::new(),
            fraction: 1.0,
            warning: Some(msg.to_string()),
        };
        (self.progress)(p);
    }

    fn check_cancel(&self) -> Result<()> {
        if self.cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(Error::io("The install", std::io::Error::new(std::io::ErrorKind::Interrupted, "cancelled by the player")));
        }
        Ok(())
    }

    fn log(&self, level: logging::Level, msg: &str) {
        if let Some(l) = &self.logger {
            let _ = l.log(level, &format!("install/{}", self.step), msg);
        }
    }

    /// Log a finished step's notes and hashes.
    fn finish(&self, r: StepReport) -> StepReport {
        for n in &r.notes {
            self.log(logging::Level::Info, &format!("{}: {n}", r.name));
        }
        for (f, h) in &r.hashes_after {
            self.log(logging::Level::Info, &format!("{}: wrote {f} sha256 {h}", r.name));
        }
        r
    }

    /// Copy `src` to `dst` (creating folders), returning the SHA-256 of the bytes copied.
    /// Checks for cancellation every megabyte; `on_bytes` gets each chunk's length.
    fn copy_hashed(&self, src: &Path, dst: &Path, on_bytes: &mut dyn FnMut(u64)) -> Result<String> {
        if let Some(p) = dst.parent() {
            fs::create_dir_all(p).map_err(|e| Error::io(format!("creating {}", p.display()), e))?;
        }
        let mut input = File::open(src).map_err(|e| Error::io(format!("reading {}", src.display()), e))?;
        let mut out = File::create(dst).map_err(|e| Error::io(format!("writing {}", dst.display()), e))?;
        let mut h = Sha256::new();
        let mut buf = vec![0u8; 1 << 20];
        loop {
            self.check_cancel()?;
            let n = input.read(&mut buf).map_err(|e| Error::io(format!("reading {}", src.display()), e))?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(|e| Error::io(format!("writing {}", dst.display()), e))?;
            on_bytes(n as u64);
        }
        out.flush().map_err(|e| Error::io(format!("writing {}", dst.display()), e))?;
        Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
}

// ---------------------------------------------------------------------------------------------
// The pipeline
// ---------------------------------------------------------------------------------------------

/// Run the whole install described by `plan`, calling `progress` as it goes. Stops at the
/// first failing step with that step's error; `<dest>\install.log` is written either way.
/// Call it from a worker thread: copying, decoding and ripping take minutes.
pub fn run(plan: &Plan, progress: &mut dyn FnMut(Progress)) -> Result<Outcome> {
    check_destination(&plan.dest)?;
    if let Source::Folder(root) = &plan.source {
        check_not_inside_source(&plan.dest, root)?;
    }
    check_destination_contents(&plan.dest)?;
    let opts = GameOptions::from(plan);
    if opts.music == Music::Tracks {
        // P5 points the game at WINMX.dll, so the game would not start without it: check first.
        winmx_bytes()?;
    }
    // The rebuilt executable imports CSFIT.DLL, so it is checked first too.
    csfit_bytes()?;
    let made = crate::created::missing_ancestors(&plan.dest);
    fs::create_dir_all(&plan.dest).map_err(|e| Error::io(format!("creating {}", plan.dest.display()), e))?;
    let mut ctx = Ctx::new(&plan.dest, progress, plan.cancel.clone());
    // Note the folders just created at once, so Remove can take them away
    // even if a later step fails.
    if !made.is_empty() {
        if let Some(path) = crate::created::record_path() {
            let noted = crate::created::Created::load(&path).and_then(|mut c| {
                c.add_created_dirs(&made);
                c.save(&path)
            });
            match noted {
                Ok(()) => ctx.log(logging::Level::Info, &format!("created {} new folder(s) for the install", made.len())),
                Err(e) => ctx.log(logging::Level::Warn, &format!("the new folders could not be recorded for Remove: {e}")),
            }
        }
    }
    ctx.log(logging::Level::Info, &format!("install {LAUNCHER_VERSION} into {} started", plan.dest.display()));
    let mut steps = Vec::new();
    let mut edition = None;
    let mut update_result = UpdateResult::NotAsked;
    let result = run_steps(plan, &opts, &mut ctx, &mut steps, &mut edition, &mut update_result);
    let when = logging::iso_utc(logging::now_secs());
    let failure = result.as_ref().err().map(|e| e.to_string());
    if let Some(f) = &failure {
        ctx.log(logging::Level::Error, &format!("{}: {f}", ctx.name()));
    }
    let log_path = plan.dest.join(INSTALL_LOG);
    let text = format_install_log("install", &when, edition.as_ref(), &steps, failure.as_deref());
    let log_written = write_file(&log_path, text.as_bytes());
    result?;
    log_written?;
    let edition = edition.ok_or_else(|| Error::Verify("the edition was not identified".into()))?;
    let settings = plan.to_settings(&edition.id);
    settings.save()?;
    ctx.log(logging::Level::Info, "install finished");
    Ok(Outcome { edition, update: update_result, steps, game_dir: ctx.game.clone(), install_log: log_path, settings })
}

fn run_steps(
    plan: &Plan,
    opts: &GameOptions,
    ctx: &mut Ctx,
    steps: &mut Vec<StepReport>,
    edition: &mut Option<Edition>,
    update_result: &mut UpdateResult,
) -> Result<()> {
    let root = plan.source.root();
    let (r, kind) = step_source(ctx, &plan.source, &root)?;
    steps.push(r);
    steps.push(step_pristine(ctx, &root, kind)?);
    let (r, u) = step_update(ctx, plan)?;
    steps.push(r);
    *update_result = u;
    let (r, e) = step_identify(ctx, kind)?;
    steps.push(r);
    *edition = Some(e.clone());
    steps.push(step_game_folder(ctx, &e)?);
    steps.push(step_dll(ctx, &e)?);
    steps.push(step_audio(ctx, &e)?);
    steps.push(step_exe(ctx, &e, opts)?);
    steps.push(step_music(ctx, opts, Some(&plan.source))?);
    steps.push(step_settings_file(ctx, opts)?);
    steps.push(step_help(ctx)?);
    steps.push(step_record(ctx, &e)?);
    Ok(())
}

/// Rebuild `<install_dir>\game` from the pristine copy with `settings` (steps 5 to 11; the
/// music already ripped and every file the game wrote are kept). Used whenever the settings
/// change. Appends the reports to `install.log`.
pub fn rebuild_game(settings: &Settings, progress: &mut dyn FnMut(Progress)) -> Result<Vec<StepReport>> {
    let dest = settings.install_dir.clone();
    check_destination(&dest)?;
    let opts = GameOptions::from(settings);
    if opts.music == Music::Tracks {
        winmx_bytes()?;
    }
    csfit_bytes()?;
    let mut ctx = Ctx::new(&dest, progress, None);
    // Sierra's update layer is used as it is on every rebuild, so it must still be exactly what
    // the install kept (the disc layer is checked against its manifest at every install).
    let layer = ctx.layer();
    if layer.exists() && !layer_intact(&layer) {
        return Err(Error::Verify(format!(
            "Sierra's update files in {} no longer match their list. Install again to repair them.",
            layer.display()
        )));
    }
    let edition = editions::all()?
        .into_iter()
        .find(|e| e.id == settings.edition && e.supported)
        .ok_or_else(|| Error::Unsupported(format!("the edition {:?} recorded in launcher.toml", settings.edition)))?;
    let mut steps = Vec::new();
    let result = (|| -> Result<()> {
        steps.push(step_game_folder(&mut ctx, &edition)?);
        steps.push(step_dll(&mut ctx, &edition)?);
        steps.push(step_audio(&mut ctx, &edition)?);
        steps.push(step_exe(&mut ctx, &edition, &opts)?);
        steps.push(step_music(&mut ctx, &opts, None)?);
        steps.push(step_settings_file(&mut ctx, &opts)?);
        steps.push(step_help(&mut ctx)?);
        Ok(())
    })();
    let failure = result.as_ref().err().map(|e| e.to_string());
    if let Some(f) = &failure {
        ctx.log(logging::Level::Error, &format!("{}: {f}", ctx.name()));
    }
    let text = format_install_log("rebuild of the game folder", &logging::iso_utc(logging::now_secs()), Some(&edition), &steps, failure.as_deref());
    let log_path = dest.join(INSTALL_LOG);
    let mut log = fs::read(&log_path).unwrap_or_default();
    log.extend_from_slice(b"\r\n");
    log.extend_from_slice(text.as_bytes());
    let written = write_file(&log_path, &log);
    result?;
    written?;
    stamp_record(&dest, &edition.id)?;
    Ok(steps)
}

/// After a rebuild, rewrite the install record with this launcher's version when the record
/// names this install folder, so the game folder is known to be built by the running Revival
/// (so a newer Revival rebuilds an install made by an older one). A record
/// naming another folder, or none at all, is left alone.
fn stamp_record(dest: &Path, edition: &str) -> Result<()> {
    let Some(path) = record_path() else { return Ok(()) };
    let Ok(text) = fs::read_to_string(&path) else { return Ok(()) };
    let same = parse_record(&text).is_some_and(|d| d.to_string_lossy().eq_ignore_ascii_case(&dest.to_string_lossy()));
    if !same || parse_record_version(&text).as_deref() == Some(LAUNCHER_VERSION) {
        return Ok(());
    }
    write_file(&path, record_text(dest, edition).as_bytes())
}

/// Step 1: the source holds the disc's files or a GOG copy.
fn step_source(ctx: &mut Ctx, source: &Source, root: &Path) -> Result<(StepReport, SourceKind)> {
    let mut r = ctx.begin(1)?;
    let kind = check_source(root)?;
    r.notes.push(match (source, kind) {
        (Source::Drive(l), _) => format!("reading the disc in drive {}:", l.to_ascii_uppercase()),
        (Source::Folder(_), SourceKind::Disc) => format!("reading a folder copy of the disc, {}", root.display()),
        (Source::Folder(_), SourceKind::GogFolder) => format!("reading the game as GOG installed it, {} (never written to)", root.display()),
    });
    if let Some(v) = find_ci(root, "ver.txt") {
        let text = String::from_utf8_lossy(&read_file(&v)?).split_whitespace().collect::<Vec<_>>().join(" ");
        r.notes.push(format!("ver.txt: {text}"));
    } else if kind == SourceKind::Disc {
        r.notes.push("no ver.txt on this disc (the Extra CD has none); the edition is checked from the game files".to_string());
    }
    Ok((ctx.finish(r), kind))
}

/// Room for what an install makes besides two copies of the game files (Revival keeps the source
/// as it was in `pristine\` and builds `game\` from it): ripped music (11 MB from the 1.00 disc,
/// 16 MB in GOG's copy), Sierra's update (5 MB) and the logs, with a margin.
pub const SPACE_ALLOWANCE: u64 = 64 * 1024 * 1024;

/// About how many bytes an install from `source` takes: twice the game files step 2 copies, plus
/// [`SPACE_ALLOWANCE`]. Measured 2026-11-19 against a real disc install with the update (601.5 MiB
/// used; this gives 618.6 MiB). Reads only file sizes, never the files.
pub fn space_needed(source: &Source) -> Result<u64> {
    let root = source.root();
    let kind = check_source(&root)?;
    let src_cstorm = match kind {
        SourceKind::Disc => find_ci(&root, "CSTORM").ok_or_else(|| Error::Unsupported("no CSTORM folder on the disc".into()))?,
        SourceKind::GogFolder => root.clone(),
    };
    let files: u64 = walk(&src_cstorm)?
        .into_iter()
        .filter(|rel| !(kind == SourceKind::GogFolder && gog_skipped(&rel_string(rel))))
        .map(|rel| fs::metadata(src_cstorm.join(rel)).map(|m| m.len()).unwrap_or(0))
        .sum();
    Ok(files * 2 + SPACE_ALLOWANCE)
}

/// Step 2: copy the disc's files to `pristine\` and write the manifest. When a pristine copy
/// with a manifest already exists, holds the same CSTORM.exe and still matches its manifest,
/// it is kept as it is.
fn step_pristine(ctx: &mut Ctx, root: &Path, kind: SourceKind) -> Result<StepReport> {
    let mut r = ctx.begin(2)?;
    let manifest_path = ctx.pristine.join(MANIFEST);
    // A GOG copy's root is the disc's CSTORM folder: it goes to pristine\CSTORM\ the same way.
    let src_cstorm = match kind {
        SourceKind::Disc => find_ci(root, "CSTORM").ok_or_else(|| Error::Unsupported("no CSTORM folder on the disc".into()))?,
        SourceKind::GogFolder => root.to_path_buf(),
    };

    // Keep an existing, intact copy of the same disc.
    if let Ok(text) = fs::read_to_string(&manifest_path) {
        // An unreadable manifest is treated like a different disc: the copy is made again.
        let entries = parse_manifest(&text).unwrap_or_default();
        let src_exe = find_ci(&src_cstorm, "CSTORM.exe").map(|p| hash_file(&p)).transpose()?;
        let same_disc = entries.iter().any(|(p, h)| p.eq_ignore_ascii_case("CSTORM\\CSTORM.exe") && Some(h) == src_exe.as_ref());
        if same_disc {
            ctx.tell(0.0, "checking the existing copy");
            let mut intact = true;
            for (i, (p, h)) in entries.iter().enumerate() {
                ctx.check_cancel()?;
                let path = ctx.pristine.join(p.replace('\\', "/"));
                if hash_file(&path).ok().as_ref() != Some(h) {
                    intact = false;
                    r.notes.push(format!("{p} no longer matches the manifest; copying the disc again"));
                    break;
                }
                ctx.tell(i as f32 / entries.len().max(1) as f32, p);
            }
            if intact {
                r.notes.push(format!("kept the existing pristine copy ({} files match the manifest)", entries.len()));
                return Ok(ctx.finish(r));
            }
        } else {
            r.notes.push("the existing pristine copy is of a different disc; replacing it".into());
        }
        forget_old_copy(ctx, &entries, &mut r);
        fs::remove_dir_all(&ctx.pristine).map_err(|e| Error::io(format!("removing {}", ctx.pristine.display()), e))?;
    }

    // The list: all of CSTORM\ (a GOG copy without GOG's own files), then the disc's extras.
    let mut skipped = Vec::new();
    let mut files: Vec<(PathBuf, String)> = walk(&src_cstorm)?
        .into_iter()
        .filter(|rel| {
            let skip = kind == SourceKind::GogFolder && gog_skipped(&rel_string(rel));
            if skip {
                skipped.push(rel_string(rel));
            }
            !skip
        })
        .map(|rel| (src_cstorm.join(&rel), format!("CSTORM\\{}", rel_string(&rel))))
        .collect();
    if !skipped.is_empty() {
        r.notes.push(format!("left out {} of GOG's own files (its uninstaller, bookkeeping and leftovers, and saved games)", skipped.len()));
    }
    let extras: &[(&str, bool)] = if kind == SourceKind::Disc { &PRISTINE_EXTRAS } else { &[] };
    for &(rel, required) in extras {
        match find_rel_ci(root, rel) {
            Some(p) if p.is_file() => files.push((p, rel.replace('/', "\\"))),
            _ if required => return Err(Error::Unsupported(format!("{rel} is missing from the disc"))),
            _ => r.notes.push(format!("{} is not on this disc (optional, skipped)", rel.replace('/', "\\"))),
        }
    }
    let total: u64 = files.iter().map(|(p, _)| fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();
    let mut done = 0u64;
    let mut entries = Vec::with_capacity(files.len());
    for (src, rel) in &files {
        let dst = ctx.pristine.join(rel.replace('\\', "/"));
        let mut chunk = 0u64;
        let hex = ctx.copy_hashed(src, &dst, &mut |n| chunk += n)?;
        done += chunk;
        ctx.tell(done as f32 / total.max(1) as f32, rel);
        entries.push((rel.clone(), hex));
    }
    write_file(&manifest_path, manifest_text(&entries).as_bytes())?;
    r.notes.push(format!("copied {} files, {total} bytes", entries.len()));
    for (rel, hex) in &entries {
        if is_key_file(rel) {
            r.hashes_after.push((rel.clone(), hex.clone()));
        }
    }
    Ok(ctx.finish(r))
}

/// The update layer's manifest entries, or `None` when there is no layer. A layer folder with
/// no manifest is an error: it is not one Revival finished, so nothing in it is trusted.
fn layer_manifest(layer: &Path) -> Result<Option<Vec<(String, String)>>> {
    let m = layer.join(MANIFEST);
    match fs::read_to_string(&m) {
        Ok(text) => parse_manifest(&text).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if layer.exists() {
                Err(Error::Verify(format!("{} has no {MANIFEST}", layer.display())))
            } else {
                Ok(None)
            }
        }
        Err(e) => Err(Error::io(format!("reading {}", m.display()), e)),
    }
}

/// Whether the update layer is complete and untouched: its manifest lists exactly the kept
/// outputs of [`update::UPDATE_OUTPUTS`] with their recorded hashes, and every file still has
/// that hash.
fn layer_intact(layer: &Path) -> bool {
    let Ok(Some(entries)) = layer_manifest(layer) else { return false };
    let kept: Vec<_> = update::UPDATE_OUTPUTS.iter().filter(|o| o.keep).collect();
    entries.len() == kept.len()
        && kept.iter().all(|o| {
            entries.iter().any(|(p, h)| {
                p.eq_ignore_ascii_case(o.path)
                    && h == o.sha256
                    && hash_file(&layer.join(p.replace('\\', "/"))).ok().as_deref() == Some(o.sha256)
            })
        })
}

/// Take the update layer away: the files its manifest names, then the manifest, then the
/// folders left empty. A layer without a manifest (never one Revival finished, since the layer
/// is renamed into place last) is removed whole: it is inside Revival's own `pristine\`.
fn remove_layer(layer: &Path) -> Result<()> {
    if !layer.exists() {
        return Ok(());
    }
    let entries = match layer_manifest(layer) {
        Ok(Some(e)) => e,
        _ => return fs::remove_dir_all(layer).map_err(|e| Error::io(format!("removing {}", layer.display()), e)),
    };
    for (p, _) in &entries {
        let f = layer.join(p.replace('\\', "/"));
        match fs::remove_file(&f) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(format!("removing {}", f.display()), e)),
        }
    }
    fs::remove_file(layer.join(MANIFEST)).map_err(|e| Error::io(format!("removing {}", layer.display()), e))?;
    // Deepest folders first; a folder something else is still in stays.
    let mut dirs: Vec<PathBuf> = entries
        .iter()
        .filter_map(|(p, _)| Path::new(&p.replace('\\', "/")).parent().map(|d| layer.join(d)))
        .collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    dirs.dedup();
    for d in dirs.iter().chain(std::iter::once(&layer.to_path_buf())) {
        let _ = fs::remove_dir(d);
    }
    if layer.exists() {
        return Err(Error::Refused(format!(
            "{} holds files Revival did not put there, so it was left as it is. Please move them out and install again.",
            layer.display()
        )));
    }
    Ok(())
}

/// The progress line while Sierra's update downloads: "Downloading Sierra's update: 0.6 of
/// 1.5 MB".
pub fn download_detail(done: u64) -> String {
    let mb = |b: u64| b as f64 / 1_000_000.0;
    format!("Downloading Sierra's update: {:.1} of {:.1} MB", mb(done), mb(update::UPDATE_SIZE))
}

/// Step 3: Sierra's official 1.1 update. Only a failure to
/// write Revival's own files or a cancel stops the install; anything wrong with the update
/// itself leaves the 1.00 game and is reported as [`UpdateResult::Failed`].
fn step_update(ctx: &mut Ctx, plan: &Plan) -> Result<(StepReport, UpdateResult)> {
    let mut r = ctx.begin(3)?;
    let layer = ctx.layer();
    if !plan.official_update {
        if layer.exists() {
            remove_layer(&layer)?;
            r.notes.push("not ticked: Sierra's update from an earlier install was taken away".into());
        } else {
            r.notes.push("not ticked".into());
        }
        return Ok((ctx.finish(r), UpdateResult::NotAsked));
    }

    // The update is for the 1.00 disc only.
    let cstorm = ctx.pristine.join("CSTORM");
    let read = |name: &str| -> Result<Vec<u8>> {
        read_file(&find_ci(&cstorm, name).ok_or_else(|| Error::Unsupported(format!("{name} is missing")))?)
    };
    let disc = editions::identify(&read("CSTORM.exe")?, &read("CWARSDLL.DLL")?)?;
    if disc.id != UPDATE_FROM {
        remove_layer(&layer)?;
        r.notes.push(format!("ticked, but these files are {}: the update is for the English v1.00 disc, so it was not applied", disc.name));
        return Ok((ctx.finish(r), UpdateResult::NotNeeded(disc.name)));
    }
    if layer_intact(&layer) {
        r.notes.push(format!("kept Sierra's update from an earlier install (pristine\\{})", update::LAYER));
        return Ok((ctx.finish(r), UpdateResult::Applied));
    }
    remove_layer(&layer)?;

    let fail = |ctx: &mut Ctx, mut r: StepReport, msg: String, detail: String| -> Result<(StepReport, UpdateResult)> {
        ctx.log(logging::Level::Warn, &format!("Sierra's update: {detail}"));
        ctx.warn(&msg);
        r.notes.push(format!("not applied: {detail}"));
        Ok((ctx.finish(r), UpdateResult::Failed(msg)))
    };

    // Get the file.
    let Some(downloads) = fetch::downloads_dir() else {
        let f = fetch::Failure::Disk("%LOCALAPPDATA% is not set".into());
        return fail(ctx, r, f.message(), "%LOCALAPPDATA% is not set".into());
    };
    ctx.tell(0.0, &download_detail(0));
    let got = {
        let step = ctx.step;
        let cancel = ctx.cancel.clone();
        let progress = &mut *ctx.progress;
        let mut on_bytes = |n: u64| {
            progress(Progress {
                step,
                steps: STEP_NAMES.len() as u8,
                name: STEP_NAMES[usize::from(step) - 1],
                detail: download_detail(n),
                fraction: 0.7 * n as f32 / update::UPDATE_SIZE as f32,
                warning: None,
            });
        };
        fetch::obtain(&downloads, plan.update_file.as_deref(), cancel.as_deref(), &mut on_bytes)
    };
    let (file, route) = match got {
        Ok(v) => v,
        Err(fetch::Failure::Cancelled) => {
            ctx.check_cancel()?;
            return Err(Error::Refused(fetch::Failure::Cancelled.message()));
        }
        Err(f) => {
            let m = f.message();
            return fail(ctx, r, m.clone(), m);
        }
    };
    r.notes.push(match route {
        fetch::Route::Own => format!("used the player's own file, copied to {}", file.display()),
        fetch::Route::Kept => format!("used the file kept from an earlier download, {}", file.display()),
        fetch::Route::Downloaded => format!("downloaded {} to {}", update::UPDATE_URL, file.display()),
    });

    // Check the inputs, then apply in memory.
    ctx.tell(0.7, "Checking the file");
    let archive = read_file(&file)?;
    let applied = (|| -> Result<Vec<update::Produced>> {
        let cy1 = read("CYBDATA1.RBX")?;
        if cy1.len() as u64 != disc.cybdata1_size || editions::sha256_hex(&cy1) != disc.cybdata1_sha256 {
            return Err(Error::Verify("CYBDATA1.RBX is not the English v1.00 disc's".into()));
        }
        drop(cy1);
        ctx.tell(0.75, "Reading the update");
        let step = ctx.step;
        let progress = &mut *ctx.progress;
        let mut done = 0usize;
        let n = update::UPDATE_OUTPUTS.iter().filter(|o| o.keep).count();
        update::apply(&archive, &mut |name| read(name), &mut |name| {
            progress(Progress {
                step,
                steps: STEP_NAMES.len() as u8,
                name: STEP_NAMES[usize::from(step) - 1],
                detail: format!("Applying the update: {name}"),
                fraction: 0.75 + 0.2 * done as f32 / n as f32,
                warning: None,
            });
            done += 1;
        })
    })();
    let produced = match applied {
        Ok(p) => p,
        Err(e) => {
            let msg = format!(
                "Sierra's update could not be applied to these game files ({e}), so the game is being installed without it. Details are in the log."
            );
            return fail(ctx, r, msg, e.to_string());
        }
    };

    // Keep the result as a second untouched layer, renamed into place last.
    ctx.tell(0.95, "Keeping the updated files");
    let tmp = ctx.pristine.join(format!("{}.part", update::LAYER));
    if tmp.exists() {
        fs::remove_dir_all(&tmp).map_err(|e| Error::io(format!("removing {}", tmp.display()), e))?;
    }
    let mut entries = Vec::with_capacity(produced.len());
    for p in &produced {
        write_file(&tmp.join(p.path.replace('\\', "/")), &p.bytes)?;
        let hex = editions::sha256_hex(&p.bytes);
        if is_key_file(p.path) || p.path.eq_ignore_ascii_case("CYBDATA1.RBX") {
            r.hashes_after.push((format!("{}\\{}", update::LAYER, p.path), hex.clone()));
        }
        entries.push((p.path.to_string(), hex));
    }
    write_file(&tmp.join(MANIFEST), manifest_text(&entries).as_bytes())?;
    fs::rename(&tmp, &layer).map_err(|e| Error::io(format!("renaming {} to {}", tmp.display(), layer.display()), e))?;
    r.notes.push(format!("applied: {} files in pristine\\{} (Sierra's SIGSINST.EXE is never decoded)", entries.len(), update::LAYER));
    Ok((ctx.finish(r), UpdateResult::Applied))
}

/// Before the pristine copy is replaced: take away the game-folder files that are still exact
/// copies of the old copy's files (disc layer, `entries`, and update layer), so files of the old
/// source are not mistaken for the player's afterwards; and forget the old sound-fix record, so
/// the new source's archives are fixed from scratch. Patched files differ from their originals
/// and are rebuilt by name; anything else the player or the game wrote stays.
fn forget_old_copy(ctx: &mut Ctx, entries: &[(String, String)], r: &mut StepReport) {
    let mut old: Vec<(String, String)> = entries
        .iter()
        .filter_map(|(p, h)| p.strip_prefix("CSTORM\\").map(|g| (g.to_string(), h.clone())))
        .collect();
    if let Ok(Some(layer)) = layer_manifest(&ctx.layer()) {
        old.extend(layer);
    }
    let mut gone = 0;
    for (g, h) in &old {
        let path = ctx.game.join(g.replace('\\', "/"));
        if hash_file(&path).ok().as_ref() == Some(h) && fs::remove_file(&path).is_ok() {
            gone += 1;
        }
    }
    // Folders the old copy's files were in, left empty.
    for d in dirs_of(&old.iter().map(|(g, _)| g.clone()).collect::<Vec<_>>()) {
        let _ = fs::remove_dir(ctx.game.join(d.replace('\\', "/")));
    }
    let _ = fs::remove_file(ctx.dest.join(AUDIO_RECORD));
    if gone > 0 {
        r.notes.push(format!("took away {gone} unchanged files of the old copy from the game folder"));
    }
}

/// The folders of `\`-separated relative paths, deepest first.
fn dirs_of(paths: &[String]) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    for p in paths {
        let mut d = p.as_str();
        while let Some(i) = d.rfind('\\') {
            d = &d[..i];
            if !dirs.iter().any(|x| x.eq_ignore_ascii_case(d)) {
                dirs.push(d.to_string());
            }
        }
    }
    dirs.sort_by_key(|d| std::cmp::Reverse(d.matches('\\').count()));
    dirs
}

/// The files whose hashes are worth repeating in the install log (the whole list is in the
/// manifest).
fn is_key_file(rel: &str) -> bool {
    let n = rel.rsplit('\\').next().unwrap_or(rel).to_ascii_uppercase();
    matches!(n.as_str(), "CSTORM.EXE" | "CWARSDLL.DLL" | "CYBDATA2.RBX" | "CYBDATA3.RBX" | "CYBDATA4.RBX")
}

/// Step 4: identify the edition from the effective CSTORM.exe and CWARSDLL.DLL (the update
/// layer's when there is one).
fn step_identify(ctx: &mut Ctx, kind: SourceKind) -> Result<(StepReport, Edition)> {
    let mut r = ctx.begin(4)?;
    let exe_p = ctx.effective("CSTORM.exe").ok_or_else(|| Error::Unsupported("CSTORM.exe is missing".into()))?;
    let dll_p = ctx.effective("CWARSDLL.DLL").ok_or_else(|| Error::Unsupported("CWARSDLL.DLL is missing".into()))?;
    let exe = read_file(&exe_p)?;
    let dll = read_file(&dll_p)?;
    let label = |p: &Path| p.strip_prefix(&ctx.pristine).map(rel_string).unwrap_or_else(|_| p.display().to_string());
    r.hashes_before.push((label(&exe_p), editions::sha256_hex(&exe)));
    r.hashes_before.push((label(&dll_p), editions::sha256_hex(&dll)));
    let e = match editions::identify(&exe, &dll) {
        Ok(e) => e,
        Err(_) if kind == SourceKind::GogFolder => {
            return Err(Error::Refused(UNKNOWN_GOG.to_string()));
        }
        Err(e) => return Err(e),
    };
    r.notes.push(format!("edition {} ({})", e.id, e.name));
    Ok((ctx.finish(r), e))
}

/// Hashes of the archives the audio and picture steps wrote, from `<dest>\audio-fix.sha256`.
fn audio_record(dest: &Path) -> BTreeMap<String, String> {
    fs::read_to_string(dest.join(AUDIO_RECORD))
        .ok()
        .and_then(|t| parse_manifest(&t).ok())
        .map(|v| v.into_iter().map(|(p, h)| (p.to_ascii_uppercase(), h)).collect())
        .unwrap_or_default()
}

/// Step 5: rebuild `game\` from `pristine\CSTORM\` with the update layer on top. Files the pristine copy also holds are
/// replaced, except an archive whose hash equals its recorded output in `audio-fix.sha256` (it
/// is kept, so the fix need not run again). Every other file is kept and named in the notes:
/// which files the game writes for saved games is not known, so
/// nothing the game may have written is ever deleted. Then the Cybrid pictures are fitted
/// ([`fit_pictures`]).
fn step_game_folder(ctx: &mut Ctx, e: &Edition) -> Result<StepReport> {
    let mut r = ctx.begin(5)?;
    let src = ctx.pristine.join("CSTORM");
    let disc: Vec<String> = walk(&src)?.iter().map(|p| rel_string(p)).collect();
    let layer_files = layer_manifest(&ctx.layer())?.map(|v| v.into_iter().map(|(p, _)| p).collect::<Vec<_>>()).unwrap_or_default();
    // Each game file and where it comes from: the disc's, with the update layer's on top (a
    // name both hold keeps the disc's spelling, so Windows sees one file).
    let mut from: BTreeMap<String, (String, PathBuf)> = BTreeMap::new();
    for rel in &disc {
        from.insert(rel.to_ascii_lowercase(), (rel.clone(), src.join(rel.replace('\\', "/"))));
    }
    for rel in &layer_files {
        let path = ctx.layer().join(rel.replace('\\', "/"));
        from.entry(rel.to_ascii_lowercase())
            .and_modify(|e| e.1 = path.clone())
            .or_insert_with(|| (rel.clone(), path.clone()));
    }
    if !layer_files.is_empty() {
        r.notes.push(format!("Sierra's 1.1 update on top: {} files from pristine\\{}", layer_files.len(), update::LAYER));
    }
    let pristine: Vec<String> = from.values().map(|(rel, _)| rel.clone()).collect();
    let game_files: Vec<String> = if ctx.game.is_dir() { walk(&ctx.game)?.iter().map(|p| rel_string(p)).collect() } else { Vec::new() };
    let (mut replace, keep) = split_game_files(&game_files, &pristine);
    // CSTORM.SET is the game's own settings record: a copy shipped with the files (GOG's) only
    // seeds a game folder that has none, so the player's choices survive every rebuild.
    let mut keep = keep;
    replace.retain(|g| {
        let seed_only = g.eq_ignore_ascii_case("CSTORM.SET");
        if seed_only {
            keep.push(g.clone());
        }
        !seed_only
    });
    // A file Sierra's update put here that no layer supplies any more (the box was unticked on
    // this install) is taken away, but only when it is still byte for byte Sierra's.
    keep.retain(|g| {
        let Some(o) = update::output(g) else { return true };
        let path = ctx.game.join(g.replace('\\', "/"));
        if hash_file(&path).ok().as_deref() == Some(o.sha256) && fs::remove_file(&path).is_ok() {
            r.notes.push(format!("took away {g} from Sierra's update"));
            false
        } else {
            true
        }
    });
    if let Ok(doc) = fs::read_dir(ctx.game.join("DOC")) {
        if doc.count() == 0 {
            let _ = fs::remove_dir(ctx.game.join("DOC"));
        }
    }
    if !keep.is_empty() {
        r.notes.push(format!("kept {} files the game or Revival wrote: {}", keep.len(), keep.join(", ")));
    }
    let record = audio_record(&ctx.dest);
    let mut kept_audio = HashSet::new();
    for g in &replace {
        let path = ctx.game.join(g.replace('\\', "/"));
        if let Some(h) = record.get(&g.to_ascii_uppercase()) {
            if hash_file(&path).ok().as_ref() == Some(h) {
                kept_audio.insert(g.to_ascii_uppercase());
                let what = if g.eq_ignore_ascii_case(PICTURE_ARCHIVE) { "the fitted Cybrid pictures" } else { "the sound fix" };
                r.notes.push(format!("kept {g}: it already holds {what}"));
                continue;
            }
        }
        fs::remove_file(&path).map_err(|e| Error::io(format!("removing {}", path.display()), e))?;
    }
    let total = pristine.len().max(1);
    for (i, (rel, from_path)) in from.values().enumerate() {
        if kept_audio.contains(&rel.to_ascii_uppercase()) {
            continue;
        }
        if rel.eq_ignore_ascii_case("CSTORM.SET") && keep.iter().any(|k| k.eq_ignore_ascii_case(rel)) {
            continue;
        }
        let dst = ctx.game.join(rel.replace('\\', "/"));
        let hex = ctx.copy_hashed(from_path, &dst, &mut |_| {})?;
        if is_key_file(rel) {
            r.hashes_after.push((rel.clone(), hex));
        }
        ctx.tell((i + 1) as f32 / total as f32, rel);
    }
    r.notes.push(format!("{} game files in place", pristine.len()));
    fit_pictures(ctx, e, &mut r)?;
    Ok(ctx.finish(r))
}

/// Part of step 5: the nine Cybrid picture sets in the game folder's `CYBDATA1.RBX` fitted to the
/// 80 x 80 cell (the Cybrid ring pictures; [`picture::fit_cybdata1`]), made from
/// the edition's final archive (the update layer's when Sierra's update is applied, else the
/// disc's or GOG's), which is never changed. Always applied, whatever the Cybrid choices say. A
/// game-folder archive already equal to the edition's pinned fitted archive is skipped;
/// otherwise the output must equal that pin, and its hash is recorded in `audio-fix.sha256`
/// beside the sound archives', so a rebuild keeps it. A set that cannot be fitted stops the
/// step with the file's name, before anything is written.
fn fit_pictures(ctx: &mut Ctx, e: &Edition, r: &mut StepReport) -> Result<()> {
    let name = PICTURE_ARCHIVE;
    let pin = e.cybdata1_fitted_sha256.as_str();
    if pin.is_empty() {
        return Err(Error::Unsupported(format!("the fitted Cybrid pictures of {name} are not recorded for {}", e.id)));
    }
    let mut record = audio_record(&ctx.dest);
    let dst = find_ci(&ctx.game, name).unwrap_or_else(|| ctx.game.join(name));
    if hash_file(&dst).ok().as_deref() == Some(pin) {
        r.notes.push(format!("{name} already holds the fitted Cybrid pictures; skipped"));
    } else {
        ctx.tell(1.0, "Fitting the Cybrid pictures");
        let src = ctx.effective(name).ok_or_else(|| Error::Unsupported(format!("{name} is missing")))?;
        let bytes = read_file(&src)?;
        r.hashes_before.push((name.to_string(), editions::sha256_hex(&bytes)));
        let (fitted, changed) = picture::fit_cybdata1(&bytes).map_err(|err| match err {
            Error::Format(m) => Error::Format(format!("{name}: {m}")),
            other => other,
        })?;
        drop(bytes);
        let hex = editions::sha256_hex(&fitted);
        if hex != pin {
            return Err(Error::Verify(format!(
                "{name} with the fitted Cybrid pictures has fingerprint {hex}, expected {pin} for {}",
                e.id
            )));
        }
        write_file(&dst, &fitted)?;
        r.notes.push(format!("{name}: {changed} Cybrid picture sets fitted to the 80 x 80 cell, {} bytes", fitted.len()));
        r.hashes_after.push((name.to_string(), hex));
    }
    record.insert(name.to_string(), pin.to_string());
    let entries: Vec<(String, String)> = record.into_iter().collect();
    write_file(&ctx.dest.join(AUDIO_RECORD), manifest_text(&entries).as_bytes())
}

/// Patch one PE file from the pristine copy with the table `table_file`, selecting with
/// `select`, and neutralise relocations over the patched bytes. Returns the bytes and notes.
fn patched_pe(pristine_file: &Path, table_file: &str, select: &dyn Fn(&Patch) -> bool) -> Result<(Vec<u8>, Vec<String>)> {
    let mut bytes = read_file(pristine_file)?;
    let table = patch::load(table_text(table_file)?)?;
    let pe = Pe::parse(&bytes)?;
    let applied = patch::apply(&pe, &mut bytes, &table, select)?;
    let relocs = pe.neutralise_relocs(&mut bytes, &patch::ranges(&table, select))?;
    Ok((bytes, vec![format!("applied {} from {table_file}; {relocs} relocation entries neutralised", applied.join(", "))]))
}

/// Step 6: the save/load fix in CWARSDLL.DLL (every non-optional patch in the edition's DLL
/// table).
fn step_dll(ctx: &mut Ctx, e: &Edition) -> Result<StepReport> {
    let mut r = ctx.begin(6)?;
    let src = ctx.effective("CWARSDLL.DLL").ok_or_else(|| Error::Unsupported("CWARSDLL.DLL is missing".into()))?;
    r.hashes_before.push(("CWARSDLL.DLL".into(), hash_file(&src)?));
    let (bytes, notes) = patched_pe(&src, &e.dll_patches, &|p: &Patch| !p.optional)?;
    write_file(&ctx.game.join("CWARSDLL.DLL"), &bytes)?;
    r.notes.extend(notes);
    r.hashes_after.push(("CWARSDLL.DLL".into(), editions::sha256_hex(&bytes)));
    Ok(ctx.finish(r))
}

/// Step 7: the audio fix for CYBDATA2/3/4.RBX, from the pristine archives. An archive already
/// at the fixed size is skipped. The output hashes are recorded in `audio-fix.sha256`.
fn step_audio(ctx: &mut Ctx, e: &Edition) -> Result<StepReport> {
    let mut r = ctx.begin(7)?;
    let mut record = audio_record(&ctx.dest);
    let targets = [(2, e.cybdata2_patched_size), (3, e.cybdata3_patched_size), (4, e.cybdata4_patched_size)];
    for (i, (n, expected)) in targets.into_iter().enumerate() {
        ctx.check_cancel()?;
        let name = format!("CYBDATA{n}.RBX");
        ctx.tell(i as f32 / 3.0, &name);
        if expected == 0 {
            return Err(Error::Unsupported(format!("the fixed size of {name} is not recorded for {}", e.id)));
        }
        let dst = ctx.game.join(&name);
        if fs::metadata(&dst).map(|m| m.len()).ok() == Some(expected) {
            r.notes.push(format!("{name} already has the fixed size ({expected} bytes); skipped"));
            continue;
        }
        let src = ctx.effective(&name).ok_or_else(|| Error::Unsupported(format!("{name} is missing")))?;
        let bytes = read_file(&src)?;
        r.hashes_before.push((name.clone(), editions::sha256_hex(&bytes)));
        let (fixed, converted) = fix_audio_archive(&bytes, expected).map_err(|err| match err {
            Error::Verify(m) => Error::Verify(format!("{name}: {m}")),
            other => other,
        })?;
        drop(bytes);
        write_file(&dst, &fixed)?;
        let hex = editions::sha256_hex(&fixed);
        r.notes.push(format!("{name}: {converted} sounds decoded to PCM, {} bytes", fixed.len()));
        r.hashes_after.push((name.clone(), hex.clone()));
        record.insert(name.to_ascii_uppercase(), hex);
    }
    let entries: Vec<(String, String)> = record.into_iter().collect();
    write_file(&ctx.dest.join(AUDIO_RECORD), manifest_text(&entries).as_bytes())?;
    Ok(ctx.finish(r))
}

/// Step 8: CSTORM.exe rebuilt from the pristine copy: the edition's table (P1; P3 with the
/// colour-cycling fix; P5 with ripped music), relocations neutralised, then the picture-fit
/// cave and the import of `CSFIT.DLL` (sharp or smoothed by `opts.smooth`), and `CSFIT.DLL`
/// itself written beside the game, on every rebuild.
fn step_exe(ctx: &mut Ctx, e: &Edition, opts: &GameOptions) -> Result<StepReport> {
    let mut r = ctx.begin(8)?;
    let src = ctx.effective("CSTORM.exe").ok_or_else(|| Error::Unsupported("CSTORM.exe is missing".into()))?;
    r.hashes_before.push(("CSTORM.exe".into(), hash_file(&src)?));
    let o = *opts;
    let (mut bytes, notes) = patched_pe(&src, &e.exe_patches, &move |p: &Patch| exe_patch_selected(p, &o))?;
    let map = cave::EngineMap::from_table(&patch::load(table_text(&e.exe_patches)?)?)?;
    cave::apply(&mut bytes, opts.smooth, opts.cybrids_for_sale, opts.cybrid_refit, &map)?;
    r.notes.extend(notes);
    let look = if opts.smooth { "smoothed" } else { "sharp" };
    r.notes.push(format!("picture: fit, {look} (code cave section {}, imports {})", cave::SECTION_NAME, cave::DLL_NAME));
    let shop = if opts.cybrids_for_sale { "on" } else { "off" };
    let parts = if opts.cybrid_refit && opts.cybrids_for_sale { "refit (battery locked)" } else { "locked" };
    r.notes.push(format!("Cybrid defeat record on; Cybrids for sale {shop}; a player's Cybrid parts {parts}"));
    // The executable imports the helper, so it is written with every rebuild of the executable.
    let (dll, from) = csfit_bytes()?;
    write_file(&ctx.game.join(cave::DLL_NAME), &dll)?;
    r.notes.push(format!("{} {from}", cave::DLL_NAME));
    // The mod layer, last, so its record holds the hash of the finished program.
    let loader = modlayer_bytes()?;
    if loader.is_some() {
        modlayer::add_loader(&mut bytes)?;
    }
    write_file(&ctx.game.join("CSTORM.exe"), &bytes)?;
    let exe_hash = editions::sha256_hex(&bytes);
    r.hashes_after.push(("CSTORM.exe".into(), exe_hash.clone()));
    r.hashes_after.push((cave::DLL_NAME.into(), editions::sha256_hex(&dll)));
    let mods = if loader.is_some() { modlayer_mods()? } else { Vec::new() };
    let (notes, hashes) = write_mod_layer(&ctx.game, &e.id, &exe_hash, loader.as_ref().map(|(b, from)| (b.as_slice(), *from)), &mods)?;
    r.notes.extend(notes);
    r.hashes_after.extend(hashes);
    Ok(ctx.finish(r))
}

/// The mod loader's bytes, when this build of Revival carries the mod layer:
/// embedded when it was built with `resources/injector.dll` (tools/build-modlayer.sh puts it
/// there). A build without it has no mod layer and returns `None`; unlike [`csfit_bytes`] it
/// never looks beside the launcher, so a file dropped there can never be installed as the loader.
/// Host tests only (never the Windows launcher): the file `CYBERSTORM_MODLAYER` names, so the
/// real-game tests can build a game with the loader.
pub fn modlayer_bytes() -> Result<Option<(Vec<u8>, &'static str)>> {
    if let Some(b) = MODLAYER_EMBEDDED {
        return Ok(Some((b.to_vec(), "built into Revival")));
    }
    #[cfg(not(windows))]
    if let Some(p) = std::env::var_os("CYBERSTORM_MODLAYER") {
        let b = read_file(Path::new(&p))?;
        if !b.starts_with(b"MZ") {
            return Err(Error::Format(format!("{} is not a Windows DLL", Path::new(&p).display())));
        }
        return Ok(Some((b, "read from the file CYBERSTORM_MODLAYER names (a test build)")));
    }
    Ok(None)
}

/// The mods this build installs with the loader: each embedded
/// description, read and checked, with its DLL. Empty in a build without the mod layer.
pub fn modlayer_mods() -> Result<Vec<(modlayer::Description, Vec<u8>)>> {
    MODS_EMBEDDED
        .iter()
        .map(|(text, dll)| {
            let d = modlayer::Description::parse(text)?;
            if !dll.starts_with(b"MZ") {
                return Err(Error::Format(format!("the mod {} built into Revival is not a Windows DLL", d.name)));
            }
            Ok((d, dll.to_vec()))
        })
        .collect()
}

/// The mod layer's files in `game` after step 8 wrote the program whose SHA-256 is `exe_hash`
/// (the mod layer). With a loader (its bytes and where they came from): `injector.dll`, each mod
/// as `mods\<name>.dll`, and Revival's record naming the edition, the program's hash and each
/// mod with its DLL's hash, in the order given. Without one: the loader and the record are taken
/// away. Either way a mod DLL the previous record named and the new one does not is deleted; any
/// other file in `mods\` is the player's and is kept, and `settings.toml` is never touched.
/// Returns the step's notes and the hashes of what it wrote.
pub fn write_mod_layer(
    game: &Path,
    edition: &str,
    exe_hash: &str,
    loader: Option<(&[u8], &str)>,
    mods: &[(modlayer::Description, Vec<u8>)],
) -> Result<(Vec<String>, Vec<(String, String)>)> {
    let (mut notes, mut hashes) = (Vec::new(), Vec::new());
    let mods_dir = game.join(modlayer::MODS_DIR);
    let record_path = mods_dir.join(modlayer::RECORD_FILE);
    let before = fs::read_to_string(&record_path).map(|t| modlayer::record_mods(&t)).unwrap_or_default();
    let mut installed: Vec<modlayer::InstalledMod> = Vec::new();
    if let Some((loader, from)) = loader {
        // Every name is checked before anything is written (record_text checks it again).
        for (d, _) in mods {
            if !modlayer::is_mod_name(&d.name) || installed.iter().any(|m| m.name == d.name) {
                return Err(Error::Format(format!("{:?} cannot be installed as a mod", d.name)));
            }
            installed.push(modlayer::InstalledMod { name: d.name.clone(), sha256: String::new() });
        }
        write_file(&game.join(modlayer::LOADER_DLL), loader)?;
        fs::create_dir_all(&mods_dir).map_err(|err| Error::io(format!("creating {}", mods_dir.display()), err))?;
        for ((d, dll), m) in mods.iter().zip(installed.iter_mut()) {
            write_file(&mods_dir.join(format!("{}.dll", d.name)), dll)?;
            m.sha256 = editions::sha256_hex(dll);
            hashes.push((format!("{}\\{}.dll", modlayer::MODS_DIR, d.name), m.sha256.clone()));
        }
        let record = modlayer::record_text(edition, exe_hash, &installed)?;
        write_file(&record_path, record.as_bytes())?;
        let list = if installed.is_empty() { "no mods installed".to_string() } else { format!("mods installed: {}", installed.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", ")) };
        notes.push(format!(
            "mod layer: {} {from}; imported in section {}, stack reserve {} KB; {list}",
            modlayer::LOADER_DLL,
            modlayer::SECTION_NAME,
            modlayer::STACK_RESERVE / 1024
        ));
        hashes.insert(0, (modlayer::LOADER_DLL.into(), editions::sha256_hex(loader)));
    } else {
        // This build has no mod layer: the program does not import the loader, so a loader and
        // record left by a build that had one are taken away (never a mod's settings).
        for stale in [game.join(modlayer::LOADER_DLL), record_path.clone()] {
            if stale.is_file() && fs::remove_file(&stale).is_ok() {
                notes.push(format!("took away {} (this Revival has no mod layer)", stale.display()));
            }
        }
    }
    // A mod Revival installed before and does not install now: its DLL goes.
    for name in before.iter().filter(|n| !installed.iter().any(|m| m.name == **n)) {
        let stale = mods_dir.join(format!("{name}.dll"));
        if stale.is_file() && fs::remove_file(&stale).is_ok() {
            notes.push(format!("took away the mod {name} (this Revival no longer installs it)"));
        }
    }
    if loader.is_none() {
        let _ = fs::remove_dir(&mods_dir);
    }
    Ok((notes, hashes))
}

/// CSFIT.DLL's bytes: embedded in the launcher when it was built with `resources/CSFIT.DLL`
/// (tools/build-csfit.sh puts it there), else read from beside the launcher executable or from
/// a `csfit\CSFIT.DLL` up to three folders above it (a development build run from
/// `target\<triple>\release\`, finding `target\csfit\CSFIT.DLL`). Errors when none is there:
/// the rebuilt game cannot start without it.
pub fn csfit_bytes() -> Result<(Vec<u8>, &'static str)> {
    if let Some(b) = CSFIT_EMBEDDED {
        return Ok((b.to_vec(), "built into Revival"));
    }
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let mut candidates = Vec::new();
    if let Some(d) = &exe_dir {
        candidates.push(d.join(cave::DLL_NAME));
        for up in d.ancestors().skip(1).take(3) {
            candidates.push(up.join("csfit").join(cave::DLL_NAME));
        }
    }
    // Host tests only (never the Windows launcher): newer cargo builds test programs deep under
    // target/<profile>/build/, out of reach of the walk above, so also look in this crate's own
    // target/csfit/, where tools/build-csfit.sh leaves the DLL.
    #[cfg(not(windows))]
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("csfit").join(cave::DLL_NAME));
    for p in candidates {
        if p.is_file() {
            let b = read_file(&p)?;
            if !b.starts_with(b"MZ") {
                return Err(Error::Format(format!("{} is not a Windows DLL", p.display())));
            }
            return Ok((b, "read from a file next to Revival (this build does not have it built in)"));
        }
    }
    Err(Error::Unsupported(format!(
        "the game needs {}, which this build of Revival does not include; use a complete release",
        cave::DLL_NAME
    )))
}

/// WINMX.DLL's bytes: embedded in the launcher when it was built with `resources/WINMX.DLL`,
/// else read from beside the launcher executable. Errors when neither is there.
pub fn winmx_bytes() -> Result<(Vec<u8>, &'static str)> {
    if let Some(b) = WINMX_EMBEDDED {
        return Ok((b.to_vec(), "built into Revival"));
    }
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("WINMX.DLL")));
    match beside {
        Some(p) if p.is_file() => {
            let b = read_file(&p)?;
            if !b.starts_with(b"MZ") {
                return Err(Error::Format("WINMX.DLL beside Revival is not a Windows DLL".into()));
            }
            Ok((b, "read from beside Revival (this build does not have it built in)"))
        }
        _ => Err(Error::Unsupported(
            "music from the CD needs WINMX.DLL, which this build of Revival does not include; set Music to Off or use a complete release".into(),
        )),
    }
}

/// Step 9: music. With ripped tracks: rip any `TrackNN.ogg` not already in `game\Music\` (from
/// the disc, or copy `Music\*.ogg` / encode `Music\*.wav` from a folder source), then write
/// WINMX.DLL and WINMX.ini. With music off: remove WINMX.DLL and WINMX.ini (the ripped tracks
/// are kept for later). `source` is `None` on a rebuild, which never rips.
fn step_music(ctx: &mut Ctx, opts: &GameOptions, source: Option<&Source>) -> Result<StepReport> {
    let mut r = ctx.begin(9)?;
    let music = ctx.game.join("Music");
    if opts.music == Music::Off {
        for f in ["WINMX.DLL", "WINMX.ini"] {
            if let Some(p) = find_ci(&ctx.game, f) {
                fs::remove_file(&p).map_err(|e| Error::io(format!("removing {}", p.display()), e))?;
                r.notes.push(format!("music is off: removed {f}"));
            }
        }
        r.notes.push("music is off".into());
        return Ok(ctx.finish(r));
    }
    match source {
        // A drive that cannot read audio (a disc image mounted as a drive, a worn disc, a drive
        // without raw audio reads) must not stop the install: the game runs without music,
        // and the note and the log say why. A cancel still stops everything.
        Some(Source::Drive(l)) => {
            if let Err(e) = rip_disc(ctx, *l, &music, &mut r) {
                ctx.check_cancel()?;
                r.notes.push(format!("the music could not be read from the disc ({e}); the game will play without it"));
                ctx.log(logging::Level::Warn, &format!("music rip failed: {e}"));
            }
        }
        Some(Source::Folder(root)) => copy_folder_music(ctx, root, &music, &mut r)?,
        None => {}
    }
    let have = music_track_count(&ctx.game);
    if have == 0 {
        r.notes.push("no music tracks are in game\\Music; the game will play without music".into());
        ctx.log(logging::Level::Warn, "no music tracks in game\\Music");
    } else {
        r.notes.push(format!("{have} music tracks in game\\Music"));
    }
    let (dll, from) = winmx_bytes()?;
    write_file(&ctx.game.join("WINMX.DLL"), &dll)?;
    r.notes.push(format!("WINMX.DLL {from}"));
    r.hashes_after.push(("WINMX.DLL".into(), editions::sha256_hex(&dll)));
    let ini = winmx_ini(opts.music_volume);
    write_file(&ctx.game.join("WINMX.ini"), ini.as_bytes())?;
    r.hashes_after.push(("WINMX.ini".into(), editions::sha256_hex(ini.as_bytes())));
    Ok(ctx.finish(r))
}

/// Copy `Music\*.ogg` and encode `Music\*.wav` (16-bit PCM) from a folder source.
fn copy_folder_music(ctx: &mut Ctx, root: &Path, music: &Path, r: &mut StepReport) -> Result<()> {
    let Some(src) = find_ci(root, "Music") else {
        r.notes.push("the source folder has no Music folder; nothing to rip from a folder".into());
        return Ok(());
    };
    for entry in fs::read_dir(&src).map_err(|e| Error::io(format!("listing {}", src.display()), e))?.flatten() {
        ctx.check_cancel()?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".ogg") {
            let hex = ctx.copy_hashed(&entry.path(), &music.join(&name), &mut |_| {})?;
            r.hashes_after.push((format!("Music\\{name}"), hex));
        } else if lower.ends_with(".wav") {
            let out_name = format!("{}.ogg", &name[..name.len() - 4]);
            if music.join(&out_name).is_file() {
                r.notes.push(format!("Music\\{out_name} already there; {name} not encoded again"));
                continue;
            }
            ctx.tell(0.5, &name);
            let bytes = read_file(&entry.path())?;
            let (ch, rate, data) = parse_wav(&bytes)?;
            let ogg = encode_music(data, ch, rate)?;
            write_file(&music.join(&out_name), &ogg)?;
            r.hashes_after.push((format!("Music\\{out_name}"), editions::sha256_hex(&ogg)));
        }
    }
    Ok(())
}

#[cfg(windows)]
fn encode_music(pcm_le: &[u8], channels: u16, rate: u32) -> Result<Vec<u8>> {
    crate::vorbis::encode(&crate::vorbis::samples_from_le_bytes(pcm_le), channels, rate, MUSIC_QUALITY)
}

#[cfg(not(windows))]
fn encode_music(_pcm_le: &[u8], _channels: u16, _rate: u32) -> Result<Vec<u8>> {
    Err(Error::Unsupported("Vorbis encoding is built only into the Windows build of Revival".into()))
}

/// Rip every audio track on the disc in drive `letter` whose `TrackNN.ogg` is not already in
/// `music`, encoding each to Ogg Vorbis at [`MUSIC_QUALITY`].
#[cfg(windows)]
fn rip_disc(ctx: &mut Ctx, letter: char, music: &Path, r: &mut StepReport) -> Result<()> {
    use crate::cdrom;
    let toc = cdrom::toc(letter)?;
    let tracks: Vec<(cdrom::Track, u32)> = cdrom::track_lengths(&toc).into_iter().filter(|(t, _)| !t.is_data).collect();
    if tracks.is_empty() {
        r.notes.push("the disc has no audio tracks".into());
        return Ok(());
    }
    let n = tracks.len();
    for (i, (t, sectors)) in tracks.iter().enumerate() {
        ctx.check_cancel()?;
        let name = track_file_name(t.number);
        if music.join(&name).is_file() {
            r.notes.push(format!("Music\\{name} already ripped"));
            continue;
        }
        let label = format!("track {} of {}", i + 1, n);
        ctx.tell(i as f32 / n as f32, &format!("reading {label}"));
        let step = ctx.step;
        let progress = &mut *ctx.progress;
        let mut on_chunk = |done: u32, total: u32| {
            progress(Progress {
                step,
                steps: STEP_NAMES.len() as u8,
                name: STEP_NAMES[usize::from(step) - 1],
                detail: format!("reading {label}"),
                fraction: (i as f32 + 0.8 * done as f32 / total.max(1) as f32) / n as f32,
                warning: None,
            });
        };
        let raw = cdrom::read_audio(letter, t.start_lba, *sectors, &mut on_chunk)?;
        ctx.tell((i as f32 + 0.8) / n as f32, &format!("encoding {label}"));
        let ogg = encode_music(&raw, 2, 44_100)?;
        write_file(&music.join(&name), &ogg)?;
        r.notes.push(format!("ripped track {} ({sectors} sectors) to Music\\{name}", t.number));
        r.hashes_after.push((format!("Music\\{name}"), editions::sha256_hex(&ogg)));
    }
    Ok(())
}

#[cfg(not(windows))]
fn rip_disc(_ctx: &mut Ctx, _letter: char, _music: &Path, _r: &mut StepReport) -> Result<()> {
    Err(Error::Unsupported("reading CD audio is built only into the Windows build of Revival".into()))
}

/// Step 10: `game\CSTORM.SET` ([`cstorm_set_for`], starting from an existing valid record).
fn step_settings_file(ctx: &mut Ctx, opts: &GameOptions) -> Result<StepReport> {
    let mut r = ctx.begin(10)?;
    let path = ctx.game.join("CSTORM.SET");
    let existing = fs::read(&path).ok();
    if let Some(b) = &existing {
        r.hashes_before.push(("CSTORM.SET".into(), editions::sha256_hex(b)));
        r.notes.push(if b.len() == cstorm_set::LEN {
            "started from the existing CSTORM.SET".to_string()
        } else {
            format!("the existing CSTORM.SET was {} bytes, not {}; started from the defaults", b.len(), cstorm_set::LEN)
        });
    } else {
        r.notes.push("started from the game's defaults".into());
    }
    let set = cstorm_set_for(existing.as_deref(), opts);
    write_file(&path, set.to_bytes())?;
    r.hashes_after.push(("CSTORM.SET".into(), editions::sha256_hex(set.to_bytes())));
    Ok(ctx.finish(r))
}

/// Step 11: the help files. `game\MANUAL\` first matches `pristine\CSTORM\MANUAL\` (step 5
/// copied it; any file missing or of a different size is copied again; GOG has none, so the
/// folder is created). Then, when this build carries the offline help: a 16-bit
/// `MVIEWER2.EXE` there (the disc's viewer, which Windows 10 and 11 cannot run) is renamed
/// `MVIEWER2.EXE.orig`, unless that name already exists (a rebuild: step 5 put the disc's
/// viewer back, and it is simply replaced); the [`HELP_FILES`] are written, Revival's help
/// opener under the name the game runs; and any `Zone.Identifier` mark on the help file is
/// deleted, so Windows cannot show it as a downloaded file with blank pages. The names of the
/// game's help topics are read from the game folder's `CYBDATA1.RBX` into
/// [`crate::helpmap::TOPICS_NAME`] beside the opener (when they cannot be read, the step says so
/// and every help call opens the contents page). The
/// help file's and the opener's hashes go into the step's report, so the install log records them.
fn step_help(ctx: &mut Ctx) -> Result<StepReport> {
    let mut r = ctx.begin(11)?;
    let dst = match find_ci(&ctx.pristine.join("CSTORM"), "MANUAL") {
        Some(src) => {
            let dst = ctx.game.join(src.file_name().unwrap_or_default());
            let files = walk(&src)?;
            let mut copied = 0;
            for rel in &files {
                let (s, d) = (src.join(rel), dst.join(rel));
                let same = matches!((fs::metadata(&s), fs::metadata(&d)), (Ok(a), Ok(b)) if a.len() == b.len());
                // The opener stands at the disc viewer's name: never copy the viewer over it.
                let opener = rel.as_os_str().eq_ignore_ascii_case(crate::helpmap::OPENER_NAME) && HELP_EMBEDDED.is_some();
                if !same && !opener {
                    ctx.copy_hashed(&s, &d, &mut |_| {})?;
                    copied += 1;
                }
            }
            r.notes.push(format!("{} help files from the disc in place ({copied} copied now)", files.len()));
            dst
        }
        None => {
            r.notes.push("the game files have no MANUAL folder".into());
            let dst = find_ci(&ctx.game, "MANUAL").unwrap_or_else(|| ctx.game.join("MANUAL"));
            // A source without a MANUAL folder (GOG) has no disc viewer, so a kept one is left over
            // from an earlier install from the disc into this folder: it goes with that copy.
            if let Some(stale) = find_ci(&dst, crate::helpmap::ORIGINAL_VIEWER_NAME) {
                fs::remove_file(&stale).map_err(|e| Error::io(format!("removing {}", stale.display()), e))?;
                r.notes.push(format!("{} from an earlier install from the disc removed", crate::helpmap::ORIGINAL_VIEWER_NAME));
            }
            dst
        }
    };
    let Some(help) = HELP_EMBEDDED else {
        r.notes.push("this build of Revival has no offline help; the game's own help calls open nothing".into());
        return Ok(ctx.finish(r));
    };
    fs::create_dir_all(&dst).map_err(|e| Error::io(format!("creating {}", dst.display()), e))?;
    let viewer = find_ci(&dst, crate::helpmap::OPENER_NAME);
    if let Some(v) = viewer.filter(|v| fs::read(v).is_ok_and(|b| is_16_bit_program(&b))) {
        if find_ci(&dst, crate::helpmap::ORIGINAL_VIEWER_NAME).is_some() {
            r.notes.push(format!("{} is already kept; the disc's viewer put back by the rebuild is replaced", crate::helpmap::ORIGINAL_VIEWER_NAME));
        } else {
            let kept = dst.join(crate::helpmap::ORIGINAL_VIEWER_NAME);
            fs::rename(&v, &kept).map_err(|e| Error::io(format!("renaming {} to {}", v.display(), kept.display()), e))?;
            r.notes.push(format!("the disc's 16-bit viewer kept as {}", crate::helpmap::ORIGINAL_VIEWER_NAME));
        }
    }
    for (name, bytes) in HELP_FILES.iter().zip(help) {
        // Write over the existing name whatever its case, so Windows sees one file.
        let path = find_ci(&dst, name).unwrap_or_else(|| dst.join(name));
        write_file(&path, bytes)?;
        if *name == crate::helpmap::CHM_NAME || *name == crate::helpmap::OPENER_NAME {
            r.hashes_after.push((format!("MANUAL\\{name}"), editions::sha256_hex(bytes)));
        }
        if *name == crate::helpmap::CHM_NAME {
            clear_zone_mark(&path, &mut r);
        }
    }
    // The names of the game's help topics, read from the player's own CYBDATA1.RBX (Revival keeps
    // none), so the opener can turn the name the game sends into a page.
    let topics = find_ci(&ctx.game, "CYBDATA1.RBX")
        .ok_or_else(|| "the game folder has no CYBDATA1.RBX".to_string())
        .and_then(|a| fs::read(&a).map_err(|e| format!("{} could not be read: {e}", a.display())))
        .and_then(|b| crate::helpmap::help_links_from_archive(&b));
    match topics {
        Ok(links) => {
            let path = find_ci(&dst, crate::helpmap::TOPICS_NAME).unwrap_or_else(|| dst.join(crate::helpmap::TOPICS_NAME));
            write_file(&path, crate::helpmap::format_topics(&links).as_bytes())?;
            r.notes.push(format!("{} help topics read from the game's CYBDATA1.RBX into MANUAL\\{}", links.len(), crate::helpmap::TOPICS_NAME));
        }
        Err(e) => r.notes.push(format!("the game's help topics could not be read ({e}); every help call opens the contents page")),
    }
    // The pages for Revival's own manual window, unpacked from the help file just written; a
    // rebuild rewrites only pages that differ.
    let chm = find_ci(&dst, crate::helpmap::CHM_NAME).unwrap_or_else(|| dst.join(crate::helpmap::CHM_NAME));
    let pages = dst.join(crate::helpmap::PAGES_DIR);
    let (written, total) = crate::helpmap::unpack_pages(&chm, &pages).map_err(Error::Format)?;
    r.notes.push(format!("offline help in place: {}", HELP_FILES.join(", ")));
    r.notes.push(format!("{total} pages for Revival's manual window in MANUAL\\{} ({written} written now)", crate::helpmap::PAGES_DIR));
    Ok(ctx.finish(r))
}

/// Delete the `Zone.Identifier` stream of `path` if it has one (the mark Windows puts on a
/// downloaded file, which makes the help viewer show blank pages); not found is fine.
#[cfg(windows)]
fn clear_zone_mark(path: &Path, r: &mut StepReport) {
    let stream = PathBuf::from(format!("{}:Zone.Identifier", path.display()));
    match fs::remove_file(&stream) {
        Ok(()) => r.notes.push(format!("removed the downloaded-file mark from {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => r.notes.push(format!("the downloaded-file mark of {} could not be removed: {e}", path.display())),
    }
}

/// Only Windows has the mark.
#[cfg(not(windows))]
fn clear_zone_mark(_path: &Path, _r: &mut StepReport) {}

/// Step 12: record where the game is installed, in [`record_path`] (`install_dir`, `edition`,
/// `launcher_version`). The install log and launcher.toml are written by [`run`].
///
/// A file, not the registry: the first Windows build recorded this under
/// HKEY_CURRENT_USER\Software\netstrider\CyberStormRevival, and ESET Smart Security deleted it
/// on arrival as Win64/Agent_AGen.TRC (2026-11-17). Splitting the build into test programs
/// showed the registry write was the one part that tipped the full install over; the same
/// program without it was kept.
fn step_record(ctx: &mut Ctx, e: &Edition) -> Result<StepReport> {
    let mut r = ctx.begin(12)?;
    let path = record_path().ok_or_else(|| Error::Unsupported("%LOCALAPPDATA% is not set".into()))?;
    write_file(&path, record_text(&ctx.dest, &e.id).as_bytes())?;
    r.notes.push(format!("recorded the install in {}", path.display()));
    Ok(ctx.finish(r))
}

/// `%LOCALAPPDATA%\CyberStormRevival\install.toml`: where the launcher finds the install
/// it made (beside its `logs` folder).
pub fn record_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("CyberStormRevival").join(RECORD_FILE))
}

/// The install record's text: the folder (backslashes escaped), the edition, whether it has
/// Sierra's update, and the launcher version, as TOML.
pub fn record_text(install_dir: &Path, edition: &str) -> String {
    let esc = |v: &str| v.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        "# Written by MissionForce: CyberStorm Revival: where it installed the game.\r\ninstall_dir = \"{}\"\r\nedition = \"{}\"\r\nofficial_update = {}\r\nlauncher_version = \"{}\"\r\n",
        esc(&install_dir.to_string_lossy()),
        esc(edition),
        edition == UPDATE_TO,
        LAUNCHER_VERSION
    )
}

/// The `install_dir` of an install record's text, if it has a non-empty one.
pub fn parse_record(text: &str) -> Option<PathBuf> {
    #[derive(serde::Deserialize)]
    struct Record {
        install_dir: String,
    }
    let r: Record = toml::from_str(text).ok()?;
    (!r.install_dir.is_empty()).then(|| PathBuf::from(r.install_dir))
}

/// The install folder the record names, if there is a readable record.
pub fn installed_dir() -> Option<PathBuf> {
    parse_record(&fs::read_to_string(record_path()?).ok()?)
}

/// The `launcher_version` of an install record's text: which Revival last built the game folder.
pub fn parse_record_version(text: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Record {
        #[serde(default)]
        launcher_version: String,
    }
    let r: Record = toml::from_str(text).ok()?;
    (!r.launcher_version.is_empty()).then_some(r.launcher_version)
}

/// Which Revival last built the recorded install's game folder, if the record says.
pub fn recorded_version() -> Option<String> {
    parse_record_version(&fs::read_to_string(record_path()?).ok()?)
}

// ---------------------------------------------------------------------------------------------
// Windows: launch
// ---------------------------------------------------------------------------------------------

/// UTF-16, NUL-terminated.
#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Run the game: `<install_dir>\game\CSTORM.exe` with the game folder as its working folder,
/// and wait for it to exit. Every 2 seconds while it runs, the client size of its window
/// (class `CYBRID_GAMEWIND`, owned by this process) is read, and the first non-zero size is
/// returned. `on_started` is called once, as soon as the game's process exists (never when it
/// could not be started), so the caller can step out of the way while it runs. The desktop's
/// display mode is never touched. Blocks: call from a worker thread.
#[cfg(windows)]
pub fn launch(settings: &Settings, on_started: impl FnOnce()) -> Result<RunOutcome> {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{
        CreateProcessW, GetExitCodeProcess, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOW, WaitForSingleObject,
    };
    use windows::core::{PCWSTR, PWSTR};
    let game = settings.install_dir.join(GAME);
    let exe = game.join("CSTORM.exe");
    if !exe.is_file() {
        return Err(Error::Unsupported(format!("the game is not installed in {}", game.display())));
    }
    let app = wide(&exe.to_string_lossy());
    let mut cmd = wide(&format!("\"{}\"", exe.display()));
    let cwd = wide(&game.to_string_lossy());
    let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut pi = PROCESS_INFORMATION::default();
    // SAFETY: app, cmd (writable, as CreateProcessW requires) and cwd are NUL-terminated UTF-16
    // buffers alive for the call; si and pi are valid structures of the right size.
    unsafe {
        CreateProcessW(
            PCWSTR(app.as_ptr()),
            Some(PWSTR(cmd.as_mut_ptr())),
            None,
            None,
            false,
            PROCESS_CREATION_FLAGS(0),
            None,
            PCWSTR(cwd.as_ptr()),
            &si,
            &mut pi,
        )
    }
    .map_err(|e| Error::io(format!("starting {}", exe.display()), e.into()))?;
    on_started();
    let started = std::time::Instant::now();
    let mut client_size = None;
    loop {
        // SAFETY: pi.hProcess is the process handle CreateProcessW returned, still open.
        let w = unsafe { WaitForSingleObject(pi.hProcess, 2000) };
        if w == WAIT_OBJECT_0 {
            break;
        }
        if w != WAIT_TIMEOUT {
            break; // WAIT_FAILED: stop waiting; the exit code read below says what is known
        }
        if client_size.is_none() {
            client_size = game_client_size(pi.dwProcessId);
        }
    }
    let mut code = 0u32;
    // SAFETY: pi.hProcess is open; code receives the exit code.
    let got = unsafe { GetExitCodeProcess(pi.hProcess, &mut code) };
    // SAFETY: both handles came from CreateProcessW and are closed exactly once here.
    unsafe {
        let _ = CloseHandle(pi.hThread);
        let _ = CloseHandle(pi.hProcess);
    }
    got.map_err(|e| Error::io("reading the game's exit code", e.into()))?;
    Ok(RunOutcome { exit_code: code as i32, seconds: started.elapsed().as_secs(), client_size })
}

/// The client size of the game's main window when it belongs to process `pid` and is not
/// zero-sized.
#[cfg(windows)]
fn game_client_size(pid: u32) -> Option<(i32, i32)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClientRect, GetWindowThreadProcessId};
    use windows::core::PCWSTR;
    let class = wide(GAME_WINDOW_CLASS);
    // SAFETY: class is a NUL-terminated UTF-16 string alive for the call; no window name.
    let hwnd = unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) }.ok()?;
    let mut owner = 0u32;
    // SAFETY: hwnd is a window handle just returned; owner receives its process id.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut owner)) };
    if owner != pid {
        return None;
    }
    let mut rc = RECT::default();
    // SAFETY: hwnd is a window handle; rc is a writable RECT.
    unsafe { GetClientRect(hwnd, &mut rc) }.ok()?;
    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
    (w > 0 && h > 0).then_some((w, h))
}

/// Running the game needs Windows.
#[cfg(not(windows))]
pub fn launch(_settings: &Settings, _on_started: impl FnOnce()) -> Result<RunOutcome> {
    Err(Error::Unsupported("the game runs only on Windows".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_says_which_revival_built_the_game() {
        let text = record_text(Path::new("C:\\Games\\CyberStorm"), "1.10a-en");
        assert_eq!(parse_record_version(&text).as_deref(), Some(LAUNCHER_VERSION));
        assert_eq!(parse_record(&text), Some(PathBuf::from("C:\\Games\\CyberStorm")));
        // An older record without the key, or a damaged one, names no version.
        assert_eq!(parse_record_version("install_dir = \"C:\\\\G\"\n"), None);
        assert_eq!(parse_record_version("not toml ["), None);
    }

    /// The disc's help viewer is a 16-bit program (an NE header); Revival's opener and anything
    /// that is not a program are not.
    #[test]
    fn a_16_bit_program_is_told_apart() {
        let mut ne = vec![0u8; 0x80];
        ne[..2].copy_from_slice(b"MZ");
        ne[0x3c] = 0x40;
        ne[0x40..0x42].copy_from_slice(b"NE");
        assert!(is_16_bit_program(&ne));
        let mut pe = ne.clone();
        pe[0x40..0x42].copy_from_slice(b"PE");
        assert!(!is_16_bit_program(&pe));
        assert!(!is_16_bit_program(b"MZ"));
        assert!(!is_16_bit_program(&[0u8; 0x80]));
        let mut far = ne.clone();
        far[0x3c] = 0xff;
        assert!(!is_16_bit_program(&far), "an offset past the end is not a program");
    }

    #[test]
    fn source_root_for_a_drive() {
        assert_eq!(Source::Drive('e').root(), PathBuf::from("E:\\"));
    }

    #[test]
    fn install_log_lists_steps() {
        let mut r = StepReport::new("Copy the disc");
        r.notes.push("copied 2 files".into());
        r.hashes_after.push(("CSTORM\\CSTORM.exe".into(), "ab".into()));
        let t = format_install_log("install", "2026-11-17T10:00:00Z", None, &[r], Some("boom"));
        assert!(t.contains("[2] Copy the disc\r\n"));
        assert!(t.contains("  after:  ab  CSTORM\\CSTORM.exe\r\n"));
        assert!(t.ends_with("STOPPED: boom\r\n"));
    }
}
