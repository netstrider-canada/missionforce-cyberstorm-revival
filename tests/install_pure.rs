//! The launcher's own modules on a Linux host: install path rules and helpers, the settings
//! file and resolution rule, the log format, redaction, and the problem-report summary and URL.
//!
//! `lib.rs` compiles `install`, `settings`, `logging` and `report` for Windows only, so on any
//! other host this test compiles those four files directly from `src/` (as `rbx_wax.rs` does
//! for its modules) and points the modules they use at the library's own; their Windows calls
//! are behind `#[cfg(windows)]` and absent there. On the Windows target the library's own
//! modules are used.
//!
//! `real_disc_pipeline` runs the install from a folder copy of the real disc when
//! `CYBERSTORM_PRISTINE` names one; it is ignored by default because nothing from the game is
//! in the repo (run it with `cargo test --test install_pure -- --ignored`).

#![forbid(unsafe_code)]

// The library's modules, under the names the four files below use with `crate::` (only needed
// where the files are included directly).
#[cfg(not(windows))]
mod cave {
    pub use missionforce_cyberstorm_revival::cave::*;
}
mod created {
    pub use missionforce_cyberstorm_revival::created::*;
}
mod cstorm_set {
    pub use missionforce_cyberstorm_revival::cstorm_set::*;
}
#[cfg(not(windows))]
mod music {
    pub use missionforce_cyberstorm_revival::music::*;
}
#[cfg(not(windows))]
mod editions {
    pub use missionforce_cyberstorm_revival::editions::*;
}
#[cfg(not(windows))]
mod error {
    pub use missionforce_cyberstorm_revival::error::*;
}
#[cfg(not(windows))]
mod fetch {
    pub use missionforce_cyberstorm_revival::fetch::*;
}
#[cfg(not(windows))]
mod helpmap {
    pub use missionforce_cyberstorm_revival::helpmap::*;
}
#[cfg(not(windows))]
mod update {
    pub use missionforce_cyberstorm_revival::update::*;
}
#[cfg(not(windows))]
mod update_check {
    pub use missionforce_cyberstorm_revival::update_check::*;
}
// On every target: the mod-layer tests below use it by this name, and on Windows the library's
// own `install` reaches the same module as `crate::modlayer` inside the library.
mod modlayer {
    pub use missionforce_cyberstorm_revival::modlayer::*;
}
mod patch {
    pub use missionforce_cyberstorm_revival::patch::*;
}
#[cfg(not(windows))]
mod pe {
    pub use missionforce_cyberstorm_revival::pe::*;
}
#[cfg(not(windows))]
mod picture {
    pub use missionforce_cyberstorm_revival::picture::*;
}
mod rbx {
    pub use missionforce_cyberstorm_revival::rbx::*;
}
mod wax {
    pub use missionforce_cyberstorm_revival::wax::*;
}

// Only part of each module is exercised on the host (the rest serves the Windows UI), so the
// unused remainder is expected here and not a defect.
#[cfg(not(windows))]
#[path = "../src/install.rs"]
#[allow(dead_code)]
mod install;
#[cfg(not(windows))]
#[path = "../src/logging.rs"]
#[allow(dead_code)]
mod logging;
#[cfg(not(windows))]
#[path = "../src/remove.rs"]
#[allow(dead_code)]
mod remove;
#[cfg(not(windows))]
#[path = "../src/report.rs"]
#[allow(dead_code)]
mod report;
#[cfg(not(windows))]
#[path = "../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[cfg(windows)]
use missionforce_cyberstorm_revival::{cave, editions, install, logging, pe, picture, remove, report, settings};

use install::*;
use settings::{Music, Settings, expected_buffer};
use std::path::{Path, PathBuf};

