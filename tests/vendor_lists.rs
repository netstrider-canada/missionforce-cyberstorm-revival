//! The C file lists `build.rs` compiles match the vendored folders, so a file added or removed by
//! a later libxmp-lite is noticed here rather than as a link error in a music build (design
//! leg 9, section 4). `build.rs` is read as text: a build script cannot be imported.

use std::path::Path;

/// The quoted names in the `const NAME: &[&str] = &[ ... ];` block of `build.rs`, sorted.
fn listed(name: &str) -> Vec<String> {
    let text = include_str!("../build.rs");
    let start = text.find(&format!("const {name}: &[&str] = &[")).unwrap_or_else(|| panic!("{name} not in build.rs"));
    let block = &text[start..start + text[start..].find("];").unwrap()];
    let block = &block[block.find("&[").unwrap() + 2..];
    let mut v: Vec<String> = block.split('"').skip(1).step_by(2).map(str::to_string).collect();
    v.sort();
    v
}

/// The `.c` files in `dir` (relative to the crate), sorted.
fn on_disk(dir: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut v: Vec<String> = std::fs::read_dir(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".c"))
        .collect();
    v.sort();
    v
}

#[test]
fn libxmp_lite_sources_match_the_folder() {
    assert_eq!(listed("XMP_SOURCES"), on_disk("vendor/libxmp-lite/src"));
    assert_eq!(listed("XMP_LOADERS"), on_disk("vendor/libxmp-lite/src/loaders"));
}

#[test]
fn the_check_sees_a_missing_file() {
    let mut l = listed("XMP_SOURCES");
    l.pop();
    assert_ne!(l, on_disk("vendor/libxmp-lite/src"));
}
