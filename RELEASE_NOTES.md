# Rustify 0.2.4 (AJOffishal fork)

[Rustify 0.2.4](https://github.com/Davidonchik/rustify/releases/tag/v0.2.4) with more features and fixes. This is a build of a fork, not an official one.

## What’s new

- **Find in playlist:** press Ctrl+F in a playlist, Liked Songs or an album and type a title, artist or album in any order. Beyonce finds Beyoncé too.
- **Playlists open at once:** a list you have opened before is there right away and is refreshed while you look at it. Long lists load faster.
- **Lyrics in your language:** Rustify can show what each line means, from Google Translate. It is off until you turn it on.
- **Podcast episodes** in a playlist show up and play. A right click on an episode has the same options as on a song, such as Add to queue and Download.
- **Mix and DJ buttons** of the player can be hidden in **Settings**.
- **Less work for the graphics card:** on Windows, Rustify hardly draws while another window covers it.

## Fixes

- Rustify opens again when an open copy hangs and after the graphics driver crashed. It also starts from a folder with other downloaded DLL files.
- The log of a crash is still there after you open Rustify again.
- The Mix button and the DJ button no longer overlap.

## From the original 0.2.4

- Shared playlists refresh while you keep the page open.
- Rustify uses less memory when you search, switch pages or minimize it.
- A stall no longer keeps the next song from playing.
- Playlist Mix reads more transitions from Spotify and keeps your own ones after a restart.
- Local files with older tags show their artwork.

**Not in this build:** the snow, the New Year greeting and the new playback engine. Only the original may share them. Songs play with the engine of 0.2.3. If you want these parts, take the [official Rustify 0.2.4](https://github.com/Davidonchik/rustify/releases/tag/v0.2.4).

## Installing and updating

Download this build once and install it over the one you have. Your login and settings stay. **Check for updates** does not offer it to the first 0.2.4 of this fork, because the number of the version is the same.

The Windows files are not signed, so SmartScreen may warn about an unknown publisher. The macOS app is ad-hoc signed, see the [macOS guide](https://github.com/AJOffishal/rustify/blob/v0.2.4/MACOS.md#running-on-a-mac).

## Downloads

| Platform | Files | Built |
| --- | --- | --- |
| Windows x64 | `Rustify-0.2.4-windows-x86_64-Setup.exe` (installer) or `Rustify-0.2.4-windows-x86_64.exe` (portable) | January 1, 2027, on the PC of the fork’s owner |
| macOS 12+ (Apple Silicon and Intel) | `Rustify-0.2.4-macos-universal.dmg` or `.zip` | December 30, 2026, by GitHub |
| Linux x86_64 (glibc 2.39+) | `.deb`, `.rpm`, Arch `.pkg.tar.zst`, AppImage, `.tar.gz`, or the standalone binary | December 30, 2026, by GitHub |

GitHub does not build for this fork at the moment. So the macOS and Linux files are still the first ones. They have Find in playlist, but not the newer changes.

`SHA256SUMS.txt` has the checksums of all files. `Rustify-0.2.4-licenses.zip` has the licenses of what is in the Windows files.

[All changes](https://github.com/AJOffishal/rustify/compare/f538143...v0.2.4) · [License and third-party resources](https://github.com/AJOffishal/rustify/tree/v0.2.4#license-and-third-party-resources)