/// A fresh, empty scratch folder under the target directory for one test.
fn scratch(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("install_pure-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

// ----- path rules -------------------------------------------------------------------------------

#[test]
fn destination_rules() {
    assert!(check_destination(Path::new(r"C:\Games\CyberStorm")).is_ok());
    assert!(check_destination(Path::new(r"C:\Users\pat\AppData\Local\CyberStorm")).is_ok());
    for bad in [
        r"C:\Program Files\CyberStorm",
        r"C:\Program Files (x86)\CyberStorm",
        r"C:\PROGRA~1\CyberStorm",
        r"C:\Users\Bob Smith\AppData\Local\CyberStorm",
        r"D:\My Games\CyberStorm",
        "",
    ] {
        let e = check_destination(Path::new(bad)).expect_err(bad).to_string();
        assert!(e.contains(SUGGESTED_DESTINATION), "{bad}: {e}");
    }
}

#[test]
fn source_must_hold_the_game() {
    let d = scratch("source");
    assert!(check_source(&d).is_err());
    std::fs::create_dir_all(d.join("CSTORM")).unwrap();
    std::fs::write(d.join("CSTORM/CSTORM.exe"), b"MZ").unwrap();
    // The Extra CD has no ver.txt (issue 4): the shape is enough, the edition comes from the hashes.
    assert_eq!(check_source(&d).unwrap(), SourceKind::Disc, "ver.txt is not required");
    std::fs::write(d.join("ver.txt"), b"x").unwrap();
    assert_eq!(check_source(&d).unwrap(), SourceKind::Disc);
    // A CSTORM folder without the game's exe is still nothing.
    let e = scratch("source-empty-cstorm");
    std::fs::create_dir_all(e.join("CSTORM")).unwrap();
    assert!(check_source(&e).is_err(), "an empty CSTORM folder is not the disc");

    // The game as GOG installed it: the two files at the root, beside GOG's marker or MUSIC.
    let g = scratch("source-gog");
    std::fs::write(g.join("CSTORM.EXE"), b"MZ").unwrap();
    std::fs::write(g.join("CWARSDLL.DLL"), b"MZ").unwrap();
    assert!(check_source(&g).is_err(), "two game files alone are not enough");
    std::fs::create_dir_all(g.join("MUSIC")).unwrap();
    assert_eq!(check_source(&g).unwrap(), SourceKind::GogFolder);
    std::fs::remove_dir(g.join("MUSIC")).unwrap();
    std::fs::write(g.join("goggame-2099484877.info"), b"{}").unwrap();
    assert_eq!(check_source(&g).unwrap(), SourceKind::GogFolder);
    std::fs::write(g.join("ver.txt"), b"x").unwrap();
    assert!(check_source(&g).is_err(), "a ver.txt beside root files is neither shape");
}

#[test]
fn gog_copies_leave_out_gogs_own_files() {
    for skip in [
        "goggame-2099484877.info",
        "goggame-2099484877.hashdb",
        "goggame-2099484877.ico",
        "unins000.exe",
        "unins000.dat",
        "goglog.ini",
        "webcache.zip",
        "app\\x.dat",
        "commonappdata\\GOG.com\\y",
        "__redist\\ISI\\scriptinterpreter.exe",
        "tmp\\z",
        "support\\a.txt",
        "DOSBOX\\dosbox.exe",
        "galaxy.dll",
        "x\\GalaxyPeer.dll",
        "MYGAME.CBS",
        "career.cbm",
    ] {
        assert!(gog_skipped(skip), "{skip} should be left out");
    }
    for keep in [
        "CSTORM.EXE",
        "SAMPLE.CBM",
        "QSTART\\QS000.CBS",
        "MUSIC\\Track02.ogg",
        "_inmm.dll",
        "libvorbis.dll",
        "Manual.pdf",
        "DOC\\CHEAT.TXT",
        "CSTORM.SET",
        "AVI\\CSINTRO.AVI",
        "apps.txt",
    ] {
        assert!(!gog_skipped(keep), "{keep} should be copied");
    }
}

#[test]
fn the_install_folder_is_never_inside_the_source() {
    let src = Path::new(r"C:\GOG Games\MissionForce CyberStorm");
    for bad in [r"C:\GOG Games\MissionForce CyberStorm", r"c:\gog games\missionforce cyberstorm\", r"C:\GOG Games\MissionForce CyberStorm\Revival"] {
        let e = check_not_inside_source(Path::new(bad), src).expect_err(bad).to_string();
        assert!(e.contains("the folder the game is read from"), "{e}");
    }
    for ok in [r"C:\Games\CyberStorm", r"C:\GOG Games\MissionForce CyberStorm2", r"C:\GOG Games"] {
        assert!(check_not_inside_source(Path::new(ok), src).is_ok(), "{ok}");
    }
}

// ----- plan building and pure helpers -----------------------------------------------------------

/// A reinstall over an existing install keeps every choice the player made (the
/// manual choice was once reset to its default). Every carried
/// field is set away from its default, so a field the plan drops shows up as a difference.
#[test]
fn a_reinstall_keeps_every_choice() {
    let d = Settings::default();
    let s = Settings {
        install_dir: PathBuf::from(r"C:\Games\CyberStorm"),
        edition: "1.00a-en".into(),
        smooth: !d.smooth,
        fullscreen: !d.fullscreen,
        extra_terrain: !d.extra_terrain,
        hint_on_menu: !d.hint_on_menu,
        play_intro: !d.play_intro,
        music: Music::Off,
        music_volume: 17,
        colour_cycling_fix: !d.colour_cycling_fix,
        official_update: false,
        cybrids_for_sale: true,
        cybrid_refit: true,
        manual: settings::Manual::Online,
        ..d.clone()
    };
    assert_eq!(d.manual, settings::Manual::Revival, "the test sets the manual away from its default");
    // As the Install screen does over an existing install: the loaded settings, then the plan.
    let back = Plan::from_settings(Source::Drive('e'), &s).to_settings("1.00a-en");
    assert_eq!(back, s, "every choice survives the reinstall");
}

#[test]
fn plan_round_trips_through_settings() {
    let s = Settings { install_dir: PathBuf::from(r"C:\Games\CyberStorm"), smooth: true, music: Music::Off, music_volume: 40, ..Settings::default() };
    let p = Plan::from_settings(Source::Drive('e'), &s);
    assert_eq!(p.dest, s.install_dir);
    assert!(!p.stay_on_top);
    let back = p.to_settings("1.00a-en");
    assert_eq!(back, Settings { edition: "1.00a-en".into(), ..s.clone() });
    assert!(!p.official_update && p.update_file.is_none());
    // launcher.toml records what was installed, not what was asked for.
    let mut asked = Plan::from_settings(Source::Drive('e'), &Settings { official_update: true, ..s.clone() });
    assert!(asked.official_update);
    assert!(!asked.to_settings("1.00a-en").official_update, "ticked but not applied");
    asked.official_update = false;
    assert!(asked.to_settings("1.10a-en").official_update);
    let d = Plan::new(Source::Folder(PathBuf::from("x")), PathBuf::from("y"));
    assert!(d.extra_terrain && d.colour_cycling_fix && d.play_intro && d.fullscreen);
    assert!(d.manual == settings::Manual::Revival, "a new install starts from the defaults");
    assert_eq!((d.smooth, d.music), (false, Music::Tracks));
}

#[test]
fn exe_patch_selection() {
    let table = patch::load(patch::tables::CSTORM_1_00A_EN).unwrap();
    let ids = |o: &GameOptions| -> Vec<String> {
        table.patch.iter().filter(|p| exe_patch_selected(p, o)).map(|p| p.id.clone()).collect()
    };
    let mut o = GameOptions::from(&Settings::default());
    // Group F (Y1 to Y5 and Y7) is applied whatever the options say.
    let always = ["P6", "P7a", "P7b", "P7c", "P7e", "P7f", "P8", "Y1", "Y2a", "Y2b", "Y3a", "Y3b", "Y3c", "Y3d", "Y4", "Y5", "Y7a", "Y7b"];
    let with = |first: &[&str]| -> Vec<String> { first.iter().chain(always.iter()).map(|s| s.to_string()).collect() };
    assert_eq!(ids(&o), with(&["P1", "P3", "P5"]));
    o.colour_cycling_fix = false;
    o.music = Music::Off;
    assert_eq!(ids(&o), with(&["P1"]));
}

/// G3 (Sierra's first byte of the game's help routine put back on GOG)
/// is in the GOG table only, and is applied exactly when the build carries the offline help;
/// the disc and 1.10 selections are the same in both builds, so their executables cannot change.
#[test]
fn help_routine_patch_only_on_gog_with_the_offline_help() {
    let gog = patch::load(patch::tables::CSTORM_GOG_1_1_EN).unwrap();
    let g3 = gog.patch.iter().find(|p| p.id == "G3").expect("G3 in the GOG table");
    assert_eq!((g3.va, g3.original.as_str(), g3.new.as_str()), (0x0047_6412, "c3", "53"));
    assert!(g3.optional && g3.keep_relocs);
    let mut combos = Vec::new();
    for music in [Music::Tracks, Music::Off] {
        for (colour, shop, refit) in [(true, false, false), (false, true, false), (true, true, true)] {
            let s = Settings { cybrids_for_sale: shop, cybrid_refit: refit, ..Settings::default() };
            combos.push(GameOptions { music, colour_cycling_fix: colour, ..GameOptions::from(&s) });
        }
    }
    for o in &combos {
        assert!(exe_patch_selected_with(g3, o, true), "with the offline help");
        assert!(!exe_patch_selected_with(g3, o, false), "without it GOG keeps its own return");
        for text in [patch::tables::CSTORM_1_00A_EN, patch::tables::CSTORM_1_10A_EN] {
            let t = patch::load(text).unwrap();
            assert!(!t.patch.iter().any(|p| p.id == "G3"));
            let pick = |help: bool| t.patch.iter().filter(|p| exe_patch_selected_with(p, o, help)).map(|p| p.id.clone()).collect::<Vec<_>>();
            assert_eq!(pick(true), pick(false), "disc and 1.10 do not depend on the offline help");
        }
    }
    // The public selection follows this build's own condition.
    assert_eq!(exe_patch_selected(g3, &combos[0]), has_offline_help());
}

#[test]
fn cstorm_set_assembly() {
    let mut o = GameOptions::from(&Settings::default());
    o.hint_on_menu = true;
    o.music_volume = 70;
    let s = cstorm_set_for(None, &o);
    assert_eq!(s.to_bytes().len(), cstorm_set::LEN);
    assert!(s.play_intro() && s.extra_terrain() && s.hint_on_menu() && s.fill_screen() && !s.stay_on_top());
    assert_eq!(s.music_volume(), 70);
    // The rest is the game's own defaults for a modern CPU installed on disk.
    let mut d = cstorm_set::CstormSet::default_for(4, false);
    d.set_music_volume(70);
    d.set_hint_on_menu(true);
    assert_eq!(s.to_bytes(), d.to_bytes());

    // Music off forces volume 0; an existing record keeps its other fields.
    let mut existing = cstorm_set::CstormSet::default_for(4, false);
    existing.set(cstorm_set::field::SFX_VOLUME, 33);
    o.music = Music::Off;
    o.play_intro = false;
    let s = cstorm_set_for(Some(existing.to_bytes()), &o);
    assert_eq!(s.music_volume(), 0);
    assert!(!s.play_intro());
    assert_eq!(s.get(cstorm_set::field::SFX_VOLUME), 33);
    // A record of the wrong length is ignored.
    let s = cstorm_set_for(Some(&[1u8; 10]), &o);
    assert_eq!(s.get(cstorm_set::field::SFX_VOLUME), 100);
}

#[test]
fn music_names_and_ini() {
    assert_eq!(track_file_name(2), "Track02.ogg");
    assert_eq!(track_file_name(12), "Track12.ogg");
    let ini = winmx_ini(80);
    assert!(ini.contains("[OGG-WinMM]\r\n"));
    assert!(ini.contains("\r\nCDDAPath = Music\r\n"));
    assert!(ini.contains("\r\nCDDAVolume = 80\r\n"));
    assert!(ini.contains("\r\nMIDIVolume = 100\r\n"));
    assert!(!ini.replace("\r\n", "").contains('\n'), "every line ends CRLF");
}

#[test]
fn manifest_round_trip() {
    let e = vec![("CSTORM\\CSTORM.exe".to_string(), "ab".repeat(32)), ("ver.txt".to_string(), "cd".repeat(32))];
    let t = manifest_text(&e);
    assert!(t.starts_with(&format!("{}  CSTORM\\CSTORM.exe\r\n", "ab".repeat(32))));
    assert_eq!(parse_manifest(&t).unwrap(), e);
    assert_eq!(rel_string(Path::new("MANUAL").join("CTL3D.DLL").as_path()), "MANUAL\\CTL3D.DLL");
}

#[test]
fn game_folder_split_keeps_written_files() {
    let pristine: Vec<String> = ["CSTORM.exe", "QSTART\\MP00_A.CBM", "SAMPLE.CBM"].iter().map(|s| s.to_string()).collect();
    let game: Vec<String> = ["cstorm.EXE", "SAVE1.CBM", "CSTORM.SET", "Music\\Track02.ogg", "SAMPLE.CBM"].iter().map(|s| s.to_string()).collect();
    let (replace, keep) = split_game_files(&game, &pristine);
    assert_eq!(replace, ["cstorm.EXE", "SAMPLE.CBM"]);
    assert_eq!(keep, ["SAVE1.CBM", "CSTORM.SET", "Music\\Track02.ogg"]);
}

/// A synthetic RBX holding one ADPCM WAX, one PCM WAX and one non-sound file.
fn synthetic_archive() -> Vec<u8> {
    fn wax(kind: u32, payload: &[u8]) -> Vec<u8> {
        let mut h = b"WAX:".to_vec();
        h.extend_from_slice(&kind.to_le_bytes());
        h.extend_from_slice(&(payload.len() as u32 * 4).to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&22050u32.to_le_bytes());
        h.extend_from_slice(&11025u32.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&4u16.to_le_bytes());
        h.extend_from_slice(b"da");
        h.extend_from_slice(payload);
        h
    }
    let a = rbx::Archive {
        entries: vec![
            rbx::Entry { name: "B.WAX".into(), data: wax(4, &[0x12, 0x34, 0x56]) },
            rbx::Entry { name: "A.WAX".into(), data: wax(1, &[0, 0, 1, 0]) },
            rbx::Entry { name: "MAP.DAT".into(), data: vec![9; 7] },
        ],
    };
    a.write()
}

#[test]
fn audio_fix_on_a_synthetic_archive() {
    let src = synthetic_archive();
    // ADPCM: 3 bytes -> 6 samples -> 12 bytes, so the archive grows by 9.
    let expected = src.len() as u64 + 9;
    let (out, n) = fix_audio_archive(&src, expected).unwrap();
    assert_eq!(n, 1);
    let a = rbx::Archive::parse(&out).unwrap();
    assert_eq!(a.entries[0].name, "B.WAX", "data order kept");
    let (h, payload) = wax::parse_header(&a.entries[0].data).unwrap();
    assert_eq!((h.kind, h.bits, payload.len()), (1, 16, 12));
    assert_eq!(a.entries[2].data, vec![9; 7]);
    let err = fix_audio_archive(&src, expected + 1).unwrap_err().to_string();
    assert!(err.contains("expected"), "{err}");
}

#[test]
fn wav_parsing() {
    // A canonical 44-byte-header WAV: 16-bit stereo 44.1 kHz, two frames.
    let pcm = [1u8, 0, 2, 0, 3, 0, 4, 0];
    let mut w = b"RIFF".to_vec();
    w.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    for v in [16u32.to_le_bytes().to_vec(), 1u16.to_le_bytes().to_vec(), 2u16.to_le_bytes().to_vec()] {
        w.extend_from_slice(&v);
    }
    w.extend_from_slice(&44100u32.to_le_bytes());
    w.extend_from_slice(&176_400u32.to_le_bytes());
    w.extend_from_slice(&4u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    w.extend_from_slice(&pcm);
    let (ch, rate, data) = parse_wav(&w).unwrap();
    assert_eq!((ch, rate, data), (2, 44100, &[1u8, 0, 2, 0, 3, 0, 4, 0][..]));
    assert!(parse_wav(b"RIFF....WAVX").is_err());
}

#[test]
fn install_log_text() {
    let r = StepReport {
        name: "Fix the game program".into(),
        hashes_before: vec![("CSTORM.exe".into(), "aa".into())],
        hashes_after: vec![("CSTORM.exe".into(), "bb".into())],
        notes: vec!["applied P1".into()],
    };
    let t = format_install_log("install", "2026-11-17T10:00:00Z", None, &[r], None);
    assert!(t.contains("install, 2026-11-17T10:00:00Z\r\n"));
    assert!(t.contains("[8] Fix the game program\r\n  note:   applied P1\r\n  before: aa  CSTORM.exe\r\n  after:  bb  CSTORM.exe\r\n"));
}

#[test]
fn update_steps_and_progress_words() {
    assert_eq!(STEP_NAMES.len(), 12);
    assert_eq!(STEP_NAMES[2], "Sierra's 1.1 update");
    assert_eq!(download_detail(0), "Downloading Sierra's update: 0.0 of 1.5 MB");
    assert_eq!(download_detail(600_000), "Downloading Sierra's update: 0.6 of 1.5 MB");
}

// ----- settings ---------------------------------------------------------------------------------

#[test]
fn expected_buffer_table() {
    // The battle buffer is as wide as the client at the menus' factor:
    // 480 rows on a wide screen, a multiple of 4 across.
    assert_eq!(expected_buffer(1920, 1080, 0), (852, 480, 704, 394));
    assert_eq!(expected_buffer(1366, 768, 0).0, 856);
    assert_eq!(expected_buffer(3840, 2160, 0), (852, 480, 704, 394));
    assert_eq!(expected_buffer(5120, 1440, 0).0, 1708);
    // A hint line below the map comes off the height first; a tall client grows the rows.
    assert_eq!(expected_buffer(1920, 1080, 40).0, 888);
    assert_eq!(expected_buffer(1280, 1024, 0).1, 512);
}

#[test]
fn recommended_settings_are_full_screen_and_sharp() {
    let r = Settings::recommended();
    assert!(r.fullscreen && !r.smooth);
}

#[test]
fn settings_round_trip() {
    let d = scratch("settings");
    let mut s = Settings { smooth: true, ..Settings::recommended() };
    s.install_dir = d.clone();
    s.edition = "1.00a-en".into();
    s.music = Music::Off;
    s.last_run = Some(settings::LastRun { exit_code: -1073741819, seconds: 42, when: "2026-11-17T10:00:00Z".into(), client_size: Some((1920, 1080)) });
    s.save().unwrap();
    let text = std::fs::read_to_string(d.join("launcher.toml")).unwrap();
    assert!(text.contains("music = \"off\""), "{text}");
    assert_eq!(Settings::load(&d).unwrap(), s);
    s.last_run = None;
    s.save().unwrap();
    assert_eq!(Settings::load(&d).unwrap(), s);
}

// ----- logging ----------------------------------------------------------------------------------

#[test]
fn log_line_format() {
    let l = logging::format_line(1_794_909_600, logging::Level::Info, "install/copy", "copied 3 files\nall fine");
    assert_eq!(l, "2026-11-17T10:00:00Z INFO install/copy copied 3 files | all fine\n");
    assert_eq!(logging::format_line(0, logging::Level::Warn, "x", "y"), "1970-01-01T00:00:00Z WARN x y\n");
}

#[test]
fn redaction() {
    assert_eq!(logging::redact_with(r"C:\Users\Pat\AppData", "pat"), r"C:\Users\<user>\AppData");
    assert_eq!(logging::redact_with("installed by ed", "ed"), "installed by <user>");
    assert_eq!(logging::redact_with("nothing", ""), "nothing");
}

#[test]
fn outside_paths_are_scrubbed() {
    let inside = Path::new(r"C:\Games\CyberStorm");
    let s = logging::scrub_paths(r"wrote C:\Games\CyberStorm\game\CSTORM.exe from E:\CSTORM\CSTORM.exe and c:/games/cyberstorm/x", &[inside]);
    assert_eq!(s, format!(r"wrote C:\Games\CyberStorm\game\CSTORM.exe from {} and c:/games/cyberstorm/x", logging::OUTSIDE));
    assert!(logging::scrub_paths(r"C:\Games\CyberStormOther\x", &[inside]).contains(logging::OUTSIDE));
}

#[test]
fn logger_writes_and_rotates() {
    let d = scratch("logger");
    let log = logging::Logger::open(&d).unwrap().with_user("pat");
    log.log(logging::Level::Info, "test", r"hello from C:\Users\pat\secret").unwrap();
    let text = std::fs::read_to_string(log.current_file()).unwrap();
    assert!(text.ends_with(&format!(" INFO test hello from {}\n", logging::OUTSIDE)), "{text}");
    // Force a rotation: pad today's file to the cap.
    std::fs::write(log.current_file(), vec![b'x'; logging::MAX_FILE_BYTES as usize]).unwrap();
    log.info("test", "after rotation");
    let rotated = PathBuf::from(format!("{}.1", log.current_file().display()));
    assert!(rotated.is_file());
    assert!(std::fs::read_to_string(log.current_file()).unwrap().contains("after rotation"));
}

// ----- report -----------------------------------------------------------------------------------

#[test]
fn issue_url_encoding() {
    assert_eq!(report::percent_encode("a b&c=d/é\n~"), "a%20b%26c%3Dd%2F%C3%A9%0A~");
    let u = report::issue_url("1.00a-en, crash", "line 1\nline 2");
    assert_eq!(
        u,
        "https://github.com/netstrider-canada/missionforce-cyberstorm-revival/issues/new?template=problem.yml&title=1.00a-en%2C%20crash&body=line%201%0Aline%202"
    );
}

#[test]
fn summary_stays_short() {
    let mut s = Settings { edition: "1.00a-en".into(), ..Settings::default() };
    s.last_run = Some(settings::LastRun { exit_code: -1073741819, seconds: 5, when: "2026-11-17T10:00:00Z".into(), client_size: None });
    let sys = report::SystemInfo { windows: "Windows 11".into(), display_version: "24H2".into(), build: "26100.2314".into(), display: (1920, 1080), monitors: 1 };
    let lines: Vec<String> = (0..500).map(|i| format!("2026-11-17T10:00:00Z INFO install/{i} a fairly long log line number {i}")).collect();
    let text = report::summary(&s, &sys, "", &lines);
    assert!(text.chars().count() < report::SUMMARY_MAX, "{}", text.len());
    assert!(text.contains("Edition: 1.00a-en"));
    assert!(text.contains("exit code -1073741819"));
    assert!(text.contains("number 499"), "the newest lines are kept");
    assert_eq!(report::title(&s, &sys, ""), "1.00a-en, Windows 11 build 26100.2314, exit code -1073741819");
}

#[test]
fn report_contents_without_an_install() {
    let d = scratch("report");
    let s = Settings { install_dir: d.join("missing"), ..Settings::default() };
    let files = report::contents(&s, &d, &report::SystemInfo::default(), "summary");
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.contains(&"system.txt") && names.contains(&"missing.txt") && names.contains(&"game-hashes.sha256"));
}

/// The text of one file in a report's contents.
fn report_file(files: &[(String, Vec<u8>)], name: &str) -> Option<String> {
    files.iter().find(|(n, _)| n == name).map(|(_, b)| String::from_utf8_lossy(b).into_owned())
}

/// The mod layer: with a loader in the game folder the report carries
/// the loader's log, the mods' settings and Revival's record, redacted like every text file, and
/// the hash list names the loader and each mod DLL; a missing one is listed as missing. Without a
/// mod layer none of it appears. (Redaction reads `USERNAME`; run with it set to see that part.)
#[test]
fn report_contents_with_the_mod_layer() {
    let d = scratch("report-modlayer");
    let game = d.join("install").join("game");
    std::fs::create_dir_all(game.join("mods")).unwrap();
    let user = std::env::var("USERNAME").unwrap_or_default();
    std::fs::write(game.join("injector.dll"), b"MZ loader").unwrap();
    std::fs::write(game.join("mods.log"), format!("The game program is the one Revival built.\r\nC:\\Users\\{user}\\x\r\n")).unwrap();
    let h = editions::sha256_hex(b"MZ mod");
    std::fs::write(game.join("mods/revival.txt"), format!("loader = 2\r\nedition = gog-1.1-en\r\ngame_sha256 = {h}\r\nmod = direct_exit {h}\r\nmod = gone {h}\r\n")).unwrap();
    std::fs::write(game.join("mods/direct_exit.dll"), b"MZ mod").unwrap();
    std::fs::write(game.join("mods/my_own.dll"), b"MZ player").unwrap();
    let s = Settings { install_dir: d.join("install"), ..Settings::default() };
    let files = report::contents(&s, &d, &report::SystemInfo::default(), "summary");
    let log = report_file(&files, "game/mods.log").expect("mods.log is in the report");
    assert!(log.contains("the one Revival built"), "{log}");
    if !user.is_empty() {
        assert!(log.contains("\\Users\\<user>\\") && !log.contains(&format!("\\{user}\\")), "the user name is redacted: {log}");
    }
    assert!(report_file(&files, "game/mods/revival.txt").unwrap().contains("edition = gog-1.1-en"));
    // No settings.toml yet (the loader makes it at the first start with a mod): listed as missing.
    assert!(report_file(&files, "game/settings.toml").is_none());
    let missing = report_file(&files, "missing.txt").unwrap();
    assert!(missing.contains("game/settings.toml"), "{missing}");
    let hashes = report_file(&files, "game-hashes.sha256").unwrap();
    assert!(hashes.contains(&format!("{}  game\\injector.dll  (9 bytes)", editions::sha256_hex(b"MZ loader"))), "{hashes}");
    assert!(hashes.contains(&format!("{h}  game\\mods\\direct_exit.dll  (6 bytes)")), "{hashes}");
    assert!(hashes.contains("game\\mods\\my_own.dll  (9 bytes)"), "a DLL of the player's own is hashed too: {hashes}");
    assert!(hashes.contains("(missing)  game\\mods\\gone.dll"), "a recorded mod that is not there: {hashes}");
    // With settings.toml present it is carried too, and no longer listed as missing.
    std::fs::write(game.join("settings.toml"), "[direct_exit]\r\nenabled = true\r\n").unwrap();
    let files = report::contents(&s, &d, &report::SystemInfo::default(), "summary");
    assert!(report_file(&files, "game/settings.toml").unwrap().contains("[direct_exit]"));
    assert!(!report_file(&files, "missing.txt").unwrap_or_default().contains("settings.toml"));
    // The loader gone but the record left: still a mod layer, and the loader is listed as missing.
    std::fs::remove_file(game.join("injector.dll")).unwrap();
    let files = report::contents(&s, &d, &report::SystemInfo::default(), "summary");
    assert!(report_file(&files, "game-hashes.sha256").unwrap().contains("(missing)  game\\injector.dll"));

    // Without a mod layer (a build that has none): nothing of it, and nothing listed as missing.
    for f in ["mods.log", "settings.toml", "mods/revival.txt", "mods/direct_exit.dll", "mods/my_own.dll"] {
        std::fs::remove_file(game.join(f)).unwrap();
    }
    std::fs::remove_dir(game.join("mods")).unwrap();
    let files = report::contents(&s, &d, &report::SystemInfo::default(), "summary");
    assert!(files.iter().all(|(n, _)| !n.starts_with("game/")), "{:?}", files.iter().map(|f| &f.0).collect::<Vec<_>>());
    let hashes = report_file(&files, "game-hashes.sha256").unwrap();
    assert!(!hashes.contains("injector.dll") && !hashes.contains("mods\\"), "{hashes}");
    let missing = report_file(&files, "missing.txt").unwrap_or_default();
    assert!(!missing.contains("mods") && !missing.contains("settings.toml"), "{missing}");
    std::fs::remove_dir_all(&d).unwrap();
}

// ----- the real disc (opt-in) -------------------------------------------------------------------

/// The pipeline from a folder copy of the disc, music off (ripping and encoding need Windows).
/// Checks the edition, the three sound archives' fixed sizes, that both PE files changed and
/// the 211-byte settings record, and that a rebuild keeps a file the game wrote.
#[test]
#[ignore = "needs CYBERSTORM_PRISTINE pointing at a copy of the disc"]
fn real_disc_pipeline() {
    let Some(src) = std::env::var_os("CYBERSTORM_PRISTINE") else {
        panic!("set CYBERSTORM_PRISTINE to a folder copy of the disc");
    };
    let dest = scratch("real");
    let mut plan = Plan::new(Source::Folder(PathBuf::from(src)), dest.clone());
    plan.music = Music::Off;
    plan.smooth = true;
    let mut seen = Vec::new();
    let out = run(&plan, &mut |p| {
        if seen.last() != Some(&p.step) {
            seen.push(p.step);
        }
    })
    .unwrap();
    assert_eq!(seen, (1..=12).collect::<Vec<u8>>());
    assert_eq!(out.edition.id, "1.00a-en");
    let game = dest.join("game");
    for (n, size) in [(2, 21_107_994u64), (3, 35_168_363), (4, 171_410_526)] {
        assert_eq!(std::fs::metadata(game.join(format!("CYBDATA{n}.RBX"))).unwrap().len(), size);
    }
    let exe = std::fs::read(game.join("CSTORM.exe")).unwrap();
    let pristine_exe = std::fs::read(dest.join("pristine/CSTORM/CSTORM.exe")).unwrap();
    assert_ne!(exe, pristine_exe);
    assert_eq!(std::fs::metadata(game.join("CSTORM.SET")).unwrap().len(), 211);
    assert!(dest.join("pristine/manifest.sha256").is_file() && dest.join("install.log").is_file());
    // The Cybrid pictures are fitted in the game folder's CYBDATA1.RBX, never in the pristine copy.
    assert_fitted(&game, &out.edition);
    assert_eq!(editions::sha256_hex(&std::fs::read(dest.join("pristine/CSTORM/CYBDATA1.RBX")).unwrap()), out.edition.cybdata1_sha256);
    assert!(out.steps[4].notes.iter().any(|n| n.contains("9 Cybrid picture sets fitted")), "{:?}", out.steps[4].notes);
    println!("{}", std::fs::read_to_string(dest.join("install.log")).unwrap());

    // A rebuild keeps a saved game and the fixed archives, and re-applies the table.
    std::fs::write(game.join("MYSAVE.CBM"), b"saved").unwrap();
    let mut s = out.settings.clone();
    s.smooth = false;
    let steps = rebuild_game(&s, &mut |_| {}).unwrap();
    assert!(steps[0].notes.iter().any(|n| n.contains("MYSAVE.CBM")));
    assert!(steps[0].notes.iter().any(|n| n.contains("CYBDATA4.RBX") && n.contains("sound fix")));
    assert!(steps[0].notes.iter().any(|n| n.contains("kept CYBDATA1.RBX") && n.contains("fitted Cybrid pictures")), "{:?}", steps[0].notes);
    assert!(steps[0].notes.iter().any(|n| n.contains("already holds the fitted Cybrid pictures; skipped")), "{:?}", steps[0].notes);
    assert_fitted(&game, &out.edition);
    assert_eq!(std::fs::read(game.join("MYSAVE.CBM")).unwrap(), b"saved");
    assert_ne!(std::fs::read(game.join("CSTORM.exe")).unwrap(), exe, "scale 1 differs from scale 2");
}

/// The pipeline with Sierra's 1.1 update ticked, from a folder copy of the disc and the player's
/// own `CSTORM11.EXE` (no download): the update layer holds the 26 kept files with their recorded
/// hashes and no `SIGSINST.EXE`, the edition is 1.10, the game folder holds the updated files,
/// and a second install with the box off takes the layer away and gives the 1.00 game back.
/// Needs `CYBERSTORM_PRISTINE`, `CYBERSTORM_UPDATE_FILE` and `LOCALAPPDATA` (a scratch folder:
/// the update file is copied into its `CyberStormRevival\downloads`).
#[test]
#[ignore = "needs CYBERSTORM_PRISTINE, CYBERSTORM_UPDATE_FILE and LOCALAPPDATA"]
fn real_update_pipeline() {
    let (Some(src), Some(file)) = (std::env::var_os("CYBERSTORM_PRISTINE"), std::env::var_os("CYBERSTORM_UPDATE_FILE")) else {
        panic!("set CYBERSTORM_PRISTINE and CYBERSTORM_UPDATE_FILE");
    };
    assert!(std::env::var_os("LOCALAPPDATA").is_some(), "set LOCALAPPDATA to a scratch folder");
    let dest = scratch("real-update");
    let mut plan = Plan::new(Source::Folder(PathBuf::from(&src)), dest.clone());
    plan.music = Music::Off;
    plan.official_update = true;
    plan.update_file = Some(PathBuf::from(&file));
    let mut details = Vec::new();
    let out = run(&plan, &mut |p| {
        if p.step == 3 && details.last() != Some(&p.detail) {
            details.push(p.detail.clone());
        }
    })
    .unwrap();
    assert_eq!(out.update, UpdateResult::Applied);
    assert_eq!(out.edition.id, "1.10a-en");
    assert!(out.settings.official_update);
    assert!(details.iter().any(|d| d == "Checking the file"), "{details:?}");
    assert!(details.iter().any(|d| d == "Applying the update: CSTORM.EXE"), "{details:?}");
    let layer = dest.join("pristine").join("update-1.10");
    let manifest = parse_manifest(&std::fs::read_to_string(layer.join("manifest.sha256")).unwrap()).unwrap();
    assert_eq!(manifest.len(), 26);
    for (p, h) in &manifest {
        let o = missionforce_cyberstorm_revival::update::output(p).unwrap();
        assert_eq!(h, o.sha256, "{p}");
        assert_eq!(&editions::sha256_hex(&std::fs::read(layer.join(p.replace('\\', "/"))).unwrap()), h, "{p}");
    }
    let game = dest.join("game");
    assert!(!std::fs::read_dir(&game).unwrap().flatten().any(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("SIGSINST.EXE")));
    assert!(game.join("DOC").join("CHEAT.TXT").is_file());
    assert_fitted(&game, &out.edition);
    let ini = std::fs::read(game.join("CSTORM.INI")).unwrap();
    assert_eq!(editions::sha256_hex(&ini), missionforce_cyberstorm_revival::update::output("CSTORM.INI").unwrap().sha256);
    // The DLL in the game folder is 1.10's with D1, which differs from 1.00's with D1.
    let dll = std::fs::read(game.join("CWARSDLL.DLL")).unwrap();
    println!("{}", std::fs::read_to_string(dest.join("install.log")).unwrap());

    // A changed file in the layer stops a rebuild with a check failure (and changes nothing).
    let exe_path = layer.join("CSTORM.EXE");
    let good = std::fs::read(&exe_path).unwrap();
    let mut bad = good.clone();
    bad[0x400] ^= 1;
    std::fs::write(&exe_path, &bad).unwrap();
    let e = rebuild_game(&out.settings, &mut |_| {}).unwrap_err().to_string();
    assert!(e.contains("no longer match their list"), "{e}");
    std::fs::write(&exe_path, &good).unwrap();
    rebuild_game(&out.settings, &mut |_| {}).unwrap();

    // A second install with the box off: the layer goes, and the game is 1.00 again.
    std::fs::write(game.join("MYSAVE.CBM"), b"saved").unwrap();
    plan.official_update = false;
    plan.update_file = None;
    let out2 = run(&plan, &mut |_| {}).unwrap();
    assert_eq!(out2.update, UpdateResult::NotAsked);
    assert_eq!(out2.edition.id, "1.00a-en");
    assert!(!layer.exists());
    // The 1.1 archive kept from the first install is refitted from the disc's for 1.00.
    assert_fitted(&game, &out2.edition);
    assert_ne!(std::fs::read(game.join("CWARSDLL.DLL")).unwrap(), dll);
    assert_eq!(std::fs::read(game.join("MYSAVE.CBM")).unwrap(), b"saved");
    assert!(!game.join("DOC").exists() && !game.join("PATCH.TXT").exists(), "the update's own files went with it");
    assert!(out2.steps[4].notes.iter().any(|n| n.contains("took away") && n.contains("PATCH.TXT")), "{:?}", out2.steps[4].notes);
}

/// The pipeline from a GOG copy (`CYBERSTORM_GOG`, an unpacked or installed GOG folder; never
/// in the repo), music off: the edition is GOG's, GOG's own files and root saves stay out of
/// the pristine copy, the update box is not applied to it, the music-off build imports the
/// system's WINMM.dll (P5OFF), and the GOG folder is exactly as it was before.
#[test]
#[ignore = "needs CYBERSTORM_GOG pointing at a GOG copy"]
fn real_gog_pipeline() {
    let Some(src) = std::env::var_os("CYBERSTORM_GOG") else { panic!("set CYBERSTORM_GOG") };
    // Work on a copy with a planted save and uninstaller, as an installed GOG folder has.
    let gog = scratch("real-gog-src");
    copy_dir(Path::new(&src), &gog);
    std::fs::write(gog.join("MYGAME.CBS"), b"a player's save").unwrap();
    std::fs::write(gog.join("unins000.exe"), b"MZ dummy").unwrap();
    let before = folder_hashes(&gog);
    let dest = scratch("real-gog");
    let mut plan = Plan::new(Source::Folder(gog.clone()), dest.clone());
    plan.music = Music::Off;
    plan.official_update = true; // ticked anyway: GOG's game already has it, so nothing is applied
    let out = run(&plan, &mut |_| {}).unwrap();
    assert_eq!(out.edition.id, "gog-1.1-en");
    assert!(matches!(out.update, UpdateResult::NotNeeded(_)), "{:?}", out.update);
    assert_fitted(&dest.join("game"), &out.edition);
    assert!(!dest.join("pristine").join("update-1.10").exists());
    let p = dest.join("pristine").join("CSTORM");
    for gone in ["MYGAME.CBS", "unins000.exe", "goggame-2099484877.info", "app", "tmp", "__redist", "commonappdata"] {
        assert!(!p.join(gone).exists(), "{gone} must not be copied");
    }
    for kept in ["SAMPLE.CBM", "_inmm.dll", "MUSIC", "QSTART", "CSTORM.SET"] {
        assert!(p.join(kept).exists(), "{kept} must be copied");
    }
    let game = dest.join("game");
    let exe = std::fs::read(game.join("CSTORM.exe")).unwrap();
    assert!(exe.windows(9).any(|w| w == b"WINMM.dll"), "music off imports the system's WINMM.dll");
    assert!(!exe.windows(9).any(|w| w == b"_INMM.dll"));
    // The player's in-game settings survive a rebuild.
    let mut set = std::fs::read(game.join("CSTORM.SET")).unwrap();
    set[0x04] ^= 1;
    std::fs::write(game.join("CSTORM.SET"), &set).unwrap();
    rebuild_game(&out.settings, &mut |_| {}).unwrap();
    assert_eq!(std::fs::read(game.join("CSTORM.SET")).unwrap()[0x04], set[0x04], "CSTORM.SET kept on rebuild");
    assert_eq!(folder_hashes(&gog), before, "the GOG folder is never written to");
    // An install folder inside the GOG folder is refused.
    let inside = Plan::new(Source::Folder(gog.clone()), gog.join("Revival"));
    assert!(run(&inside, &mut |_| {}).unwrap_err().to_string().contains("the folder the game is read from"));
    assert!(!gog.join("Revival").exists());
}

/// Installing a GOG copy over a disc install (or the other way) leaves nothing of the old
/// source in the game folder: the disc's MANUAL folder goes, the sound fix is redone from the
/// new archives, and a saved game stays. Needs CYBERSTORM_PRISTINE and CYBERSTORM_GOG.
#[test]
#[ignore = "needs CYBERSTORM_PRISTINE and CYBERSTORM_GOG"]
fn real_source_switch_leaves_nothing_of_the_old_source() {
    let (Some(disc), Some(gog)) = (std::env::var_os("CYBERSTORM_PRISTINE"), std::env::var_os("CYBERSTORM_GOG")) else {
        panic!("set CYBERSTORM_PRISTINE and CYBERSTORM_GOG");
    };
    let dest = scratch("real-switch");
    let mut plan = Plan::new(Source::Folder(PathBuf::from(&disc)), dest.clone());
    plan.music = Music::Off;
    run(&plan, &mut |_| {}).unwrap();
    let game = dest.join("game");
    assert!(game.join("MANUAL").is_dir());
    std::fs::write(game.join("MYSAVE.CBS"), b"saved").unwrap();
    plan.source = Source::Folder(PathBuf::from(&gog));
    let out = run(&plan, &mut |_| {}).unwrap();
    assert_eq!(out.edition.id, "gog-1.1-en");
    // A build carrying the offline help writes its own MANUAL folder for every
    // source, so what must be gone is everything of the disc's in it (its viewer, its kept copy
    // and its help DLLs), leaving exactly Revival's help files, the topic names and the pages folder.
    if has_offline_help() {
        let mut left: Vec<String> =
            std::fs::read_dir(game.join("MANUAL")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        let mut want: Vec<String> = HELP_FILES
            .iter()
            .map(|s| s.to_string())
            .chain([missionforce_cyberstorm_revival::helpmap::PAGES_DIR.to_string(), missionforce_cyberstorm_revival::helpmap::TOPICS_NAME.to_string()])
            .collect();
        want.sort();
        assert_eq!(left, want, "only Revival's help is left in MANUAL; the disc's files went with the disc copy");
        assert!(!is_16_bit_program(&std::fs::read(game.join("MANUAL").join(missionforce_cyberstorm_revival::helpmap::OPENER_NAME)).unwrap()), "the opener, not the disc's viewer");
    } else {
        assert!(!game.join("MANUAL").exists(), "the disc's MANUAL folder went with the disc copy");
    }
    assert!(out.steps[1].notes.iter().any(|n| n.contains("unchanged files of the old copy")), "{:?}", out.steps[1].notes);
    assert!(out.steps[6].notes.iter().any(|n| n.contains("sounds decoded")), "the sound fix ran again: {:?}", out.steps[6].notes);
    // Step 5 keeps the help files Revival wrote into MANUAL (step 11 rewrites them), but none of the
    // disc's own MANUAL files: those are taken away with the disc copy, not kept as the player's.
    let disc_manual: Vec<String> = std::fs::read_dir(PathBuf::from(&disc).join("CSTORM").join("MANUAL"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !(has_offline_help() && n.eq_ignore_ascii_case(missionforce_cyberstorm_revival::helpmap::OPENER_NAME)))
        .collect();
    assert!(disc_manual.len() > 5, "the disc's MANUAL folder was read: {disc_manual:?}");
    for name in &disc_manual {
        let kept = format!("MANUAL\\{name}");
        assert!(!out.steps[4].notes.iter().any(|n| n.split([',', ':']).any(|k| k.trim().eq_ignore_ascii_case(&kept))), "{kept} kept: {:?}", out.steps[4].notes);
    }
    assert_eq!(std::fs::read(game.join("MYSAVE.CBS")).unwrap(), b"saved");
}

/// The game folder's CYBDATA1.RBX is the edition's pinned archive with the Cybrid pictures
/// fitted, recorded in audio-fix.sha256, and its nine Cybrid sets are twelve 80 x 80 pictures each.
fn assert_fitted(game: &Path, e: &editions::Edition) {
    let bytes = std::fs::read(game.join("CYBDATA1.RBX")).unwrap();
    assert_eq!(editions::sha256_hex(&bytes), e.cybdata1_fitted_sha256, "{}", e.id);
    let record = std::fs::read_to_string(game.parent().unwrap().join("audio-fix.sha256")).unwrap();
    assert!(record.contains(&format!("{}  CYBDATA1.RBX", e.cybdata1_fitted_sha256)), "{record}");
    let a = missionforce_cyberstorm_revival::rbx::Archive::parse(&bytes).unwrap();
    for c in 9..=17u8 {
        let f = &a.entries.iter().find(|x| x.name == picture::dmgmin_name(c)).unwrap().data;
        assert_eq!(picture::fit_set_cell(c, f).unwrap(), picture::SetFit::AlreadyFitted, "chassis {c}");
    }
}

/// Copy every file under `from` into `to`, keeping the layout (works on every host, unlike `cp`).
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

/// (relative path, SHA-256) of every file under `dir`, sorted.
fn folder_hashes(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.strip_prefix(dir).unwrap().to_string_lossy().into_owned(), editions::sha256_hex(&std::fs::read(&p).unwrap())));
            }
        }
    }
    out.sort();
    out
}

