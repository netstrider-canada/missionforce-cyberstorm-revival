# Vendored sources

| What | Version | Source | SHA-256 of the tarball as published by Xiph (checked 2026-11-17) | Licence |
| --- | --- | --- | --- | --- |
| libogg | 1.3.6 | https://downloads.xiph.org/releases/ogg/libogg-1.3.6.tar.gz | 83e6704730683d004d20e21b8f7f55dcb3383cdf84c0daedf30bde175f774638 | BSD-3-Clause (COPYING) |
| libvorbis | 1.3.7 | https://downloads.xiph.org/releases/vorbis/libvorbis-1.3.7.tar.gz | 0e982409a9c3fc82ee06e08205b1355e5c6aa4c36bca58146ef399621b0ce5ab | BSD-3-Clause (COPYING) |
| ogg-winmm | commit 11c13ecf727fc0b00b46e04acbf503a60e7df1db (2025-06-20) | https://github.com/ayuanx/ogg-winmm | git clone, .git removed | GPL-2.0 (LICENSE.txt) |
| rtptool | commit 07f230b60602d9c35ac6f12e6c2b98f2b8d4bccd (2026-11-11) | https://github.com/kr4uzi/rtptool (fork of https://github.com/bwrsandman/rtptool) | `git archive` of that commit, unedited | MIT (LICENSE) |
| libxmp-lite | 4.7.4 | https://github.com/libxmp/libxmp/releases/download/libxmp-4.7.4/libxmp-lite-4.7.4.tar.gz | d4b6108b6e8c7ecc106403bc4bab28fb46686867a7b5247567371ad557634c12 (checked 2026-11-19) | MIT (README, LICENSE section; copied to LICENSE). `src/md5.c` and `src/loaders/itsex.c` say they are public domain |

ogg-winmm is built as a separate 32-bit DLL (renamed WINMX.DLL) and placed beside the game; it
is not linked into the launcher. Its prebuilt `libs/*.a` are not committed (the workspace ignores `*.a`):
the build makes its own from the libogg and libvorbis sources here, and only
`tools/build-ogg-winmm.sh`'s comparison mode needs the upstream copies. libogg and libvorbis are linked statically into the launcher
for encoding the ripped tracks.

rtptool is linked into the launcher as a library (its "cli" feature off, so clap and its binary
are never built) to read Sierra's official 1.1 update data (src/update.rs, design leg 7). Its own
tests run with `cargo test --manifest-path vendor/rtptool/Cargo.toml --no-default-features`.

libxmp-lite plays the launcher's own music (design leg 9). It is compiled into Revival only when a
track is given at build time (`CYBERSTORM_LAUNCHER_MUSIC`); a build without one carries none of it.
Only `src/`, `src/loaders/`, `include/libxmp-lite/xmp.h`, `README` and `Changelog` are kept from the
tarball; its build systems, tests and Android files are left out. `LICENSE` is the README's LICENSE
section, copied unedited so the release's notices can read it as a file.
