# Roadmap

## Phase 1 — Core robustness
- [x] Fix WAV output codec
- [x] Reset progress between batch files
- [x] Reliable cancellation
- [x] Track all dropped paths
- [x] Auto-select format fallback
- [x] Mixed media batch formats
- [x] ffmpeg next to exe fallback
- [x] Remove dead code

## Phase 2 — Batch & output
- [x] Skip already-converted files
- [x] Output folder templates / rename patterns
- [ ] Fix: huge empty space between file names when listing many files
- [ ] Preserve folder structure
- [ ] Queue management (remove/reorder)

## Phase 3 — Quality & codecs
- [ ] Bitrate/resolution/sample rate controls
- [ ] Two-pass encoding
- [ ] Hardware acceleration (NVENC/QSV/AMF)
- [ ] More formats (HEIC, AVIF, GIF, Opus, AAC)

## Phase 4 — Media tools
- [ ] Trim/crop/rotate
- [ ] Strip metadata
- [ ] Extract audio from video
- [ ] Concatenate videos
- [ ] Generate thumbnails

## Phase 5 — UX
- [ ] Thumbnails/previews
- [ ] ETA and estimated size
- [ ] Pause/resume
- [ ] Recent files, themes, shortcuts
- [ ] Auto-download ffmpeg if missing