/// The patched executable for each look (sharp, smoothed) with the default options (P1, P3, P5,
/// P6, P7, P8 and the cave with the CSFIT.DLL import), built exactly as step 8 builds it, must
/// hash to the pinned reference. It covers the fit zoom; group F (Y1 to Y5 and Y7, the fixes for a
/// player's Cybrid); Y6 with cave K, the defeat record; and group L with cave L, the parts lock;
/// with the Cybrid shop on, also S1 to S3 (the combined design table, its references and the shop
/// calls), and with refit cave L's refit form. The game keeps its own help command text. A change here means the table or the cave changed:
/// update on purpose. The 1.00 DLL with D1 and D2 is pinned the same way.
#[test]
#[ignore = "needs CYBERSTORM_PRISTINE pointing at a copy of the disc"]
fn reference_exe_hashes() {
    let Some(src) = std::env::var_os("CYBERSTORM_PRISTINE") else {
        panic!("set CYBERSTORM_PRISTINE to a folder copy of the disc");
    };
    let pristine = std::fs::read(PathBuf::from(src).join("CSTORM").join("CSTORM.exe")).unwrap();
    let table = patch::load(patch::tables::CSTORM_1_00A_EN).unwrap();
    let o = GameOptions::from(&Settings::default());
    let select = |p: &patch::Patch| exe_patch_selected(p, &o);
    // (smooth, cybrids_for_sale, cybrid_refit, sha256): the Cybrid choices off/off (the
    // default), shop on with the parts locked, and shop on with refit; refit without the shop is
    // built as off/off (checked below).
    let reference = [
        (false, false, false, "e84cc7784e4f4b774cb4b0f3e682cc5f6388af8cc0822c97babba1a40c10d41a"),
        (true, false, false, "460e2b06ad08ca0410a04d809d121de5d05ce1cd13b22a87b37a7850ea098192"),
        (false, true, false, "c52ad5d3d3777efa1518225e6c498d01fa449634aa7305971815d5501db1ad37"),
        (false, true, true, "71c90eed5e31619e3a6d9debe562cfded7b7e2048a04479dd26dd9f6bf0901d6"),
    ];
    let map = cave::EngineMap::from_table(&table).unwrap();
    for (smooth, shop, refit, want) in reference {
        let mut b = pristine.clone();
        let pe = pe::Pe::parse(&b).unwrap();
        patch::apply(&pe, &mut b, &table, &select).unwrap();
        pe.neutralise_relocs(&mut b, &patch::ranges(&table, &select)).unwrap();
        cave::apply(&mut b, smooth, shop, refit, &map).unwrap();
        println!("1.00a-en smooth={smooth} shop={shop} refit={refit} sha256 {}", editions::sha256_hex(&b));
        if let Some(dd) = std::env::var_os("CYBERSTORM_DUMP") {
            std::fs::write(PathBuf::from(dd).join(format!("1.00a-en-{}-shop{}-refit{}.exe", if smooth { "smooth" } else { "sharp" }, u8::from(shop), u8::from(refit))), &b).unwrap();
        }
        assert_eq!(editions::sha256_hex(&b), want, "smooth {smooth} shop {shop} refit {refit}");
    }
    // Refit without the shop is the off/off build.
    {
        let mut b = pristine.clone();
        let pe = pe::Pe::parse(&b).unwrap();
        patch::apply(&pe, &mut b, &table, &select).unwrap();
        pe.neutralise_relocs(&mut b, &patch::ranges(&table, &select)).unwrap();
        cave::apply(&mut b, false, false, true, &map).unwrap();
        assert_eq!(editions::sha256_hex(&b), reference[0].3, "refit without the shop");
    }
    // The DLL with D1 and D2, built exactly as step 6 builds it (recorded 2026-11-27).
    const DLL_REFERENCE_100: &str = "5fbb78fd5a1218ead84e70d59be530151e2a617bc92c421d6616e2acffd40a25";
    let mut d = std::fs::read(PathBuf::from(std::env::var_os("CYBERSTORM_PRISTINE").unwrap()).join("CSTORM").join("CWARSDLL.DLL")).unwrap();
    let dtable = patch::load(patch::tables::CWARSDLL_1_00A_EN).unwrap();
    let pe = pe::Pe::parse(&d).unwrap();
    let applied = patch::apply(&pe, &mut d, &dtable, &|p| !p.optional).unwrap();
    pe.neutralise_relocs(&mut d, &patch::ranges(&dtable, &|p| !p.optional)).unwrap();
    println!("1.00a-en DLL applied {applied:?} sha256 {}", editions::sha256_hex(&d));
    assert_eq!(editions::sha256_hex(&d), DLL_REFERENCE_100, "1.00a-en DLL");
    if let Some(dd) = std::env::var_os("CYBERSTORM_DUMP") {
        std::fs::write(PathBuf::from(dd).join("1.00a-en-CWARSDLL.DLL"), &d).unwrap();
    }
}

