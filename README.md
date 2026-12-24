# Spectrifex

The video player of the Fexarium family, for Windows 10 (2004) or later. Its interface is in Spanish.

It plays files with FFmpeg, decodes on the GPU when the card can, and keeps its pitch at other speeds. Drop a file on the window, pass it on the command line or open it from the window.

## Build and run

The first time, `powershell -File tools/get_ffmpeg.ps1` downloads FFmpeg into `vendor/` (the build pinned in `tools/ffmpeg.lock`; see `THIRD_PARTY.md`).

```
cargo build --release
target\release\spectrifex.exe help
```

Before every commit: `powershell -File tools/check.ps1` (format, clippy without warnings and the tests, guards included). `tools/ship.ps1 -Message "..."` commits and pushes only if everything is green. To contribute, read `CONTRIBUTING.md`.

## Commands

| Command | Does |
|---|---|
| `spectrifex [file]` | Opens the window, and the file if one is given |
| `spectrifex probe <file> [--json]` | Writes the tracks of a file |
| `spectrifex decode-bench <file> [--frames N] [--software]` | Decodes a file as fast as possible and reports the speed |
| `spectrifex register` | Offers Spectrifex to open videos and opens Settings, where you choose it |
| `spectrifex unregister` | Removes that registration |
| `spectrifex --version` | The version |
| `spectrifex help` | The help |

## Install

With the Fexarium CLI, **once it exists**:

```
fexarium install spectrifex
```

Until then, from the [Releases](https://github.com/israeldeldesierto/spectrifex/releases) page: download `spectrifex-<version>-windows-x86_64.zip`, check its hash against the `.sha256` file (`Get-FileHash <zip>`) and unzip it wherever you like. There is no installer. Nothing is written to the registry unless you run `spectrifex register`, which writes under your user only. Run it from the folder where the program will stay. To uninstall, run `spectrifex unregister` if you registered it and delete that folder; settings and log are in `%LOCALAPPDATA%\Fexarium\Spectrifex\`.

To build the zip locally: `powershell -File tools/package.ps1` and `powershell -File tools/check_install.ps1 -SkipProbe`.

## Architecture

See `ARCHITECTURE.md`.
