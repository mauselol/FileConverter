# Changelog

All notable changes to File Converter are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.5.0] - 2026-12-07

### Added

- Ten built-in color themes — Midnight, Graphite, Ocean, Aurora, Ember,
  Rosewood, Nord, Paper, Sakura, and Mint — switchable from Settings and
  restored on the next launch. The title bar follows the selected light or
  dark mode, and the theme cards can be selected from the keyboard.
- App icon embedded in the executable, window, shortcuts, and installer
  script, with product version metadata in the file properties. The README
  now uses a new wordmark banner.
- **Convert with File Converter** in Explorer's right-click menu for supported
  images, videos, and audio files. The menu cascades into the target formats
  that fit the file's media type.
- Headless `--convert <format> <file> [--quiet]` mode, used by the Explorer
  verbs and available for scripts.
- `--register-shell` and `--unregister-shell` flags to install or remove the
  Explorer integration.
- Redesigned Slint interface with a sidebar (Convert, Queue, Settings), a
  per-file format picker, keyboard shortcuts, and an activity log.
- Installer uninstall entries that remove the machine-wide Explorer menus and
  target commands, plus the current user's legacy per-user verbs, even if the
  application executable cannot run.

### Changed

- The Explorer menu is registered once by the installer instead of on every
  application launch.
- Menus and target commands are registered machine-wide in Explorer's
  `CommandStore`; registration is all-or-nothing and rolls back on failure.
- Menus are attached to the root `*` class and filtered by file extension with
  `AppliesTo`, so they also appear for files associated with third-party
  players such as VLC.
- Registration repairs stale layouts and removes the older per-user
  per-extension and perceived-type menus.
- The installer enables 64-bit install mode and requires 64-bit Windows, so the
  app installs to the native `Program Files` folder. Requires Inno Setup 6.3+.

### Fixed

- The context menu was missing for file types whose ProgID does not inherit
  perceived-type verbs.
- A failed registration could leave an empty menu behind.

## [0.4.0] - 2026-12-06

### Changed

- Replaced the egui front-end with Slint and rebuilt the queue, settings, and
  progress reporting around the new UI layer.
- The release workflow now fails when the pushed tag does not match
  `Cargo.toml` and when the installer asset is missing.

## [0.3.5] - 2026-12-02

### Added

- Per-file output format picker, so one batch can produce several formats.
- Right-click **Convert with File Converter** verbs for supported extensions
  (per-user at the time; superseded by the machine-wide menus above).

### Changed

- Interface redesign: new dark theme, logo, animated drop zone, color-coded
  activity log, and hover tooltips.
- Conversion progress is throttled to cut needless repaints.

### Fixed

- Overwrite confirmation is evaluated before skip-existing filtering.
- Adding a file no longer replaces a user-selected output folder.
- The file picker filter covers every supported format.
- Older settings files load with defaults for newly added fields.
- The progress bar updates during conversion.
- Cover art is only mapped for audio containers that support it.
- `-b:v` and `-b:a` receive valid bits-per-second values.
- The per-file format picker stays in sync with the default format.

## [0.3.4] - 2026-12-01

### Added

- Hardware-accelerated decoding option.
- Two-pass video encoding.
- Bitrate control through quality presets.
- Output name template using `{name}`.
- HEIC, AVIF, and Opus support, plus GIF, TIFF, and AAC.

## [0.3.3] - 2026-12-01

### Added

- Strip metadata option.
- Skip already-converted files option.
- `ROADMAP.md`.

### Fixed

- ffmpeg and ffprobe fall back to copies next to the executable.
- Mixed-media batches show every enabled format.
- Auto-selected formats fall back to all enabled formats.
- All dropped paths are tracked, and clearing inputs resets category state.
- Removed dead path-validation code.

## [0.3.2] - 2026-12-01

Maintenance release with no user-facing changes.

## [0.3.1] - 2026-12-01

- UI polish and bulk conversion improvements.

## [0.3.0] - 2026-12-01

### Added

- Bulk conversion: select multiple files, choose an output directory, and
  convert the queue sequentially.

## [0.2.0] - 2026-12-01

### Added

- Quality presets (Small, Medium, High, Max) with a custom quality slider.
- Overwrite confirmation.

### Changed

- Interface polish and layout improvements.

### Fixed

- Progress bar accuracy.

## [0.1.0] - 2026-11-30

- Initial release: drag-and-drop conversion for images, video, and audio,
  ffmpeg integration, and settings persistence.

Patch releases 0.1.1–0.1.8 introduced the installer script and GitHub Actions
release workflow, plus format category toggles, dedicated drag zones,
automatic format suggestions, removal of the console window, and preservation
of audio metadata and cover art.