// ----- install record ---------------------------------------------------------------------------

#[test]
fn install_record_round_trips() {
    let dir = Path::new(r#"C:\Games\Cyber "Storm""#);
    let text = record_text(dir, "1.00a-en");
    assert!(text.contains("edition = \"1.00a-en\""));
    assert!(text.contains("official_update = false"));
    assert!(record_text(dir, "1.10a-en").contains("official_update = true"));
    assert_eq!(parse_record(&text).as_deref(), Some(dir));
    assert_eq!(parse_record("install_dir = \"\""), None);
    assert_eq!(parse_record("not toml at all ["), None);
}

// ----- Remove ----------------------------------------------------------------------------

/// Write `text` to `root/rel` (`/`-separated), creating folders.
fn put(root: &Path, rel: &str, text: &str) -> PathBuf {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, text).unwrap();
    p
}

/// A scratch PC: an install folder with a disc copy, a game folder holding disc files, Revival's
/// outputs, music, two saves and a player's own file, a player's file beside the install, a
/// data folder with records and logs, a shortcut, two report zips (one changed since) and a
/// created parent folder. Returns (root, install dir, data dir, created record).
fn remove_fixture(name: &str) -> (PathBuf, PathBuf, PathBuf, created::Created) {
    let root = scratch(name);
    let games = root.join("Games");
    let dest = games.join("CyberStorm");
    let manifest = "aa  CSTORM\\CSTORM.exe\r\nbb  CSTORM\\AVI\\CSINTRO.AVI\r\ncc  CSTORM\\SAMPLE.CBM\r\ndd  ver.txt\r\n";
    put(&dest, "pristine/manifest.sha256", manifest);
    for f in ["pristine/CSTORM/CSTORM.exe", "pristine/CSTORM/AVI/CSINTRO.AVI", "pristine/CSTORM/SAMPLE.CBM", "pristine/ver.txt"] {
        put(&dest, f, "disc");
    }
    for f in ["game/CSTORM.exe", "game/AVI/CSINTRO.AVI", "game/SAMPLE.CBM", "game/CSTORM.SET", "game/WINMX.DLL", "game/winmx.ini", "game/Music/Track02.ogg"] {
        put(&dest, f, "ours");
    }
    put(&dest, "game/l5save.cbs", "save");
    put(&dest, "game/career1.cbm", "career");
    put(&dest, "game/my-notes.txt", "player");
    put(&dest, "game/Music/my-song.ogg", "player");
    for f in INSTALL_FILES_FOR_TEST {
        put(&dest, f, "ours");
    }
    put(&dest, "readme-from-pat.txt", "player");
    let data = root.join("LocalAppData").join("CyberStormRevival");
    put(&data, "install.toml", "x");
    put(&data, "created.toml", "x");
    put(&data, "music.toml", "muted = true");
    put(&data, "logs/launcher-2026-11-18.log", "log");
    put(&data, "logs/launcher-2026-11-17.log.1", "log");
    put(&data, "logs/pat.txt", "player");
    let desktop = root.join("Desktop");
    let lnk = put(&desktop, "MissionForce CyberStorm Revival.lnk", "lnk");
    let zip_same = put(&desktop, "report-1.zip", "zip one");
    let zip_changed = put(&desktop, "report-2.zip", "zip two");
    let mut c = created::Created::default();
    c.set_shortcut(&lnk);
    c.add_created_dirs(&[games.clone(), dest.clone()]);
    c.add_report(&zip_same, &editions::sha256_hex(b"zip one"));
    c.add_report(&zip_changed, &editions::sha256_hex(b"something else"));
    (root, dest, data, c)
}

