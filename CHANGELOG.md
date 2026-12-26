# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

<!-- markdownlint-disable MD024 -->

## [Unreleased]

## [0.4.1] - 2026-12-24

This is the last release before Revival and the Community Patch projects merge. This release lets players with the original European CD play with Revival and prepares for the big merge ahead.

### Added

- Credits now name the Revival team (netstrider-canada, lordcorgo and Eschaton), in a new order each time you open them.
- The README and the Credits now thank the players who reported problems or helped make Revival better.

### Changed

- The online manual now opens from opencyberstorm.net.

### Fixed

- The installer now accepts a disc without a ver.txt file, such as the European CD. Thanks to [Frazzer3494](https://github.com/Frazzer3494) for reporting it and sending the disc's file list ([#4](https://github.com/netstrider-canada/missionforce-cyberstorm-revival/issues/4)).

## [0.4.0] - 2026-12-10

### Added

- Revamped `Settings` so that it splits options across six tabs: Your game, Picture, Sound, Cybrids, Manual, and Updates. Ctrl+Tab moves between them, and every Alt letter works from any tab.
- The game's manual now opens offline, in a new window, drawn by the Edge engine (WebView2) that Windows 10 and 11 already have. It uses mj.Jernigan's RBXIT manual and loads the help page most relevant for the screen you are currently on in the game. Help > Contents, Get Help, right-clicking a Bioderm and the Game manual button all open it.
- A new Manual tab in Settings chooses which manual opens: Revival's offline RBXIT manual (the default) or the Online CyberStorm Museum manual in your browser. If the chosen one cannot open, Revival tries the other, then Windows' help viewer as a last resort.
- The Cybrids tab now says that only Cybrids destroyed with Revival 0.3.0 or later count, because older saves did not record which kinds were destroyed. Still looking at backwards compatibility.

### Changed

- Settings now fits a 1366 x 768 laptop screen at 125% scaling, so Save is always on screen.
- Every setting now says in plain words what it does when ON and when OFF, and the Cybrid choices are no longer marked EXPERIMENTAL.
- Credits now thank Matt (mj.Jernigan) for the RBXIT manual, and list the Edge engine (WebView2) and libchm with their licences.

### Fixed

- Accessibility: In Windows high-contrast mode, the Install screen's coloured text now uses your high-contrast colours.

## [0.3.1] - 2026-12-07

### Changed

- Credits now say more plainly that Revival follows on from RBXIT, the patch that fixed CyberStorm first.

### Fixed

- In battle, your Cybrid's small picture in the bottom bar now fits inside the shield ring instead of running over the buttons beside it. Revival makes the fitted pictures from your own game files; nothing from the game is shipped. The same pictures also keep their shape in the target view and the Shields panel.
- A Cybrid's picture in the Shields panel is now green like a human Herc's.

## [0.3.0] - 2026-12-05

### Added

- You can deploy reverse-engineered Cybrids in single player. Two experimental choices in Settings, both off by default, let you buy and sell Cybrid Hercs and change their parts (except battery).

### Changed

- Settings is rearranged: Music and Volume now sit beside the opening movie and water options. I will revamp Settings soon.

### Fixed

- The game no longer crashes or shows an error box when your force holds a Cybrid, in the Herc Bay, on the upgrade screen and in battle.

## [0.2.2] - 2026-12-02

### Fixed

- On very wide screens (such as 5120 x 1440), the bar along the bottom of the battle screen now reaches the right edge. It used to stop short and leave a black block.
- On tall, portrait screens (such as 1080 x 1920), the left column of the battle screen now reaches the bottom. It used to stop short and leave a black block.

## [0.2.1] - 2026-12-01

### Fixed

- Help > Contents and Help > Get Help in the game now open the Herc Commander's Guide in your browser. They used to start an old manual viewer that Windows 10 and 11 cannot run.

## [0.2.0] - 2026-11-25

### Added

- A smooth filter you can turn on in Settings: off is how the 1996 game drew its picture, jagged; on is less jagged but with some sharp details lost.

### Changed

- Game display automatically adjusts to your window. The zoom setting is gone.
- Windowed mode is working much better.
- Revival hides its own window while the game is running.
- To draw the picture at any size, Revival now places a small helper file of its own, CSFIT.DLL, beside the game. Uninstall removes it.

### Fixed

- The game no longer crashes when you press Save or Open in its save and load windows.

## [0.1.0] - 2026-11-25

### Added

- Installs MissionForce: CyberStorm from your own CD into a folder of your choice, keeps an untouched copy of the disc's files beside it, and checks every file against a hash as it goes.
- Works with the GOG copy too: Revival finds it by itself and only ever reads GOG's folder, so your GOG install keeps working.
- Adds Sierra's official 1.1 update to a CD install, fetched from the Internet Archive and checked against a fingerprint, unless you choose No.
- Makes the game start on Windows 10 and 11 with no compatibility mode, no wrapper and no display-mode switching.
- Uses your whole screen: the battlefield fills the window, and a zoom setting (1x, 2x or 3x) makes everything bigger on large screens, including the menus, the base, the briefings and the movies.
- Fixes saving and loading, which crashed the original on Windows 10 and 11.
- Fixes the sound effects, which play as silence or noise on today's Windows.
- Plays the CD music without the CD.
- Stops a false "low on hard drive space" warning on large disks.
- A settings screen for zoom, full screen or window, the bigger battlefield, the hint line, the opening movie, and the music and its volume.
- A log of every install and every run, and a problem report you can attach to a bug report when the game stops with an error.
- A Game manual button that opens the Herc Commander's Guide in your browser, because the game's own Help button no longer runs on Windows.
- An optional check for new versions, off until you turn it on, that updates Revival with one click.
- A Credits screen with every licence in full; each web address on it opens in your browser.
- Uninstall, which removes everything Revival made and offers to keep your saved games.
- Plays "Stranglehold" by Jeroen Tel (WAVE) while you are in Revival, with his permission. One button turns it off.
