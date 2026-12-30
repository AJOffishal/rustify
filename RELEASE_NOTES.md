# Rustify 0.2.4 (AJOffishal fork)

Find songs inside playlists and albums, plus the latest fixes from [the original Rustify](https://github.com/Davidonchik/rustify).

## What’s new

- **Find in playlist:** press **Ctrl+F** in a playlist, Liked Songs or an album, or use the magnifier button. On pages without songs to find, Ctrl+F goes to the main search.
- **Any order:** search by title, artist and album together. `artist - song`, `song - artist` and `album song` find the same song, and part of a word is enough.
- **No special characters needed:** `beyonce` finds Beyoncé, and `acdc` finds AC/DC.
- **Local files** use the same search, now including albums.
- Esc clears the search. The shortcut can be changed in **Settings → Keyboard**.

## Fixes from the original

- A song that stalls while playing is skipped.
- Rustify starts on AMD graphics cards where a shader stopped it, and opens again after the graphics driver crashed.

## Installing and updating

If you have the original Rustify, download this version once and install it over the old one. After that, **Settings → Check for updates** looks for new versions of this fork.

The Windows files are not signed, so SmartScreen may warn about an unknown publisher. The macOS app is ad-hoc signed, see the [macOS guide](https://github.com/AJOffishal/rustify/blob/v0.2.4/MACOS.md#running-on-a-mac).

## Downloads

| Platform | Files |
| --- | --- |
| Windows x64 | `Rustify-0.2.4-windows-x86_64-Setup.exe` (installer) or `Rustify-0.2.4-windows-x86_64.exe` (portable) |
| macOS 12+ (Apple Silicon and Intel) | `Rustify-0.2.4-macos-universal.dmg` or `.zip` |
| Linux x86_64 (glibc 2.39+) | `.deb`, `.rpm`, Arch `.pkg.tar.zst`, AppImage, `.tar.gz`, or the standalone binary |

`SHA256SUMS.txt` has the checksums of all files.

[All changes](https://github.com/AJOffishal/rustify/compare/f538143...v0.2.4) · [License and third-party resources](https://github.com/AJOffishal/rustify/tree/v0.2.4#license-and-third-party-resources)