/// The install folder's own files, as remove.rs names them.
const INSTALL_FILES_FOR_TEST: [&str; 3] = ["audio-fix.sha256", "install.log", "launcher.toml"];

/// Names of `paths` relative to `root`, `/`-joined and sorted, for readable asserts.
fn names(root: &Path, paths: &[PathBuf]) -> Vec<String> {
    let mut v: Vec<String> = paths.iter().map(|p| p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/")).collect();
    v.sort();
    v
}

#[test]
fn remove_plans_only_what_revival_made() {
    assert_eq!(INSTALL_FILES_FOR_TEST, remove::INSTALL_FILES);
    let (root, dest, data, c) = remove_fixture("remove-plan");
    let protected = vec![root.join("Desktop")];
    let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &protected };
    let p = remove::plan(&w, &c).unwrap();
    assert_eq!(names(&root, &p.saves), ["Games/CyberStorm/game/career1.cbm", "Games/CyberStorm/game/l5save.cbs"]);
    assert_eq!(
        names(&root, &p.kept),
        ["Games/CyberStorm/game/Music/my-song.ogg", "Games/CyberStorm/game/my-notes.txt", "Games/CyberStorm/readme-from-pat.txt"]
    );
    assert_eq!(names(&root, &p.kept_outside.iter().map(|(f, _)| f.clone()).collect::<Vec<_>>()), ["Desktop/report-2.zip"]);
    let del = names(&root, &p.delete);
    for must in [
        "Desktop/MissionForce CyberStorm Revival.lnk",
        "Desktop/report-1.zip",
        "Games/CyberStorm/game/AVI/CSINTRO.AVI",
        "Games/CyberStorm/game/SAMPLE.CBM",
        "Games/CyberStorm/game/Music/Track02.ogg",
        "Games/CyberStorm/game/winmx.ini",
        "Games/CyberStorm/pristine/manifest.sha256",
        "Games/CyberStorm/pristine/ver.txt",
        "Games/CyberStorm/launcher.toml",
        "LocalAppData/CyberStormRevival/created.toml",
        "LocalAppData/CyberStormRevival/music.toml",
        "LocalAppData/CyberStormRevival/logs/launcher-2026-11-17.log.1",
    ] {
        assert!(del.contains(&must.to_string()), "{must} should be deleted; plan: {del:?}");
    }
    for never in ["Desktop/report-2.zip", "LocalAppData/CyberStormRevival/logs/pat.txt", "Games/CyberStorm/readme-from-pat.txt"] {
        assert!(!del.contains(&never.to_string()), "{never} must not be deleted");
    }
    assert_eq!(del.len(), 22, "{del:?}");
    // Planning touched nothing.
    assert!(dest.join("game/CSTORM.exe").is_file());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn remove_takes_the_bundled_help_copy() {
    // The Game manual button's copy in the data folder, its
    // pages (those its manifest lists), WebView2's data folder and, in the game folder, the
    // loader, its licence and the pages go; a player's file in either pages folder stays.
    let (root, dest, data, c) = remove_fixture("remove-manual");
    let manifest = "aa  html\\contents.htm\nbb  images\\a.gif\n";
    for f in ["METALSTO.chm", "MVIEWER2.EXE", "RBXIT-HELP-LICENSE.txt", "RBXIT-HELP-README.txt", "WebView2Loader.dll", "WebView2-LICENSE.txt"] {
        put(&data, &format!("manual/{f}"), "x");
    }
    put(&data, "manual/my-notes.txt", "player");
    put(&data, "manual/pages/manifest.sha256", manifest);
    put(&data, "manual/pages/html/contents.htm", "page");
    put(&data, "manual/pages/images/a.gif", "picture");
    put(&data, "manual/pages/html/pat.htm", "player");
    put(&data, "manual-webview/EBWebView/Default/Preferences", "engine");
    put(&data, "manual-webview/EBWebView/Local State", "engine");
    put(&data, "logs/manual-window.log", "window steps");
    put(&dest, "game/MANUAL/WebView2Loader.dll", "x");
    put(&dest, "game/MANUAL/WebView2-LICENSE.txt", "x");
    put(&dest, "game/MANUAL/pages/manifest.sha256", manifest);
    put(&dest, "game/MANUAL/pages/html/contents.htm", "page");
    put(&dest, "game/MANUAL/pages/images/a.gif", "picture");
    put(&dest, "game/MANUAL/pages/html/pat.htm", "player");
    let protected = vec![root.join("Desktop")];
    let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &protected };
    let p = remove::plan(&w, &c).unwrap();
    let del = names(&root, &p.delete);
    for f in [
        "manual/METALSTO.chm",
        "manual/MVIEWER2.EXE",
        "manual/RBXIT-HELP-LICENSE.txt",
        "manual/RBXIT-HELP-README.txt",
        "manual/WebView2Loader.dll",
        "manual/WebView2-LICENSE.txt",
        "manual/pages/manifest.sha256",
        "manual/pages/html/contents.htm",
        "manual/pages/images/a.gif",
        "manual-webview/EBWebView/Default/Preferences",
        "manual-webview/EBWebView/Local State",
        "logs/manual-window.log",
    ] {
        let must = format!("LocalAppData/CyberStormRevival/{f}");
        assert!(del.contains(&must), "{must} should be deleted; plan: {del:?}");
    }
    for f in ["MANUAL/WebView2Loader.dll", "MANUAL/WebView2-LICENSE.txt", "MANUAL/pages/manifest.sha256", "MANUAL/pages/html/contents.htm", "MANUAL/pages/images/a.gif"] {
        let must = format!("Games/CyberStorm/game/{f}");
        assert!(del.contains(&must), "{must} should be deleted; plan: {del:?}");
    }
    assert!(!del.iter().any(|d| d.ends_with("my-notes.txt") || d.ends_with("pat.htm")), "a player's files stay: {del:?}");
    assert!(names(&root, &p.kept).contains(&"Games/CyberStorm/game/MANUAL/pages/html/pat.htm".to_string()));
    for d in ["manual", "pages", "manual-webview", "EBWebView"] {
        assert!(p.dirs.iter().any(|x| x.ends_with(d)), "the {d} folder is removed when empty");
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn remove_takes_sierras_update_and_its_download() {
    let (root, dest, data, c) = remove_fixture("remove-update");
    put(&dest, "pristine/update-1.10/manifest.sha256", "aa  CSTORM.EXE\r\nbb  DOC\\CHEAT.TXT\r\n");
    put(&dest, "pristine/update-1.10/CSTORM.EXE", "update");
    put(&dest, "pristine/update-1.10/DOC/CHEAT.TXT", "update");
    put(&dest, "pristine/update-1.10/notes-by-pat.txt", "player");
    put(&dest, "pristine/update-1.10.part/PATCH.TXT", "half-written");
    put(&dest, "game/DOC/CHEAT.TXT", "update");
    put(&dest, "game/DOC/my-tactics.txt", "player");
    put(&dest, "game/QSTART/MYSAVE.CBS", "a save made in the folder the dialog remembered");
    put(&dest, "game/QSTART/CSTORM.SET", "the game's settings, written where the dialog left it");
    put(&data, "downloads/CSTORM11.EXE", "sierra");
    put(&data, "downloads/CSTORM11.EXE.part", "half");
    put(&data, "downloads/other.zip", "player");
    put(&dest, "launcher.toml", "edition = \"1.10a-en\"\nofficial_update = true\n");
    let protected = vec![root.join("Desktop")];
    let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &protected };
    let p = remove::plan(&w, &c).unwrap();
    let del = names(&root, &p.delete);
    for must in [
        "Games/CyberStorm/pristine/update-1.10/manifest.sha256",
        "Games/CyberStorm/pristine/update-1.10/CSTORM.EXE",
        "Games/CyberStorm/pristine/update-1.10/DOC/CHEAT.TXT",
        "Games/CyberStorm/pristine/update-1.10.part/PATCH.TXT",
        "Games/CyberStorm/game/DOC/CHEAT.TXT",
        "Games/CyberStorm/game/QSTART/CSTORM.SET",
        "LocalAppData/CyberStormRevival/downloads/CSTORM11.EXE",
        "LocalAppData/CyberStormRevival/downloads/CSTORM11.EXE.part",
    ] {
        assert!(del.contains(&must.to_string()), "{must} should be deleted; plan: {del:?}");
    }
    let kept = names(&root, &p.kept);
    for k in ["Games/CyberStorm/pristine/update-1.10/notes-by-pat.txt", "Games/CyberStorm/game/DOC/my-tactics.txt"] {
        assert!(kept.contains(&k.to_string()), "{k} kept; {kept:?}");
    }
    assert!(!del.iter().any(|d| d.ends_with("other.zip")));
    assert!(names(&root, &p.saves).contains(&"Games/CyberStorm/game/QSTART/MYSAVE.CBS".to_string()), "a save in a subfolder is offered too");
    assert!(p.update_file && !p.from_gog);
    assert!(p.dirs.iter().any(|d| d.ends_with("downloads")));

    // A layer folder without its list: nothing is planned at all.
    std::fs::remove_file(dest.join("pristine/update-1.10/manifest.sha256")).unwrap();
    let e = remove::plan(&w, &c).unwrap_err().to_string();
    assert!(e.contains("no list of Revival's files"), "{e}");
    std::fs::remove_dir_all(&root).unwrap();
}

/// The mod layer: Uninstall takes the loader, its log and settings, Revival's
/// record and the mods that record names, and keeps a file of the player's own in `mods`.
#[test]
fn remove_takes_the_mod_layer() {
    let (root, dest, data, c) = remove_fixture("remove-modlayer");
    let h = editions::sha256_hex(b"x");
    put(&dest, "game/mods/revival.txt", &format!("loader = 2\r\nedition = gog-1.1-en\r\ngame_sha256 = {h}\r\nmod = direct_exit {h}\r\nmod = ..\\CSTORM {h}\r\n"));
    for f in ["game/injector.dll", "game/settings.toml", "game/mods.log", "game/mods/direct_exit.dll"] {
        put(&dest, f, "ours");
    }
    put(&dest, "game/mods/my-own-mod.dll", "player");
    put(&dest, "game/QSTART/settings.toml", "player");
    let protected = vec![root.join("Desktop"), root.join("Documents")];
    let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &protected };
    let p = remove::plan(&w, &c).unwrap();
    let del = names(&root, &p.delete);
    for must in ["game/injector.dll", "game/settings.toml", "game/mods.log", "game/mods/revival.txt", "game/mods/direct_exit.dll"] {
        assert!(del.contains(&format!("Games/CyberStorm/{must}")), "{must} should be deleted; plan: {del:?}");
    }
    assert_eq!(del.len(), 22 + 5, "{del:?}");
    let kept = names(&root, &p.kept);
    for keep in ["game/mods/my-own-mod.dll", "game/QSTART/settings.toml"] {
        assert!(kept.contains(&format!("Games/CyberStorm/{keep}")), "{keep} is the player's; kept: {kept:?}");
    }
    let out = remove::execute(&p, None);
    assert!(out.failed.is_empty(), "{:?}", out.failed);
    assert!(!dest.join("game/injector.dll").exists() && !dest.join("game/mods/revival.txt").exists());
    assert!(dest.join("game/mods/my-own-mod.dll").is_file(), "the player's file and its folder stay");
    std::fs::remove_dir_all(&root).unwrap();

    // A mod Revival itself installed (write_mod_layer, as step 8 does) is taken away by
    // Uninstall as well, and the player's own file in mods stays.
    let (root, dest, data, c) = remove_fixture("remove-modlayer-installed");
    let game = dest.join("game");
    put(&dest, "game/mods/my-own-mod.dll", "player");
    let protected = vec![root.join("Desktop"), root.join("Documents")];
    write_mod_layer(&game, "gog-1.1-en", &h, Some((b"MZ loader", "test")), &[test_mod("direct_exit", b"MZ direct")]).unwrap();
    assert!(game.join("mods/direct_exit.dll").is_file());
    let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &protected };
    let p = remove::plan(&w, &c).unwrap();
    let del = names(&root, &p.delete);
    assert!(del.contains(&"Games/CyberStorm/game/mods/direct_exit.dll".to_string()), "{del:?}");
    let out = remove::execute(&p, None);
    assert!(out.failed.is_empty(), "{:?}", out.failed);
    assert!(!game.join("mods/direct_exit.dll").exists() && !game.join("injector.dll").exists() && !game.join("mods/revival.txt").exists());
    assert!(game.join("mods/my-own-mod.dll").is_file());
    std::fs::remove_dir_all(&root).unwrap();
}

