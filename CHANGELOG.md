# Changelog

## 1.0.0 — 2026-11-29

First public desktop release for macOS, Windows and Linux.

- Redesigned the import screen and batch workspace. Click a file row to inspect
  it and drag the comparison slider all the way to either edge.
- Recompress selected images from their retained originals through MCP and
  export a single image or a ZIP. Clients can read exports in resumable chunks
  and delete finished jobs.
- Updated cookie, rmcp and url to address RustSec advisories.
- PNG optimization preserves 16-bit samples. Locked resize fields show the same
  dimensions as the exported image.
- Recompression frees superseded results and thumbnails. Long Unicode filenames
  fit within the export filesystem limit, including numbered duplicates.
- Settings can retry a failed load inside the dialog. Import and export errors
  stay visible across background refreshes, and Retry repeats the failed action.

## 0.1.0 — 2026-11-04

### Added

- Local batch JPEG, PNG and WebP compression using native Squoosh-family codecs.
- Persistent workspace, individual failures, cancellation, retry and archive.
- Split preview, zoom, format, quality, aspect-preserving resize and ICC policy.
- Safe single-file export and ZIPs with portable, collision-resolved names.
- Optional authenticated MCP server with explicit folder grants and desktop lifecycle.
- Tauri desktop packaging and isolated, real-backend browser journeys.
