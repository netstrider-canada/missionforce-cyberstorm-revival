//! The Credits text against the repository (design leg 10, section 10): every vendored component
//! is credited with its licence, each licence keeps every word of its file (only line ends inside
//! paragraphs became spaces, C6), the music block is there exactly when the build carries a
//! track, and the public README names every component too.

use missionforce_cyberstorm_revival::{credits, music};
use std::path::Path;

/// The crate folder.
fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The first cell of each table row in vendor/VENDORED.md (the component names).
fn vendored() -> Vec<String> {
    let text = std::fs::read_to_string(root().join("vendor/VENDORED.md")).unwrap();
    text.lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| What") && !l.starts_with("| ---"))
        .map(|l| l.trim_start_matches("| ").split(" |").next().unwrap().trim().to_string())
        .collect()
}

/// `t` with every run of whitespace made one space.
fn flat(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The block of the credits text headed `==== {name}`, up to the next block.
fn block(name: &str) -> Option<&'static str> {
    let start = credits::TEXT.find(&format!("\n==== {name}"))?;
    let rest = &credits::TEXT[start + 1..];
    let end = rest[1..].find("\n==== ").map(|i| i + 1).unwrap_or(rest.len());
    Some(&rest[..end])
}

#[test]
fn every_vendored_component_is_credited() {
    let names = vendored();
    assert!(names.len() >= 5, "VENDORED.md table not read: {names:?}");
    let music = music::built_in().is_some();
    for n in &names {
        let present = block(n).is_some();
        if n == "libxmp-lite" {
            assert_eq!(present, music, "libxmp-lite must be credited exactly when a track is built in");
        } else {
            assert!(present, "{n} is not credited");
        }
    }
    assert!(block("no-such-component").is_none(), "the check would pass anything");
}

#[test]
fn each_licence_keeps_every_word() {
    let mut files = vec![
        ("MissionForce: CyberStorm Revival", "LICENSE"),
        ("libogg", "vendor/libogg/COPYING"),
        ("libvorbis", "vendor/libvorbis/COPYING"),
        ("rtptool", "vendor/rtptool/LICENSE"),
        ("ogg-winmm", "vendor/ogg-winmm/LICENSE.txt"),
        ("Microsoft WebView2 loader", "resources/help/WebView2-LICENSE.txt"),
    ];
    if music::built_in().is_some() {
        files.push(("libxmp-lite", "vendor/libxmp-lite/LICENSE"));
    }
    for (name, file) in files {
        let licence = std::fs::read_to_string(root().join(file)).unwrap();
        let b = block(name).unwrap_or_else(|| panic!("{name} has no block"));
        assert!(flat(b).contains(&flat(&licence)), "{name}: the licence text in the credits differs from {file}");
        let longest = licence.lines().map(str::len).max().unwrap_or(0);
        assert!(b.lines().any(|l| l.len() > longest), "{name}: no paragraph was joined into one line");
    }
}

#[test]
fn the_music_appears_exactly_with_a_track() {
    let has = credits::TEXT.contains("\n==== Music:");
    let thanks = credits::TEXT.contains("Personal thank you to Jeroen Tel");
    match music::built_in() {
        Some(c) => {
            assert!(has && thanks);
            let b = block("Music:").unwrap();
            assert!(b.contains(c.title) && b.contains(c.artist) && b.contains(c.link));
        }
        None => assert!(!has && !thanks, "a build without a track must not credit one"),
    }
}

#[test]
fn the_public_readme_names_every_component() {
    // The README is public/README.md in claw and README.md at the top of the public copy
    // (export-public.sh moves it), so the test reads whichever this checkout has.
    let path = [root().join("public/README.md"), root().join("README.md")].into_iter().find(|p| p.exists()).expect("no README");
    let readme = std::fs::read_to_string(path).unwrap().to_lowercase();
    for n in vendored() {
        assert!(readme.contains(&n.to_lowercase()), "public/README.md does not name {n}");
    }
}