/// Uninstall takes the mod layer away on each of the three editions the record names:
/// the layer Revival wrote for that edition, with a mod, and nothing of the
/// player's in mods\. The real game's Uninstall under Wine is tools/remove-test.sh (the disc).
#[test]
fn remove_takes_the_mod_layer_on_each_edition() {
    for edition in modlayer::EDITIONS {
        let (root, dest, data, c) = remove_fixture(&format!("remove-modlayer-{edition}"));
        let game = dest.join("game");
        put(&dest, "launcher.toml", &format!("edition = \"{edition}\"\n"));
        put(&dest, "game/mods/my-own-mod.dll", "player");
        let h = editions::sha256_hex(b"program");
        write_mod_layer(&game, edition, &h, Some((b"MZ loader", "test")), &[test_mod("direct_exit", b"MZ direct")]).unwrap();
        put(&dest, "game/settings.toml", "[direct_exit]\r\nenabled = true\r\n");
        put(&dest, "game/mods.log", "Mod loader 2: ...\r\n");
        assert!(std::fs::read_to_string(game.join("mods/revival.txt")).unwrap().contains(&format!("edition = {edition}")));
        let protected = vec![root.join("Desktop"), root.join("Documents")];
        let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &protected };
        let out = remove::execute(&remove::plan(&w, &c).unwrap(), None);
        assert!(out.failed.is_empty(), "{edition}: {:?}", out.failed);
        for gone in ["injector.dll", "settings.toml", "mods.log", "mods/revival.txt", "mods/direct_exit.dll"] {
            assert!(!game.join(gone).exists(), "{edition}: {gone} is left after Uninstall");
        }
        assert!(game.join("mods/my-own-mod.dll").is_file(), "{edition}: the player's file stays");
        std::fs::remove_dir_all(&root).unwrap();
    }
}

/// A mod as Revival embeds it: its description and its DLL's bytes.
fn test_mod(name: &str, dll: &[u8]) -> (modlayer::Description, Vec<u8>) {
    let d = modlayer::Description::parse(&format!("name = \"{name}\"\nabout = \"A test mod.\"\n")).unwrap();
    (d, dll.to_vec())
}

