//! MissionForce: CyberStorm Revival: installs MissionForce: CyberStorm (Dynamix/Sierra, 1996) from the
//! original CD, applies the fixes that make it run on Windows 10 and 11, lets the player choose
//! display and music settings, runs the game, keeps logs and prepares a problem report.
//!
//! The executable is a thin shell over the library in `lib.rs`.

#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    missionforce_cyberstorm_revival::ui::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("MissionForce: CyberStorm Revival runs on Windows; on this host only `cargo test` is meaningful.");
}
