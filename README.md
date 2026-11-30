# File Converter

A modern, lightweight file converter for Windows built with **Rust** and **egui**. Convert images, videos, and audio between formats using ffmpeg under the hood.

## Features

- 🖼️ **Images**: PNG, JPG, WEBP, BMP, TIFF, GIF, ICO, HEIC, AVIF
- 🎬 **Video**: MP4, MKV, WEBM, AVI, MOV, WMV, FLV, and more
- 🎵 **Audio**: MP3, WAV, FLAC, OGG, AAC, M4A, WMA
- 📁 **Drag & drop** — drag files directly onto the window
- 🎯 **Auto format suggestions** — drops an image? It suggests PNG/JPG/WEBP. Drops a video? It suggests MP4/MKV/WEBM.
- ⚙️ **Quality presets** — Small, Medium, High
- 💾 **Remembers your settings** — last input folder, format, and preset
- 📊 **Progress tracking** with live progress bar and log
- 🖥️ **Clean dark-themed GUI**

## Screenshots

*(Add screenshots here of the main window, drag-and-drop zone, and conversion in progress)*

## Prerequisites

**ffmpeg** must be installed on your system and available on your PATH.

Install via winget:
```powershell
winget install ffmpeg
```

Or download from [ffmpeg.org](https://ffmpeg.org/download.html).

## Building from Source

```powershell
# Clone the repository
git clone https://github.com/YOUR_USERNAME/FileConverter.git
cd FileConverter

# Build in release mode
cargo build --release

# Run
cargo run
```

The release binary will be at `target/release/fileconverterrust.exe`.

## Usage

1. Launch the app
2. **Browse** for an input file, or **drag and drop** a file onto the window
3. The app auto-suggests the output path and target format based on your file type
4. Choose your **target format** and **quality preset**
5. Click **Convert File**
6. Watch the progress bar and log — find your converted file at the output path

## Project Structure

```
src/
├── main.rs       # eframe entry point
├── app.rs        # GUI (egui), drag-and-drop, settings
├── converter.rs  # ffmpeg argument building, path validation
└── ffmpeg.rs     # ffmpeg/ffprobe detection, duration probing, progress parsing
```

## Contributing

Pull requests are welcome! For major changes, please open an issue first to discuss what you'd like to change.

## License

[MIT](LICENSE)

## Acknowledgments

- [ffmpeg](https://ffmpeg.org/) — the conversion engine
- [egui](https://github.com/emilk/egui) — the immediate mode GUI library
- [eframe](https://github.com/emilk/egui/tree/master/crates/eframe) — native application framework
- [rfd](https://github.com/RustFileDialog/rust-file-dialog) — native file dialogs
