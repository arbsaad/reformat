# Changelog

## 1.2.0 — 2026-12-14

### Added

- Image input: HEIC/HEIF, AVIF, TIFF, BMP, GIF, JPEG 2000 and camera RAW (DNG, CR2, CR3, NEF, ARW, RAF, ORF, RW2), decoded by macOS ImageIO and converted to sRGB
- Image output: HEIC, AVIF and LZW-compressed TIFF
- PDF Organize can rotate pages in quarter turns and remove pages before saving
- PDF Export renders pages to PNG or JPG at 72, 150 or 300 dpi
- Archives: unpack ISO, CPIO and XAR/PKG through macOS `bsdtar`, with the same staging and safety limits as RAR
- Page ranges accept an open start such as `-3`
- New **Documents** tool: convert DOCX, DOC, RTF, ODT, HTML and TXT to PDF, DOCX, ODT, RTF, HTML or TXT (macOS `textutil`, with PDF pages laid out by AppKit), offline and without loading anything an HTML file links to
- Spreadsheets: convert XLSX, XLSM, XLS, ODS, CSV, TSV and JSON to XLSX, CSV, TSV or JSON. Every sheet is kept in XLSX; CSV delimiters and encodings are detected; IDs such as ZIP codes keep their leading zeros

### Fixed

- The window no longer freezes while images, PDFs, archives or videos are being read: those commands now run off the main thread
- Cancel now stops in the middle of a large archive entry or compressed stream instead of waiting for it to finish (extract, create and test)
- Video → GIF no longer silently cuts a clip short at 300 frames; the clip length is capped up front and the UI shows it
- Output names are filled in one pass, so a file named like a token (`{width}.jpg`) can't be expanded twice and the preview matches the result

## 1.1.0 — 2026-11-24

### Added

- Video → GIF: trim a moment from MP4, MOV or M4V with Apple's AVFoundation engine, at 8, 12 or 15 fps and 480, 640 or 720 px, looping or playing once
- Archives: create ZIP, 7Z, TAR, TAR.GZ, TAR.BZ2, TAR.XZ, GZIP, BZIP2 and XZ; inspect, test and unpack them, plus RAR
- Archive safety: staged extraction, path traversal and symlink protection, conflict policies, selective extraction and adjustable size and file limits
- PDF export: turn selectable PDF text into a `.docx` or `.txt` file, for all pages or a page range
- Command palette: `⌘K` searches tools, PDF modes and recent output files
- Pinned tools, recent tools, and comfortable or compact density

### Changed

- A friendlier interface: a warm light theme, a real dark theme and simpler labels

## 1.0.0 — 2026-11-24

### Added

- Batch image conversion and resizing for JPG, PNG and WebP
- Presets for web, square, thumbnail, original and custom dimensions
- Fit, fill-and-crop and stretch resize modes with optional upscaling
- EXIF orientation handling, quality control and safe filename templates
- Drag-to-reorder image queue with per-file status and Finder reveal
- PDF merge with drag-to-reorder reading order
- PDF split: every page or custom page ranges
- PDF organizer with locally rendered page thumbnails and drag/arrow reorder
- Images-to-PDF with A4, Letter and fit-to-image page sizes and margins
- Lossless PDF clean-up with optional metadata stripping
- Global drag-and-drop routing, ⌘O picker shortcut, live progress events
- Cooperative cancellation and crash-safe atomic output writes
- Local activity history with one-click Finder reveal
- macOS `.app` and `.dmg` packaging, app icon, privacy-focused CSP
- 17 Rust tests covering corrupt and oversized files, cancellation, and PDF structural operations

### Known limitations

- The distributed build is ad-hoc signed, not notarized.
- PDF compression is lossless only; image data inside a PDF is not resampled.
- Password-protected PDFs and HEIC inputs are not supported.
- macOS minimum: 11.0; provided DMG is Apple Silicon.
