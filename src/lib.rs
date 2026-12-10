//! MissionForce: CyberStorm Revival as a library: every module the executable, the examples and the tests
//! share. See `main.rs` for the executable entry point and `docs/contracts.md` for each
//! module's contract.
//!
//! Module map:
//! - `rbx`, `wax`, `adpcm`: the game's archive and sound formats and the audio fix.
//! - `pe`, `patch`, `cave`: byte patching of the game's executable and DLL from the patch tables.
//! - `editions`: known editions by file hash.
//! - `cstorm_set`: the game's 211-byte settings record.
//! - `cdrom`: disc detection, table of contents and raw audio reads (Windows).
//! - `vorbis`: WAV to OGG through the statically linked libvorbis shim (Windows).
//! - `install`, `settings`, `logging`, `report`, `ui`: the launcher itself (Windows).
//!
//! - `update`, `fetch`: Sierra's optional official 1.1 update, its download and its application.
//! - `install_flow`: the step-by-step Install screen's decisions and words, testable on any host.
//!
//! - `update_check`: Revival's own new versions (design leg 12), off until the player turns them on.
//!
//! Network connections happen only on the player's choice: `fetch`'s download of Sierra's update
//! when they tick that box, and `update_check`'s version check and download when they turned the
//! check on. The only other outward action is opening the browser at the GitHub new-issue
//! page from Report a problem (offered after the game stops with an error), and the project
//! page from Welcome.

pub mod adpcm;
pub mod cave;
pub mod credits;
pub mod created;
pub mod cstorm_set;
pub mod editions;
pub mod error;
pub mod fetch;
pub mod helpmap;
pub mod install_flow;
pub mod music;
pub mod patch;
pub mod pe;
pub mod picture;
pub mod rbx;
pub mod update;
pub mod update_check;
pub mod wax;

#[cfg(windows)]
pub mod cdrom;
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
