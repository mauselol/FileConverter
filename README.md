<p align="center">
  <img src="assets/banner.png" alt="File Converter" width="720">
</p>

# File Converter

A native Windows file converter for images, video, and audio, built with
**Rust** and **Slint** on top of **ffmpeg**. Convert from the app, or straight
from Explorer's right-click menu.

## Highlights

- **Explorer integration** — right-click a supported file, choose
  **Convert with File Converter**, and pick a target format. The result is
  saved next to the original and an existing file is never overwritten.
- **Batch queue** — drop in files or a whole folder, then choose a target
  format for each file.
- **Quality control** — Small, Medium, High, and Max presets plus a custom
  0–100 quality slider, metadata stripping, two-pass video encoding, and
  hardware video decoding.
- **Output naming** — pick an output folder and rename with a `{name}`
  template.
- **Ten built-in themes** — seven dark palettes and three light ones. Pick one
  in Settings; it applies instantly and is remembered on the next launch.
- **Remembers your setup** — output folder, formats, preset, theme, and toggles
  are restored on the next launch.
- **Self-contained installer** — bundles `ffmpeg.exe` and `ffprobe.exe`, so no
  separate ffmpeg install is needed.

See [CHANGELOG.md](CHANGELOG.md) for what changed in each release.

## Supported formats

| Media  | Reads                                                        | Writes                                    |
| ------ | ------------------------------------------------------------ | ----------------------------------------- |
| Images | JPG, JPEG, PNG, WEBP, BMP, TIFF, TIF, GIF, ICO, HEIC, AVIF   | PNG, JPG, WEBP, BMP, GIF, TIFF, AVIF      |
| Video  | MP4, MKV, WEBM, AVI, MOV, WMV, FLV, M4V, MPEG, MPG, TS, M2TS | MP4, MKV, WEBM, AVI, MOV                  |
| Audio  | MP3, WAV, FLAC, OGG, AAC, M4A, OPUS, WMA                     | MP3, M4A, AAC, OPUS, WAV, FLAC, OGG       |

HEIC and ICO are recognized inputs but are not offered as outputs.

## Install

Windows 10 or 11 (64-bit).

> **Version status:** this page documents `main`, which is ahead of the latest
> release (v0.4.0). The machine-wide cascading Explorer menu, headless
> `--convert` mode, sidebar interface, and ten-theme picker described below are
> not in the v0.4.0 installer. Build from source to use them now, or wait for
> the next release.

### Latest release (v0.4.0)