/// What step 8 writes for the mod layer. With the loader and two mods: the loader, both
/// DLLs and a record naming both with their hashes, in order. A rebuild that no longer installs a
/// mod deletes its DLL and keeps the player's own; a rebuild without the loader takes the loader,
/// the record and every mod Revival installed away. A build without the mod layer embeds no mod.
#[test]
fn the_record_lists_the_mods_revival_installs() {
    let d = scratch("modlayer-mods");
    let game = d.join("game");
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::write(game.join("mods/my_own.dll"), b"MZ player").unwrap();
    std::fs::write(game.join("settings.toml"), "[direct_exit]\r\nenabled = false\r\n").unwrap();
    let exe = editions::sha256_hex(b"program");
    let mods = [test_mod("direct_exit", b"MZ direct"), test_mod("probe_hook", b"MZ probe")];
    let (notes, hashes) = write_mod_layer(&game, "1.10a-en", &exe, Some((b"MZ loader", "test")), &mods).unwrap();
    let record = std::fs::read_to_string(game.join("mods/revival.txt")).unwrap();
    let lines: Vec<&str> = record.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(
        lines,
        [
            "loader = 2".to_string(),
            "edition = 1.10a-en".to_string(),
            format!("game_sha256 = {exe}"),
            format!("mod = direct_exit {}", editions::sha256_hex(b"MZ direct")),
            format!("mod = probe_hook {}", editions::sha256_hex(b"MZ probe")),
        ]
    );
    assert_eq!(std::fs::read(game.join("mods/direct_exit.dll")).unwrap(), b"MZ direct");
    assert_eq!(std::fs::read(game.join("mods/probe_hook.dll")).unwrap(), b"MZ probe");
    assert_eq!(std::fs::read(game.join("injector.dll")).unwrap(), b"MZ loader");
    assert!(notes.iter().any(|n| n.ends_with("mods installed: direct_exit, probe_hook")), "{notes:?}");
    assert_eq!(hashes.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["injector.dll", "mods\\direct_exit.dll", "mods\\probe_hook.dll"]);

    // The next build installs only direct_exit: probe_hook's DLL goes, the player's stays.
    let (notes, _) = write_mod_layer(&game, "1.10a-en", &exe, Some((b"MZ loader", "test")), &mods[..1]).unwrap();
    assert!(!game.join("mods/probe_hook.dll").exists(), "a mod the record no longer names is deleted");
    assert!(notes.iter().any(|n| n.contains("took away the mod probe_hook")), "{notes:?}");
    assert!(game.join("mods/direct_exit.dll").is_file() && game.join("mods/my_own.dll").is_file());
    assert_eq!(modlayer::record_mods(&std::fs::read_to_string(game.join("mods/revival.txt")).unwrap()), ["direct_exit"]);

    // No mods: the record names none and direct_exit's DLL goes too.
    write_mod_layer(&game, "1.10a-en", &exe, Some((b"MZ loader", "test")), &[]).unwrap();
    assert!(!game.join("mods/direct_exit.dll").exists());
    assert!(modlayer::record_mods(&std::fs::read_to_string(game.join("mods/revival.txt")).unwrap()).is_empty());

    // A build without the mod layer after one with a mod: loader, record and mod go; the
    // player's DLL, its folder and the player's settings stay.
    write_mod_layer(&game, "1.10a-en", &exe, Some((b"MZ loader", "test")), &mods[..1]).unwrap();
    write_mod_layer(&game, "1.10a-en", &exe, None, &[]).unwrap();
    for gone in ["injector.dll", "mods/revival.txt", "mods/direct_exit.dll"] {
        assert!(!game.join(gone).exists(), "{gone} is taken away");
    }
    assert!(game.join("mods/my_own.dll").is_file() && game.join("settings.toml").is_file());

    // Refused before anything is written: a mod twice.
    std::fs::remove_file(game.join("mods/my_own.dll")).unwrap();
    std::fs::remove_dir(game.join("mods")).unwrap();
    let twice = [test_mod("direct_exit", b"MZ a"), test_mod("direct_exit", b"MZ b")];
    assert!(write_mod_layer(&game, "1.10a-en", &exe, Some((b"MZ loader", "test")), &twice).is_err());
    assert!(!game.join("injector.dll").exists() && !game.join("mods").exists());

    // This test build has no loader embedded (a build without resources/injector.dll), so it embeds no
    // mod: a mod can reach a launcher only together with the loader.
    match modlayer_bytes().unwrap() {
        None => assert!(modlayer_mods().unwrap().is_empty()),
        // A build with the loader embedded (tools/build-modlayer.sh --embed): the loader
        // is a Windows DLL, and each embedded mod's description is read and checked, with its DLL
        // (run by tools/modlayer-coverage.sh in such a copy).
        Some((loader, from)) => {
            assert!(loader.starts_with(b"MZ"), "{from}");
            for (desc, dll) in modlayer_mods().unwrap() {
                assert!(modlayer::is_mod_name(&desc.name) && dll.starts_with(b"MZ"), "{}", desc.name);
            }
        }
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// The mod layer on a real install folder, in two kinds of run on the same scratch
/// copy of a Revival install folder (`MODLAYER_INSTALL`, rebuilt in place; once per edition):
///
/// - without `CYBERSTORM_MODLAYER`: the rebuild gives the program as Revival builds it today, with
///   no loader, no record and no `mods` folder; the program is written to the file `MODLAYER_PLAIN`
///   names, or compared with it when it exists (so a run after a run with the loader proves the
///   loader was taken away again and the program is byte for byte the plain one);
/// - with `CYBERSTORM_MODLAYER` naming the built loader, or in a copy of the crate built
///   with the loader embedded (`tools/build-modlayer.sh --embed`): the program imports the loader
///   last, after every import the plain program has, with a 1 MB stack and nothing else changed;
///   the loader is beside it, and the record holds that program's hash and edition and the mods
///   this build embeds (`--embed-mod`), each in `mods\` with its DLL's hash (none
///   without `--embed-mod`).
///
/// `MODLAYER_NO_INTRO` builds the game with the intro movie off, for the Wine checks. When
/// `MODLAYER_INSTALL` holds no install yet, one is made first from the disc copy
/// `CYBERSTORM_PRISTINE` names.
#[test]
#[ignore = "needs MODLAYER_INSTALL (a scratch copy of a Revival install folder) and MODLAYER_PLAIN (a file to keep the plain program in)"]
fn real_modlayer_rebuild() {
    let (Some(dir), Some(plain_path)) = (std::env::var_os("MODLAYER_INSTALL"), std::env::var_os("MODLAYER_PLAIN")) else {
        panic!("set MODLAYER_INSTALL and MODLAYER_PLAIN");
    };
    let (dest, plain_path) = (PathBuf::from(dir), PathBuf::from(plain_path));
    // No install there yet: make one from the disc copy CYBERSTORM_PRISTINE names, music off.
    if !dest.join("launcher.toml").is_file() {
        let src = std::env::var_os("CYBERSTORM_PRISTINE").expect("MODLAYER_INSTALL holds no install; set CYBERSTORM_PRISTINE to make one");
        let mut plan = Plan::new(Source::Folder(PathBuf::from(src)), dest.clone());
        plan.music = Music::Off;
        let out = run(&plan, &mut |_| {}).unwrap();
        std::fs::write(dest.join("launcher.toml"), out.settings.to_toml().unwrap()).unwrap();
    }
    let mut s = Settings::from_toml(&std::fs::read_to_string(dest.join("launcher.toml")).unwrap()).unwrap();
    s.install_dir = dest.clone();
    // A host build of the tests carries no music DLL, so the game is built with music off.
    s.music = Music::Off;
    if std::env::var_os("MODLAYER_NO_INTRO").is_some() {
        s.play_intro = false;
    }
    let game = dest.join("game");
    let steps = rebuild_game(&s, &mut |_| {}).unwrap();
    // Exactly the name step 8 writes (on a host that tells upper case from lower, a GOG folder
    // also holds the untouched CSTORM.EXE the game-folder step copied; Windows has one file).
    let exe = std::fs::read(game.join("CSTORM.exe")).unwrap();
    // The loader as this test build has it: embedded (a copy built with --embed) or from the
    // file CYBERSTORM_MODLAYER names.
    let Some((loader, _)) = modlayer_bytes().unwrap() else {
        assert!(!modlayer::has_loader(&exe).unwrap());
        assert!(!game.join("injector.dll").exists() && !game.join("mods").exists(), "no loader, no record, no mods folder");
        assert_eq!(pe::Pe::stack_reserve(&exe).unwrap(), 0xc000);
        if plain_path.is_file() {
            assert_eq!(std::fs::read(&plain_path).unwrap(), exe, "the program is exactly the plain one again");
            println!("{}: plain again, CSTORM.exe {}", s.edition, editions::sha256_hex(&exe));
        } else {
            std::fs::write(&plain_path, &exe).unwrap();
            println!("{}: plain, CSTORM.exe {}", s.edition, editions::sha256_hex(&exe));
        }
        return;
    };
    let plain = std::fs::read(&plain_path).expect("run once without the loader first");
    let imports = pe::Pe::imports(&exe).unwrap();
    assert_eq!(&imports[..imports.len() - 1], &pe::Pe::imports(&plain).unwrap()[..], "every import the program had is still there, in order");
    assert_eq!(imports.last().unwrap(), &("injector.dll".to_string(), vec!["InjectorVersion".to_string()]));
    assert_eq!(pe::Pe::stack_reserve(&exe).unwrap(), 0x10_0000);
    let p = pe::Pe::parse(&exe).unwrap();
    let sections: Vec<&str> = p.sections.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(&sections[sections.len() - 3..], [".lnch", ".lnci", ".lncm"]);
    // Everything between the headers and the new section is the plain program.
    let lncm = p.sections.last().unwrap();
    assert_eq!(lncm.raw as usize, plain.len(), "the new section is all that was added to the file");
    assert_eq!(&exe[0x400..plain.len()], &plain[0x400..], "the loader's import changes nothing else in the file");
    assert_eq!(std::fs::read(game.join("injector.dll")).unwrap(), loader);
    let record = std::fs::read_to_string(game.join("mods").join("revival.txt")).unwrap();
    assert!(record.contains(&format!("game_sha256 = {}", editions::sha256_hex(&exe))), "{record}");
    assert!(record.contains(&format!("edition = {}", s.edition)), "{record}");
    // Each mod this build embeds is in mods\ and in the record with its DLL's hash.
    let mods = modlayer_mods().unwrap();
    assert_eq!(modlayer::record_mods(&record), mods.iter().map(|(d, _)| d.name.clone()).collect::<Vec<_>>());
    for (d, dll) in &mods {
        assert_eq!(&std::fs::read(game.join("mods").join(format!("{}.dll", d.name))).unwrap(), dll);
        assert!(record.contains(&format!("mod = {} {}", d.name, editions::sha256_hex(dll))), "{record}");
    }
    let note = steps.iter().flat_map(|st| st.notes.iter()).find(|n| n.starts_with("mod layer:")).expect("a note about the mod layer");
    println!("{}: {note}; CSTORM.exe {}", s.edition, editions::sha256_hex(&exe));
}

#[test]
fn remove_names_a_gog_copy() {
    let (root, dest, data, c) = remove_fixture("remove-gog");
    put(&dest, "launcher.toml", "edition = \"gog-1.1-en\"\n");
    let protected = vec![root.join("Desktop")];
    let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &protected };
    let p = remove::plan(&w, &c).unwrap();
    assert!(p.from_gog && !p.update_file);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn remove_keeps_saves_and_leaves_only_the_players_files() {
    let (root, dest, data, c) = remove_fixture("remove-run");
    let docs = root.join("Documents").join(remove::SAVES_FOLDER);
    put(&docs, "l5save.cbs", "an older save with the same name");
    let protected = vec![root.join("Desktop"), root.join("Documents")];
    let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &protected };
    let p = remove::plan(&w, &c).unwrap();
    let out = remove::execute(&p, Some(&docs));
    assert!(out.failed.is_empty(), "{:?}", out.failed);
    assert_eq!(out.deleted, 22);
    // The older save is untouched; the moved one took a free name.
    assert_eq!(std::fs::read_to_string(docs.join("l5save.cbs")).unwrap(), "an older save with the same name");
    assert_eq!(std::fs::read_to_string(docs.join("l5save (2).cbs")).unwrap(), "save");
    assert_eq!(std::fs::read_to_string(docs.join("career1.cbm")).unwrap(), "career");
    // Everything left on the "PC" is the player's own, plus the changed report zip.
    let mut left: Vec<String> = Vec::new();
    for e in walkdir_all(&root) {
        left.push(e.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"));
    }
    left.sort();
    assert_eq!(
        left,
        [
            "Desktop/report-2.zip",
            "Documents/CyberStorm saved games/career1.cbm",
            "Documents/CyberStorm saved games/l5save (2).cbs",
            "Documents/CyberStorm saved games/l5save.cbs",
            "Games/CyberStorm/game/Music/my-song.ogg",
            "Games/CyberStorm/game/my-notes.txt",
            "Games/CyberStorm/readme-from-pat.txt",
            "LocalAppData/CyberStormRevival/logs/pat.txt",
        ]
    );
    // Folders still holding a player's file stay; the empty ones Revival made are gone.
    assert!(!dest.join("pristine").exists());
    assert!(!dest.join("game/AVI").exists());
    assert!(dest.join("game/Music").exists());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn remove_without_keeping_saves_clears_a_clean_install_completely() {
    let (root, dest, data, c) = remove_fixture("remove-all");
    for f in ["game/my-notes.txt", "game/Music/my-song.ogg", "readme-from-pat.txt"] {
        std::fs::remove_file(dest.join(f)).unwrap();
    }
    std::fs::remove_file(data.join("logs/pat.txt")).unwrap();
    std::fs::remove_file(root.join("Desktop/report-2.zip")).unwrap();
    let protected = vec![root.join("Desktop")];
    let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &protected };
    let out = remove::execute(&remove::plan(&w, &c).unwrap(), None);
    assert!(out.failed.is_empty() && out.dirs_left.is_empty(), "{out:?}");
    // The created parent C:\Games went too; the Desktop and LocalAppData stayed.
    assert!(!root.join("Games").exists());
    assert!(!data.exists());
    assert!(root.join("Desktop").is_dir() && root.join("LocalAppData").is_dir());
    assert!(walkdir_all(&root).is_empty());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn remove_refuses_unsafe_folders_and_touches_nothing() {
    let (root, dest, data, mut c) = remove_fixture("remove-refuse");
    // A protected folder or a root as the install folder.
    for bad in [root.join("Desktop"), PathBuf::from("/")] {
        let protected = vec![root.join("Desktop")];
        let w = remove::Where { install_dir: Some(&bad), data_dir: &data, protected: &protected };
        assert!(remove::plan(&w, &c).is_err(), "{} must be refused", bad.display());
    }
    // An install folder without Revival's disc list.
    std::fs::remove_file(dest.join("pristine/manifest.sha256")).unwrap();
    let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &[] };
    assert!(remove::plan(&w, &c).is_err());
    put(&dest, "pristine/manifest.sha256", "aa  CSTORM\\CSTORM.exe\r\n");
    // A recorded parent that holds a protected folder is never removed, even when empty.
    let profile = root.join("Users").join("Pat");
    std::fs::create_dir_all(&profile).unwrap();
    c.add_created_dirs(&[root.join("Users")]);
    let protected = vec![profile.clone()];
    let w = remove::Where { install_dir: Some(&dest), data_dir: &data, protected: &protected };
    let p = remove::plan(&w, &c).unwrap();
    assert!(!p.dirs.iter().any(|d| d == &root.join("Users")));
    // A recorded "shortcut" that is not a .lnk is not deleted.
    let fake = put(&root, "Desktop/important.docx", "work");
    c.desktop_shortcut = Some(fake.to_string_lossy().into_owned());
    let p = remove::plan(&w, &c).unwrap();
    assert!(!p.delete.contains(&fake));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn remove_with_no_install_takes_only_the_recorded_outside_things() {
    let (root, dest, data, c) = remove_fixture("remove-no-install");
    let w = remove::Where { install_dir: None, data_dir: &data, protected: &[] };
    let p = remove::plan(&w, &c).unwrap();
    assert!(p.delete.iter().all(|f| !f.starts_with(&dest)), "nothing in the game folder without an install");
    assert_eq!(p.delete.len(), 7, "{:?}", p.delete); // shortcut, unchanged zip, two records, the music choice, two logs
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn remove_free_name_never_overwrites() {
    let d = scratch("remove-free-name");
    assert_eq!(remove::free_name(&d, "a.cbs"), d.join("a.cbs"));
    std::fs::write(d.join("a.cbs"), "").unwrap();
    std::fs::write(d.join("a (2).cbs"), "").unwrap();
    assert_eq!(remove::free_name(&d, "a.cbs"), d.join("a (3).cbs"));
    assert_eq!(remove::free_name(&d, "noext"), d.join("noext"));
    std::fs::remove_dir_all(&d).unwrap();
}

/// Every file under `dir`, recursively.
fn walkdir_all(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_type().unwrap().is_dir() {
                out.extend(walkdir_all(&e.path()));
            } else {
                out.push(e.path());
            }
        }
    }
    out
}

#[test]
fn destination_must_be_empty_or_already_revivals() {
    let d = scratch("dest-contents");
    let dest = d.join("CyberStorm");
    assert!(check_destination_contents(&dest).is_ok(), "a missing folder is fine");
    std::fs::create_dir_all(&dest).unwrap();
    assert!(check_destination_contents(&dest).is_ok(), "an empty folder is fine");
    std::fs::write(dest.join("tax-return.pdf"), "x").unwrap();
    let e = check_destination_contents(&dest).expect_err("a folder holding other files is refused").to_string();
    assert!(e.contains("already has other files") && e.contains(SUGGESTED_DESTINATION), "{e}");
    // On the suggested folder itself, the example is left out rather than suggest the same folder.
    let same = check_destination_contents(Path::new(SUGGESTED_DESTINATION)).err().map(|e| e.to_string());
    if let Some(e) = same {
        assert!(!e.contains("such as"), "{e}");
    }
    std::fs::create_dir_all(dest.join(PRISTINE)).unwrap();
    std::fs::write(dest.join(PRISTINE).join(MANIFEST), "aa  CSTORM\\CSTORM.exe\r\n").unwrap();
    assert!(check_destination_contents(&dest).is_ok(), "an existing Revival install is repaired");
    std::fs::remove_dir_all(&d).unwrap();
}

/// A folder Revival may not read is refused in plain words, never with the
/// system's error text. Unix only: a folder with its permissions taken away stands in for one
/// Windows will not let Revival use (root reads it anyway, so the test then checks nothing).
#[cfg(unix)]
#[test]
fn a_folder_windows_will_not_let_revival_use_is_refused_in_plain_words() {
    use std::os::unix::fs::PermissionsExt;
    let d = scratch("dest-denied");
    let dest = d.join("Locked");
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o000)).unwrap();
    let r = check_destination_contents(&dest);
    std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_dir_all(&d).unwrap();
    if std::fs::read_dir("/root").is_ok() {
        return;
    }
    let e = r.expect_err("a folder that cannot be read is refused").to_string();
    assert_eq!(
        e,
        format!("Revival can't use this folder because Windows won't let it write there. Pick another, such as {SUGGESTED_DESTINATION}.")
    );
}

