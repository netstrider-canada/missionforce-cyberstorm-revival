//! Apply the launcher's fixes to copies of the game files, for checking outside the launcher.
//!
//! Usage: patch_exe <pristine CSTORM.exe> <pristine CWARSDLL.DLL> <out dir> <factor 1|2|3>
//!        [--no-p3] [--no-p5]
//!
//! Writes <out dir>/CSTORM-f<factor>.exe and <out dir>/CWARSDLL.DLL and prints each file's
//! SHA-256, the virtual address and size of the added section, and the file offsets of the
//! seven cave sites and the caves, so `tools/patch-oracle.sh` can disassemble them with objdump.

use missionforce_cyberstorm_revival::{cave, editions, patch, pe};
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: patch_exe <CSTORM.exe> <CWARSDLL.DLL> <out dir> <factor> [--no-p3] [--no-p5]");
        std::process::exit(2);
    }
    let no_p3 = args.iter().any(|a| a == "--no-p3");
    let no_p5 = args.iter().any(|a| a == "--no-p5");
    let factor: u8 = args[4].parse().expect("factor 1, 2 or 3");
    let out = PathBuf::from(&args[3]);
    fs::create_dir_all(&out).unwrap();

    let mut exe = fs::read(&args[1]).expect("read exe");
    let mut dll = fs::read(&args[2]).expect("read dll");
    let ed = editions::identify(&exe, &dll).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    println!("edition: {} ({})", ed.name, ed.id);

    // Executable: the fixed patches, then the cave.
    let table = patch::load(patch::tables::CSTORM_1_00A_EN).unwrap();
    let pe_exe = pe::Pe::parse(&exe).unwrap();
    let applied = patch::apply(&pe_exe, &mut exe, &table, &|p| match p.id.as_str() {
        "P3" => !no_p3,
        "P5" => !no_p5,
        _ => !p.optional,
    })
    .unwrap();
    let ranges = patch::ranges(&table, &|p| applied.contains(&p.id));
    let n = pe_exe.neutralise_relocs(&mut exe, &ranges).unwrap();
    println!("exe patches applied: {applied:?}; relocation entries neutralised: {n}");
    let map = cave::EngineMap::from_table(&table).unwrap();
    cave::apply(&mut exe, factor, &map).unwrap();
    let pe_after = pe::Pe::parse(&exe).unwrap();
    let lnch = pe_after.sections.iter().find(|s| s.name == cave::SECTION_NAME).unwrap();
    println!(
        "cave section: va {:#x} file {:#x} size {}",
        pe_after.image_base + lnch.va,
        lnch.raw,
        lnch.vsize
    );
    for (va, n) in map.ranges() {
        println!("cave site {va:#010x} ({n} bytes) at file {:#x}", pe_after.va_to_offset(va).unwrap());
    }
    let (_, layout) = cave::assemble(factor, pe_after.image_base + lnch.va, &map.engine);
    let at = |o: usize| lnch.raw as usize + o;
    println!(
        "caves at file A {:#x} B {:#x} C {:#x} E1 {:#x} E2 {:#x} H {:#x} ; factor byte {:#x}",
        at(layout.cave_a),
        at(layout.cave_b),
        at(layout.cave_c),
        at(layout.cave_e1),
        at(layout.cave_e2),
        at(layout.cave_h),
        at(layout.factor)
    );
    let exe_path = out.join(format!("CSTORM-f{factor}.exe"));
    fs::write(&exe_path, &exe).unwrap();
    println!("{}  {}", editions::sha256_hex(&exe), exe_path.display());

    // DLL: the save/load fix.
    let dtable = patch::load(patch::tables::CWARSDLL_1_00A_EN).unwrap();
    let pe_dll = pe::Pe::parse(&dll).unwrap();
    let dapplied = patch::apply(&pe_dll, &mut dll, &dtable, &|_| true).unwrap();
    println!("dll patches applied: {dapplied:?} at file {:#x}", pe_dll.va_to_offset(dtable.patch[0].va).unwrap());
    let dll_path = out.join("CWARSDLL.DLL");
    fs::write(&dll_path, &dll).unwrap();
    println!("{}  {}", editions::sha256_hex(&dll), dll_path.display());
}
