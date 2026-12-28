# Tavern Jukebox

![Tavern Jukebox](images/card.png)

A small song card for Spotify that floats over World of Warcraft. It shows the current song, cover art and progress, with playback buttons, a volume bar and an optional audio analyzer. Windows 10 or 11, about 550 KB, no installer.

**[Download TavernJukebox.exe](https://github.com/Valdstuff/tavern-jukebox/releases/latest/download/TavernJukebox.exe)** (latest release)

Unofficial. Not affiliated with or endorsed by Spotify, Blizzard Entertainment or Winamp. "World of Warcraft" and "Spotify" are trademarks of their owners. The RetroAmp theme is a nod to the classic Winamp look and uses no Winamp code or assets.

## Requirements

- Windows 10 or 11.
- The Spotify desktop app, running. The Spotify web player in a browser is not supported, because the program looks for the desktop app's media session and process.

## What it does

- Appears only while a World of Warcraft window is open and visible, and follows whichever WoW window is in front. Works with WoW: Forever. It should also work with Retail, Classic, Classic Era and test clients, but those are untested. Recognised programs: `Wow.exe`, `WowB.exe`, `WowT.exe`, `WowClassic.exe`, `WowClassicB.exe`, `WowClassicT.exe`, `Wow-64.exe`.
- Reads the song, cover, position and shuffle/repeat state from Windows media controls. No Spotify login, no network access.
- Previous, play/pause and next, shuffle and repeat, click-to-seek on the progress line, and a volume bar for Spotify's level in the Windows mixer.
- Seven themes, full and minimal layouts, scrolling long titles, a cover that fades between songs.
- Optional analyzer in ten styles. It listens only to Spotify's audio through Windows per-process loopback, in memory, and never saves or sends it. This needs Windows 10 build 20348 or later.
- Drag the card to move it. The card is created so that clicking it does not take focus from the game.

## Screenshots

All pictures use a made-up song and cover. The analyzer pictures use a synthetic test signal, not real music.

Themes:

![Themes](images/themes.png)

Analyzer styles:

| | |
|---|---|
| **Bars**<br>![Bars](images/analyzer-bars.gif) | **Blocks**<br>![Blocks](images/analyzer-blocks.gif) |
| **Dots**<br>![Dots](images/analyzer-dots.gif) | **Filled curve**<br>![Filled curve](images/analyzer-filled_curve.gif) |
| **Line curve**<br>![Line curve](images/analyzer-line_curve.gif) | **Mirrored**<br>![Mirrored](images/analyzer-mirrored.gif) |
| **Oscilloscope**<br>![Oscilloscope](images/analyzer-oscilloscope.gif) | **Radial**<br>![Radial](images/analyzer-radial.gif) |
| **Solid bars**<br>![Solid bars](images/analyzer-solid_bars.gif) | **Thin lines**<br>![Thin lines](images/analyzer-thin_lines.gif) |

Settings:

![Settings](images/settings.png)

## Install and remove

Tavern Jukebox is a single standalone program with nothing to install. Download [`TavernJukebox.exe`](https://github.com/Valdstuff/tavern-jukebox/releases/latest/download/TavernJukebox.exe) (the latest [release](https://github.com/Valdstuff/tavern-jukebox/releases/latest)), put it in a folder of its own and run it. Settings are saved in `TavernJukebox.ini` next to the program. Right-click the card or the tray icon for Settings, Help & About, Start with Windows (off until you tick it) and Exit.

The exe is not code signed yet. Windows Defender SmartScreen may block it as an unrecognized app. If you choose to run it, click **More info**, then **Run anyway**. If that button is missing, right-click the file, open Properties and tick **Unblock** on the General tab.

To remove it, exit the program and delete its files. If you ticked Start with Windows, untick it first, because that adds one startup entry.

First-run defaults: Plain dark theme, cover art on, analyzer off, volume bar and playback buttons always visible, 85% opacity, grows from the bottom left, Start with Windows off.

## Code signing policy

Releases are currently **not code signed**. The project has not applied for free code signing yet.

- **Build:** every release exe is built by GitHub Actions from the source in this repository (`.github/workflows/build.yml`). A version tag creates a draft release; the maintainer publishes it by hand.
- **Team:** [Valdstuff](https://github.com/Valdstuff) is the only author, reviewer and approver.
- **Privacy:** this program does not send any information to other networked systems. It has no network code. It reads Spotify's now-playing state from Windows media controls, and the optional analyzer listens to Spotify's audio in memory only. It stores settings in `TavernJukebox.ini` next to the program.

## Build

Requires Rust and the MinGW-w64 toolchain (the build script calls `x86_64-w64-mingw32-windres`).

```
rustup target add x86_64-pc-windows-gnu
cargo build --release
```

The program is `target/x86_64-pc-windows-gnu/release/TavernJukebox.exe`.

Developer flags: `-demo [ms]` plays made-up songs without Spotify, `-snap <png>` writes each frame to a PNG, `-settings` and `-menu` open those windows on start, `-layout <path>` writes layout coordinates.

## Credits

Created by Valdstein with the assistance of AI (Claude, by Anthropic).

The RetroAmp theme's analyzer and playlist colours come from [Webamp](https://github.com/captbaritone/webamp) by Jordan Eldredge (MIT). The program is built on Microsoft's [windows-rs](https://github.com/microsoft/windows-rs) crates (MIT or Apache-2.0) and the Rust standard library. Full notices are in `THIRD_PARTY_NOTICES.md`.

## Licence

MIT, see `LICENSE`. Third-party notices are in `THIRD_PARTY_NOTICES.md`.