/// Build the 1.10 and GOG executables and libraries for each look exactly as steps 6 and 8
/// do, from the real files: 1.10 from the disc plus Sierra's update (applied by Revival, not by
/// Sierra's program), GOG from the maintainer's copy. Each must identify as its edition and patch
/// cleanly; the hashes are printed so they can be pinned as references. Needs
/// `CYBERSTORM_PRISTINE` and `CYBERSTORM_UPDATE_FILE`; the GOG half also `CYBERSTORM_GOG` (an
/// unpacked GOG folder). None of these files is in the repository.
#[test]
#[ignore = "needs CYBERSTORM_PRISTINE, CYBERSTORM_UPDATE_FILE and optionally CYBERSTORM_GOG"]
fn the_1_1_and_gog_editions_patch_cleanly() {
    use missionforce_cyberstorm_revival::update;
    let disc = PathBuf::from(std::env::var_os("CYBERSTORM_PRISTINE").expect("CYBERSTORM_PRISTINE")).join("CSTORM");
    let archive = std::fs::read(std::env::var_os("CYBERSTORM_UPDATE_FILE").expect("CYBERSTORM_UPDATE_FILE")).unwrap();
    let read_ci = |dir: &Path, name: &str| -> Vec<u8> {
        let f = std::fs::read_dir(dir).unwrap().flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name)).unwrap();
        std::fs::read(f.path()).unwrap()
    };
    let produced = update::apply(&archive, &mut |n| Ok(read_ci(&disc, n)), &mut |_| {}).unwrap();
    let get = |n: &str| produced.iter().find(|p| p.path == n).unwrap().bytes.clone();
    // CYBERSTORM_DUMP (optional): a scratch folder that receives every build, for running them under Wine.
    let dump = std::env::var_os("CYBERSTORM_DUMP").map(PathBuf::from);
    if let Some(d) = &dump {
        for p in &produced {
            let f = d.join("update-1.10").join(p.path.replace('\\', "/"));
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, &p.bytes).unwrap();
        }
    }
    // Reference builds: the fit zoom with group F (Y1 to Y5 and Y7) and the defeat record Y6 with
    // cave K; the game keeps its own help command text. For the sharp
    // (false) and smoothed (true) looks. A change here means a table or the cave changed: update
    // on purpose. The last column is the build with the offline help: on GOG it adds G3;
    // 1.10's builds are the same either way, which the
    // loop below proves by checking both builds against the one pin.
    let reference: &[(&str, Music, bool, &str, bool)] = &[
        ("1.10a-en", Music::Tracks, false, "1c0e2d5e1fd82a7d804963e8245f80c164859b8bdda19c8b359ca584d1c905fa", false),
        ("1.10a-en", Music::Tracks, true, "bf04fe82622bf660c46cec90ac2434abbc7282d6ca686c970c8e50836181a585", false),
        ("1.10a-en", Music::Off, false, "48fd1bff18f52c5c881b3a2f910a92d81e092cb4d0d89881bba72ecfa8b852f4", false),
        ("1.10a-en", Music::Off, true, "45d32b8125bb19f34b891725e88e1aef40cb107ca31672f5334b64d630278b11", false),
        ("gog-1.1-en", Music::Tracks, false, "d98e0b36a44b79acb28e08d78af4279765a519029fff0d8cf79b99eb448584e7", false),
        ("gog-1.1-en", Music::Tracks, true, "a6896236b2c68a8d8b84d13f528629f055bb14dd294a19c4a32fced6568be8de", false),
        ("gog-1.1-en", Music::Off, false, "5dc15af831f75a8b576722d266a81f2105c77f026b7baf19ed41036f02b7155e", false),
        ("gog-1.1-en", Music::Off, true, "555b4268da6b538180222afec1eca47ec75bb6b5122c443cf89a6c8c819de430", false),
        ("gog-1.1-en", Music::Tracks, false, "0599c17267f6c93179dbc7cbb56e5877129abd7d6cfe9b24a01865a2313add83", true),
        ("gog-1.1-en", Music::Tracks, true, "635643ff1ed24b4c148f42a1c62c630ced17bb0e870167cc36f45c6362ee21d0", true),
        ("gog-1.1-en", Music::Off, false, "3da8a4c3c77289a682712d3ce762925bb1b8180f1c7156c97c105d9d09df8d3a", true),
        ("gog-1.1-en", Music::Off, true, "63c298d781e1db2195dc60293a3e0f17182e544eeb5903526603667c176cfe44", true),
    ];
    // The Cybrid shop on (cybrids_for_sale) with the parts locked, and with refit
    // (cybrid_refit), Tracks, sharp: (edition, refit, sha256).
    let shop_reference: &[(&str, bool, &str, bool)] = &[
        ("1.10a-en", false, "d433cca50a323503060a670886344b9a371e792254f766105eee117f48cbf0ce", false),
        ("1.10a-en", true, "25f8199b9cf54b6577c72d63f8ebc9e65ac1f9ef2932dd202c63f259202b574f", false),
        ("gog-1.1-en", false, "0486af8e4bd6374c52724c13f195d613bd8805a86e5ace874cde169ea602345a", false),
        ("gog-1.1-en", true, "2fd7d79861ef4e3d2e99c4f091720b9b7395c9b8807f3893e9dddf0f5f9dfbbd", false),
        ("gog-1.1-en", false, "aec9479e74c8622dec7464cd312c5045d4fa0b2e16bb58075d7526e6b6e9516a", true),
        ("gog-1.1-en", true, "c04f84d654760bf4a7aa54425b832c3879246adde4272e8bf7acb9e1f8039037", true),
    ];
    // Both DLL builds are the same file: GOG's with G2, D1 and D2 is 1.10's with D1 and D2
    // (recorded 2026-11-27; D2, the crash when Save or Open is pressed).
    const DLL_REFERENCE: &str = "9333789746a9216bdc4a9c9eddc8027f0b762268b94b3069ebb581b374d7390f";
    let mut checked = 0;
    let mut builds = vec![("1.10a-en", get("CSTORM.EXE"), get("CWARSDLL.DLL"))];
    if let Some(g) = std::env::var_os("CYBERSTORM_GOG") {
        let g = PathBuf::from(g);
        builds.push(("gog-1.1-en", read_ci(&g, "CSTORM.EXE"), read_ci(&g, "CWARSDLL.DLL")));
    }
    for (id, exe, dll) in builds {
        let e = editions::identify(&exe, &dll).unwrap();
        assert_eq!(e.id, id);
        let table = patch::load(table_text(&e.exe_patches).unwrap()).unwrap();
        let map = cave::EngineMap::from_table(&table).unwrap();
        // Both builds: with the offline help (G3 on GOG) and without it; 1.10 must not differ.
        for (music, help) in [(Music::Tracks, false), (Music::Off, false), (Music::Tracks, true), (Music::Off, true)] {
            let o = GameOptions { music, ..GameOptions::from(&Settings::default()) };
            let select = |p: &patch::Patch| exe_patch_selected_with(p, &o, help);
            for smooth in [false, true] {
                let mut b = exe.clone();
                let pe = pe::Pe::parse(&b).unwrap();
                let applied = patch::apply(&pe, &mut b, &table, &select).unwrap();
                pe.neutralise_relocs(&mut b, &patch::ranges(&table, &select)).unwrap();
                cave::apply(&mut b, smooth, false, false, &map).unwrap();
                let got = editions::sha256_hex(&b);
                println!("{id} {music:?} smooth={smooth} help={help} applied {applied:?} sha256 {got}");
                let gog_help = id == "gog-1.1-en" && help;
                let want = reference.iter().find(|r| r.0 == id && r.1 == music && r.2 == smooth && r.4 == gog_help).unwrap().3;
                assert_eq!(got, want, "{id} {music:?} smooth={smooth} help={help}");
                checked += 1;
                if let Some(d) = &dump {
                    let h = if help { "-help" } else { "" };
                    std::fs::write(d.join(format!("{id}-{music:?}-{}{h}.exe", if smooth { "smooth" } else { "sharp" })), &b).unwrap();
                }
            }
        }
        // The Cybrid shop on (cybrids_for_sale), parts locked and refit, default options, sharp.
        for (refit, help) in [(false, false), (true, false), (false, true), (true, true)] {
            let o = GameOptions { cybrids_for_sale: true, cybrid_refit: refit, ..GameOptions::from(&Settings::default()) };
            let select = |p: &patch::Patch| exe_patch_selected_with(p, &o, help);
            let mut b = exe.clone();
            let pe = pe::Pe::parse(&b).unwrap();
            patch::apply(&pe, &mut b, &table, &select).unwrap();
            pe.neutralise_relocs(&mut b, &patch::ranges(&table, &select)).unwrap();
            cave::apply(&mut b, false, true, refit, &map).unwrap();
            let got = editions::sha256_hex(&b);
            println!("{id} Tracks smooth=false shop=true refit={refit} help={help} sha256 {got}");
            let gog_help = id == "gog-1.1-en" && help;
            assert_eq!(got, shop_reference.iter().find(|r| r.0 == id && r.1 == refit && r.3 == gog_help).unwrap().2, "{id} shop on, refit {refit}, help {help}");
            checked += 1;
            if let Some(d) = &dump {
                let h = if help { "-help" } else { "" };
                std::fs::write(d.join(format!("{id}-Tracks-sharp-shop1-refit{}{h}.exe", u8::from(refit))), &b).unwrap();
            }
        }
        let dtable = patch::load(table_text(&e.dll_patches).unwrap()).unwrap();
        let mut d = dll.clone();
        let pe = pe::Pe::parse(&d).unwrap();
        let applied = patch::apply(&pe, &mut d, &dtable, &|p| !p.optional).unwrap();
        pe.neutralise_relocs(&mut d, &patch::ranges(&dtable, &|p| !p.optional)).unwrap();
        println!("{id} DLL applied {applied:?} sha256 {}", editions::sha256_hex(&d));
        assert_eq!(editions::sha256_hex(&d), DLL_REFERENCE, "{id} DLL");
        if let Some(dd) = &dump {
            std::fs::write(dd.join(format!("{id}-CWARSDLL.DLL")), &d).unwrap();
        }
    }
    assert!(checked == 12 || checked == 24, "{checked} builds checked");
}

// ----- Install: the first page identifies the source ------------------------------------------------

#[test]
fn identify_source_refuses_unknown_files_in_plain_words() {
    let d = scratch("identify-source");
    // A folder copy of a disc: the files are read from CSTORM\.
    let disc = d.join("disc");
    std::fs::create_dir_all(disc.join("CSTORM")).unwrap();
    std::fs::write(disc.join("CSTORM/CSTORM.exe"), b"MZ not a known build").unwrap();
    std::fs::write(disc.join("CSTORM/CWARSDLL.DLL"), b"MZ dll").unwrap();
    let e = identify_source(&Source::Folder(disc.clone()), SourceKind::Disc).unwrap_err().to_string();
    assert_eq!(e, UNKNOWN_DISC);
    assert!(!e.contains("sha256"), "no fingerprints on screen: {e}");
    let (exe, _) = source_fingerprints(&Source::Folder(disc), SourceKind::Disc).expect("fingerprints for the log");
    assert_eq!(exe, editions::sha256_hex(b"MZ not a known build"));
    // A GOG copy: the files are read from the folder itself.
    let gog = d.join("gog");
    std::fs::create_dir_all(&gog).unwrap();
    std::fs::write(gog.join("CSTORM.EXE"), b"MZ gog").unwrap();
    std::fs::write(gog.join("CWARSDLL.DLL"), b"MZ dll").unwrap();
    let e = identify_source(&Source::Folder(gog), SourceKind::GogFolder).unwrap_err().to_string();
    assert_eq!(e, UNKNOWN_GOG);
    assert!(e.contains("Project page") && !e.contains("problem report"), "{e}");
    std::fs::remove_dir_all(&d).unwrap();
}
