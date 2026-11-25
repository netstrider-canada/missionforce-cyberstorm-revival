//! The built-in track and its credit, embedded at build time from `CYBERSTORM_LAUNCHER_MUSIC`
//! and its sidecar (design leg 9, section 6; `build.rs` checked both). Never a file in the repo.

use super::Credit;

/// The module file, unchanged.
pub const TRACK: &[u8] = include_bytes!(env!("REVIVAL_MUSIC_FILE"));

/// The sidecar's credit.
pub const CREDIT: Credit = Credit {
    title: env!("REVIVAL_MUSIC_TITLE"),
    artist: env!("REVIVAL_MUSIC_ARTIST"),
    link: env!("REVIVAL_MUSIC_LINK"),
    licence: env!("REVIVAL_MUSIC_LICENCE"),
};