1. Download `FileConverter-Setup-*.exe` from
   [Releases](https://github.com/mauselol/FileConverter/releases/latest).
2. Run it. v0.4.0 installs to `C:\Program Files (x86)\FileConverter` by
   default, bundles
   ffmpeg and ffprobe, and adds a per-user, per-extension **Convert with File
   Converter** item on first launch (it opens the app; it does not convert
   directly).
3. Start **File Converter** from the Start menu.

### Build from main

Build the app as described [below](#building-from-source), then register the
Explorer menu from an elevated PowerShell window:

```powershell
& ".\target\release\fileconverterrust.exe" --register-shell
```

The installer on `main` targets 64-bit Windows and installs to the native
`C:\Program Files\FileConverter` by default.

## Explorer integration

With the menu registered — by the next release's installer or by
`--register-shell` from a source build — right-click a supported file and
choose **Convert with File Converter**. On Windows 11 it usually lives under
**Show more options**.

The submenu lists the output formats for that media type:

| Right-clicked file | Formats offered                        |
| ------------------ | -------------------------------------- |
| Image              | PNG, JPG, WEBP, BMP, GIF, TIFF, AVIF   |
| Video              | MP4, MKV, WEBM, AVI, MOV               |
| Audio              | MP3, M4A, AAC, OPUS, WAV, FLAC, OGG    |

Conversions run headlessly and write beside the source file — your saved
output name pattern still applies. Existing files are never replaced:
converting `clip.mp4` to MKV when `clip.mkv` already exists produces
`clip (2).mkv`, and converting `clip.mkv` to MKV produces
`clip (converted).mkv`.

The menu is machine-wide, so every user on the PC sees it. If it goes missing,
repair it from an elevated PowerShell window (adjust the path if you installed
somewhere else):

```powershell
& "C:\Program Files\FileConverter\fileconverterrust.exe" --register-shell
```

Remove it with `--unregister-shell`; reinstalling also repairs it. The next
release's installer runs the registration automatically, even if you skip the
post-install launch.

## Command line

Builds from `main` also provide a headless mode that is handy in scripts:

```powershell
& "C:\Program Files\FileConverter\fileconverterrust.exe" --convert <format> <file> [--quiet]
```

For example, to convert a PNG to WEBP in place:

```powershell
& "C:\Program Files\FileConverter\fileconverterrust.exe" --convert webp "C:\Photos\cover.png"
```

The examples use the next release's default install path; for a source build,
replace it with `target\release\fileconverterrust.exe`.

The output is written next to the source file and never over it. `--quiet`
suppresses the result dialog and reports success through the exit code (`0` on
success, `1` on failure). Without `--quiet`, a dialog shows the saved file or
the error.

## Using the app

- **Convert** — add files by drag and drop, **Add files** (Ctrl+O), or
  **Add folder** (Ctrl+Shift+O). Every queued file has its own target-format
  picker.
- **Queue** — review everything waiting to convert.
- **Settings** — quality preset and slider, category filters, skip-existing,
  strip-metadata, two-pass, hardware decoding, a ten-theme picker, and the
  activity log.
- **Convert** (Ctrl+Enter) starts the batch; **Esc** cancels it. Ctrl+1,
  Ctrl+2, and Ctrl+3 switch pages.
- The output folder and name pattern live on the Convert page; `{name}` is the
  original file name without its extension.

Settings are stored in `%APPDATA%\FileConverter\settings.json`.

## Building from source

Requirements: Windows, [Rust](https://rustup.rs/) stable (the project uses
edition 2024), and the MSVC C++ build tools.

```powershell
git clone https://github.com/mauselol/FileConverter.git
cd FileConverter

cargo build --release
```

The binary is `target\release\fileconverterrust.exe`. It looks for
`ffmpeg.exe` and `ffprobe.exe` next to the executable and on `PATH`; copy them
beside the binary or install ffmpeg:

```powershell
winget install ffmpeg
```

## Building the installer

The [release workflow](.github/workflows/release.yml) builds the application
and installer for every `v*` tag. To build locally:

1. `cargo build --release`
2. Put `ffmpeg.exe` and `ffprobe.exe` in the repository root.
3. Compile `installer.iss` with
   [Inno Setup 6.3 or newer](https://jrsoftware.org/isinfo.php):

```powershell
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer.iss
```

The installer is written to the repository root as
`FileConverter-Setup-<version>.exe`.

## Project layout

```text
assets/              # logo, app icon, README banner
src/
├── main.rs          # entry point; Explorer menu registration and flags
├── quick_convert.rs # headless --convert used by the Explorer verbs
├── slint_ui.rs      # window, callbacks, drag and drop, theme application
├── themes.rs        # the ten built-in color palettes
├── engine.rs        # queue, settings, progress, format table
├── converter.rs     # ffmpeg arguments, output naming, supported extensions
└── ffmpeg.rs        # ffmpeg/ffprobe discovery, probing, progress parsing
ui/
├── main.slint       # build entry point
├── app.slint        # window, navigation, pages
├── models.slint     # FileItem data model
├── theme.slint      # colors, radii, and brushes
└── components/      # sidebar, drop zone, queue, buttons, inputs
```

The SVG masters and their generator live in `assets/`. To rebuild the PNG, ICO,
and banner assets:

```powershell
cd assets
bun install
bun run generate
```

## Contributing

Pull requests are welcome! For major changes, please open an issue first to
discuss what you'd like to change.

## License

[MIT](LICENSE)

## Acknowledgments

- [ffmpeg](https://ffmpeg.org/) — the conversion engine
- [Slint](https://slint.dev/) — the declarative GUI toolkit
- [rfd](https://github.com/PolyMeilex/rfd) — native file dialogs
