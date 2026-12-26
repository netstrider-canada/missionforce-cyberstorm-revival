//! MissionForce: CyberStorm Revival as a library: every module the executable, the examples and the tests
//! share. See `main.rs` for the executable entry point and `docs/contracts.md` for each
//! module's contract.
//!
//! Module map:
//! - `rbx`, `wax`, `adpcm`: the game's archive and sound formats and the audio fix.
//! - `pe`, `patch`, `cave`: byte patching of the game's executable and DLL from the patch tables.
//! - `editions`: known editions by file hash. `cstorm_set`: the game's 211-byte settings record.
//! - `cdrom`: disc detection and raw audio reads (Windows); its table-of-contents parser and WAV
//!   wrapper are pure and built, and tested, on every host.
//! - `vorbis`: WAV to OGG through the statically linked libvorbis shim (Windows). `music`: the launcher's own music.
//! - `install`, `settings`, `logging`, `report`, `remove`, `shortcut`, `ui`: the launcher itself (Windows).
//! - `created`: what Revival made outside the install folder. `picture`: the game's picture sets and the Cybrid pictures.
//! - `update`, `fetch`: Sierra's optional official 1.1 update, its download and its application.
//! - `install_flow`: the step-by-step Install screen's decisions and words, testable on any host.
//! - `screen_rules`: the other screens' rules that need no window, testable on any host.
//! - `helpmap`: the game's help topics mapped to the offline manual. `credits`: the Credits text.
//! - `update_check`: Revival's own new versions, off until the player turns them on.
//! - `modlayer`: installing a mod loader beside the game. `error`: the one error type.
//!
//! Network connections happen only on the player's choice: `fetch`'s download of Sierra's update
//! when they tick that box, and `update_check`'s version check and download when they turned the
//! check on. The only other outward actions open the browser: the GitHub new-issue page from Report a
//! problem, the project page, the newest release's page, the online manual, links in Credits, the
//! music credit's link, and web links in the offline manual's pages.

pub mod adpcm;
pub mod cave;
pub mod cdrom;
pub mod credits;
pub mod created;
pub mod cstorm_set;
pub mod editions;
pub mod error;
pub mod fetch;
pub mod helpmap;
pub mod install_flow;
pub mod modlayer;
pub mod music;
pub mod patch;
pub mod pe;
pub mod picture;
pub mod rbx;
pub mod screen_rules;
pub mod update;
pub mod update_check;
pub mod wax;

#[cfg(windows)]
pub mod install;
#[cfg(windows)]
pub mod logging;
#[cfg(windows)]
pub mod remove;
#[cfg(windows)]
pub mod report;
#[cfg(windows)]
pub mod settings;
#[cfg(windows)]
pub mod shortcut;
#[cfg(windows)]
pub mod ui;
#[cfg(windows)]
pub mod vorbis;

/// The dialog-id consistency tests of `ui/ids.rs` (they only read files), so they run in the
/// host `cargo test` although the `ui` module itself is Windows-only.
#[cfg(all(test, not(windows)))]
#[path = "ui/ids.rs"]
#[allow(dead_code)]
mod ui_ids;

/// The build script's pure rules (`build.rs` includes the same file), so their tests run in the
/// library's test build on every host.
#[cfg(test)]
#[path = "build_rules.rs"]
mod build_rules;
