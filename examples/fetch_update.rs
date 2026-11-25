//! Download Sierra's update with Revival's own code, into a folder of your choice: the manual
//! proof of `fetch.rs` against the real Internet Archive (Windows build, so run it under Wine).
//!
//! Usage: `fetch_update <folder> [own file]`. Prints the route taken and the file's path, or the
//! player-facing failure message.

use missionforce_cyberstorm_revival::fetch;
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().expect("usage: fetch_update <folder> [own file]"));
    let own = args.next().map(PathBuf::from);
    let mut last = 0;
    let r = fetch::obtain(&dir, own.as_deref(), None, &mut |n| {
        if n - last >= 256 * 1024 || n == missionforce_cyberstorm_revival::update::UPDATE_SIZE {
            eprintln!("{n} bytes");
            last = n;
        }
    });
    match r {
        Ok((p, route)) => println!("{route:?}: {}", p.display()),
        Err(f) => {
            println!("failed: {}", f.message());
            std::process::exit(1);
        }
    }
}
