//! Apply the launcher's fixes to copies of the English 1.00a game files (that edition only: it always
//! loads the 1.00a-en patch tables), for checking outside the launcher.
//!
//! Usage: patch_exe <pristine CSTORM.exe> <pristine CWARSDLL.DLL> <out dir> <sharp|smooth>
//!        [--no-p3] [--no-p5]
//!
//! Writes <out dir>/CSTORM-<look>.exe and <out dir>/CWARSDLL.DLL and prints each file's SHA-256,
//! the virtual address and size of the two added sections, and the file offsets of the nine sites,
//! the caves and the table, so `tools/patch-oracle.sh` can disassemble them with objdump. The executable needs CSFIT.DLL beside it to run.

use missionforce_cyberstorm_revival::{cave, editions, patch, pe};
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: patch_exe <CSTORM.exe> <CWARSDLL.DLL> <out dir> <sharp|smooth> [--no-p3] [--no-p5]");
        std::process::exit(2);
    }
    let no_p3 = args.iter().any(|a| a == "--no-p3");
    let no_p5 = args.iter().any(|a| a == "--no-p5");
    let look = args[4].as_str();
    let smooth = match look {
        "sharp" => false,
        "smooth" => true,
        other => panic!("the look is sharp or smooth, not {other}"),
    };
    let out = PathBuf::from(&args[3]);
    fs::create_dir_all(&out).unwrap();

    let mut exe = fs::read(&args[1]).expect("read exe");
    let mut dll = fs::read(&args[2]).expect("read dll");
    let ed = editions::identify(&exe, &dll).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1)
    });
    println!("edition: {} ({})", ed.name, ed.id);

    // Executable: the fixed patches (1.00a-en table), then the cave.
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
    let before_cave = exe.clone();
    cave::apply(&mut exe, smooth, false, false, &map).unwrap();
    let pe_after = pe::Pe::parse(&exe).unwrap();
    for name in [cave::SECTION_NAME, pe::IMPORT_SECTION_NAME] {
        let s = pe_after.sections.iter().find(|s| s.name == name).unwrap();
        println!("section {name}: va {:#x} file {:#x} size {}", pe_after.image_base + s.va, s.raw, s.vsize);
    }
    let names = ["A", "B", "C", "E1", "E2", "H1", "H2", "V1", "V2"];
    for ((va, n), name) in map.ranges().into_iter().zip(names) {
        println!("site {name} file {:#x} va {va:#010x} ({n} bytes)", pe_after.va_to_offset(va).unwrap());
    }
    let lnch = pe_after.sections.iter().find(|s| s.name == cave::SECTION_NAME).unwrap();
    let lnci_rva = pe_after.sections.iter().find(|s| s.name == pe::IMPORT_SECTION_NAME).unwrap().va;
    // The slots as planned on the file before the cave (what apply assembled the caves with);
    // the assert below shows the finished section holds exactly those caves.
    let slots = pe::Pe::import_slots(&before_cave, cave::DLL_NAME, &cave::IMPORTS, lnci_rva).unwrap();
    let slots = cave::Slots::from_vec(&slots).unwrap();
    let (code, layout) = cave::assemble(smooth, pe_after.image_base + lnch.va, &map.engine, &slots);
    assert_eq!(&exe[lnch.raw as usize..lnch.raw as usize + code.len()], &code[..]);
    let at = |o: usize| lnch.raw as usize + o;
    println!(
        "cave A file {:#x} ; cave B file {:#x} ; cave E1 file {:#x} ; cave E2 file {:#x} ; cave H file {:#x} ; table file {:#x}",
        at(layout.cave_a),
        at(layout.cave_b),
        at(layout.cave_e1),
        at(layout.cave_e2),
        at(layout.cave_h),
        at(layout.table)
    );
    let exe_path = out.join(format!("CSTORM-{look}.exe"));
    fs::write(&exe_path, &exe).unwrap();
    println!("{}  {}", editions::sha256_hex(&exe), exe_path.display());

    // DLL: the save/load fix (1.00a-en table).
    let dtable = patch::load(patch::tables::CWARSDLL_1_00A_EN).unwrap();
    let pe_dll = pe::Pe::parse(&dll).unwrap();
    let dapplied = patch::apply(&pe_dll, &mut dll, &dtable, &|_| true).unwrap();
    println!("dll patches applied: {dapplied:?} at file {:#x}", pe_dll.va_to_offset(dtable.patch[0].va).unwrap());
    let dll_path = out.join("CWARSDLL.DLL");
    fs::write(&dll_path, &dll).unwrap();
    println!("{}  {}", editions::sha256_hex(&dll), dll_path.display());
}
