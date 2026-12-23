<div align="center">
  <img src="docs/icon.png" width="92" alt="Reformat app icon" />
  <h1>Reformat</h1>
  <p><strong>Everyday file jobs, done on your Mac.</strong></p>
  <p>Convert photos, documents and spreadsheets, rearrange PDFs, turn clips into GIFs and unpack archives.<br />
  Nothing gets uploaded, and your originals are never touched.</p>

  <p>
    <img alt="macOS 11+" src="https://img.shields.io/badge/macOS-11%2B-20261f?style=flat-square" />
    <img alt="Latest release" src="https://img.shields.io/github/v/release/exfps/reformat?style=flat-square&color=d6ef72&labelColor=20261f" />
    <img alt="Built with Tauri, Rust and React" src="https://img.shields.io/badge/Tauri_·_Rust_·_React-20261f?style=flat-square" />
    <img alt="MIT license" src="https://img.shields.io/badge/license-MIT-20261f?style=flat-square" />
  </p>

  <p>
    <a href="https://github.com/exfps/reformat/releases/latest"><strong>Download for Mac (Apple Silicon)</strong></a>
    &nbsp;·&nbsp;
    <a href="CHANGELOG.md">What's new</a>
    &nbsp;·&nbsp;
    <a href="#install">Install notes</a>
  </p>

  <img src="docs/demo.gif" alt="Reformat: images, documents and spreadsheets, PDF pages, video to GIF, archives and dark mode" width="900" />
</div>

## Why Reformat

The same few file chores come up most weeks. Phone photos need to be JPGs for a website. A contract arrives as three separate PDFs. Someone sends a spreadsheet as `.xls` when you need a CSV. A screen recording would be easier to share as a GIF. Each job usually means a different website or app, and plenty of them want you to upload the file first.

Reformat does all of them in one window. It runs entirely on your Mac, using Rust and the frameworks macOS already has, so there's no account and nothing leaves your computer. Every job writes a new file and leaves the original exactly as it was.

## New in 1.2

- **Documents and spreadsheets.** There's a new tool for these. It turns Word, RTF, ODT, web pages and text files into PDF, Word and more, and moves spreadsheets between Excel, ODS, CSV, TSV and JSON.
- **iPhone photos and camera RAW.** HEIC, AVIF, TIFF and most RAW files now open in the image converter, and you can save as HEIC, AVIF or TIFF.
- **Rotate and remove PDF pages**, and save pages as PNG or JPG images.
- **More archives to unpack**: ISO disk images, CPIO and PKG installers.
- **Better with big files.** The window stays responsive while large files load, and Cancel works straight away, even halfway through a large archive.

The full list is in the [changelog](CHANGELOG.md).

## What you can do

### Images

Drop in a batch of photos and convert them all at once to JPG, PNG, WebP, HEIC, AVIF or TIFF. Resize with a preset (Web, Square, Thumbnail) or your own dimensions, choose whether pictures fit, fill or stretch, and set the quality. Name the results with a template such as `{name}-{width}w`, and drag the queue into whatever order you like. iPhone HEIC photos, AVIF and most camera RAW files open too, and photos keep the right way up.

### Documents and spreadsheets

Turn a Word document, RTF, ODT, web page or text file into a PDF, Word, ODT, RTF, HTML or plain-text file. Spreadsheets move between Excel (XLSX and XLS), ODS, CSV, TSV and JSON. An Excel file keeps all of its sheets, CSV files can use commas, semicolons or tabs, and values such as ZIP codes and phone numbers keep their leading zeros. You can drop documents and spreadsheets in together and pick an output format for each kind.

### PDFs

Merge files in the order you choose, split out every page or just the ranges you need, and rearrange, rotate or remove pages while looking at thumbnails of them. You can also build a PDF from images, tidy one up without lowering its quality, pull its text into Word or a text file, or save every page as a PNG or JPG. You can type page ranges as `1-3, 5`, `6-` for "to the end" and `-3` for "from the start".

### Video to GIF

Open an MP4, MOV or M4V, pick the moment, and choose the frame rate (8, 12 or 15 fps) and width (480, 640 or 720 px). The GIF can loop forever or play once, and it previews right in the app. Clips can run up to 30 seconds.

### Archives

Create ZIP, 7Z, TAR (plain, gzip, bzip2 or xz), GZIP, BZIP2 or XZ archives, with an optional password for ZIP and 7Z. Before you unpack anything you can look inside, test it, pick just the files you want, and decide what happens if a file already exists. RAR, ISO disk images, CPIO and PKG installers can be unpacked as well.

### Shortcuts and extras

- Drop files anywhere in the window and they go to the right tool.
- `⌘K` opens a command palette for tools, actions and recent files. `⌘O` opens the current tool's file picker.
- **Recent work** keeps a local list of everything you've made, each with a **Show in Finder** button.
- Light and dark themes, plus a compact layout if you like things tighter.

## Screenshots

<table>
<tr>
<td width="50%"><img src="docs/screenshot-documents.png" alt="Converting documents and spreadsheets" /></td>
<td width="50%"><img src="docs/screenshot-organize.png" alt="Rotating and rearranging PDF pages" /></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshot-images.png" alt="Converting a batch of images, including a HEIC photo" /></td>
<td width="50%"><img src="docs/screenshot-export.png" alt="Exporting PDF pages as PNG images" /></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshot-video.png" alt="Turning a video clip into a GIF" /></td>
<td width="50%"><img src="docs/screenshot-archives.png" alt="Looking inside a ZIP before unpacking it" /></td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshot-palette.png" alt="The command palette" /></td>
<td width="50%"><img src="docs/screenshot-dark.png" alt="Reformat in dark mode" /></td>
</tr>
</table>

## Install

1. Download the `.dmg` from the [latest release](https://github.com/exfps/reformat/releases/latest).
2. Open it and drag **Reformat** into **Applications**.
3. The first time you open it, Control-click Reformat and choose **Open**.

You need that extra step because the app is ad-hoc signed but not notarized: I haven't signed it with an Apple Developer certificate. If macOS still won't open it, clear the download's quarantine flag:

```bash
xattr -dr com.apple.quarantine /Applications/Reformat.app
```

Reformat needs macOS 11 or newer. The download is built for Apple Silicon; on an Intel Mac you can [build it from source](#build-from-source). Each release includes a `SHA256SUMS.txt` file if you want to check the download.

## Supported formats

| | Opens | Saves as |
| --- | --- | --- |
| **Images** | JPG, PNG, WebP, HEIC/HEIF, AVIF, TIFF, BMP, GIF, JPEG 2000, camera RAW (DNG, CR2, CR3, NEF, ARW, RAF, ORF, RW2) | JPG, PNG, WebP, HEIC, AVIF, TIFF |
| **Documents** | DOCX, DOC, RTF, ODT, HTML, TXT | PDF, DOCX, ODT, RTF, HTML, TXT |
| **Spreadsheets** | XLSX, XLSM, XLS, ODS, CSV, TSV, JSON | XLSX, CSV, TSV, JSON |
| **PDF** | PDF | PDF; DOCX and TXT (text only); PNG and JPG (one image per page) |
| **Video** | MP4, MOV, M4V | GIF |
| **Archives** | ZIP, 7Z, TAR, TAR.GZ, TAR.BZ2, TAR.XZ, GZIP, BZIP2, XZ, RAR, ISO, CPIO, XAR/PKG | ZIP, 7Z, TAR, TAR.GZ, TAR.BZ2, TAR.XZ, GZIP, BZIP2, XZ |

JPG, PNG and WebP are handled in Rust. Other image formats go through macOS's own image engine, so what opens depends a little on your macOS version (AVIF needs a recent one). Wide-colour photos, like the ones an iPhone takes, are converted to standard sRGB so their colours still look right. Documents are converted with macOS's built-in `textutil`, and RAR, ISO, CPIO and PKG are read with macOS's own `bsdtar`.

## Privacy and safety

- **Nothing leaves your Mac.** There's no telemetry, account, analytics or update check, and the app's content security policy blocks remote scripts, fonts and connections. Web pages you convert never load outside images or links. The [privacy notes](PRIVACY.md) have the details.
- **Originals are never changed.** Every job writes a new file, results only appear once they're complete, and if a file with the same name exists the new one gets a number instead of replacing it.
- **One bad file doesn't stop a batch.** A damaged image, PDF or document gets marked with an error and the rest carry on.
- **Archives are unpacked carefully.** Files go into a private staging folder first. Paths that try to escape the destination (absolute paths, `..`, symlink tricks) are refused, and unpacking stops if an archive tries to grow past 4 GB or 100,000 files. You can raise those limits for archives you trust.

<details>
<summary>All safety limits</summary>

| Limit | Default |
| --- | --- |
| Images | 80 MP, 512 MB, 32,000 px per side |
| PDFs | 512 MB, 5,000 pages |
| Documents and spreadsheets | 256 MB |
| Video | 8 GB |
| GIF | 30 seconds, 300 frames |
| Archive file | 32 GB |
| Unpacking | 4 GB unpacked, 100,000 files (adjustable) |
| Creating an archive | 64 GB, 20,000 files |

</details>

## Known limitations

- **Mac only.** The download is for Apple Silicon, it isn't notarized, and there's no auto-update yet.
- **Documents:** text, headings, lists, tables and pictures carry over, but complex Word layouts (columns, text boxes, headers and footers) may shift. Password-protected documents aren't supported.
- **Spreadsheets:** only values are kept. Formulas become their last result, formatting, charts and merged cells are dropped, and dates are written as `YYYY-MM-DD` text.
- **PDFs:** Word and text export only pick up selectable text, so scanned PDFs need OCR, which isn't included. Compression is lossless only, so it won't shrink a file by lowering image quality.
- **Images:** animated GIFs use their first frame, and colour profiles aren't embedded in the results.
- **GIFs** top out at 30 seconds and 300 frames. Very large ones may be too big to preview in the app; use **Show in Finder** instead.
- **Archives:** RAR, ISO, CPIO and PKG can be unpacked but not created. Encrypted RAR, split archives and editing an existing archive aren't supported, and 7Z always uses a balanced compression setting.
- Queues aren't kept between launches, and there's no Finder extension or "Open With" support yet.

## What's next

- OCR for scanned PDFs
- Inserting pages into a PDF
- Split archives, encrypted RAR, and adding to or removing from an existing archive
- A Finder extension and "Open With"
- A notarized universal build with auto-update
- A command-line mode

## For developers

### Build from source

You'll need macOS 11 or newer, the Xcode command-line tools with Swift (`xcode-select --install`), Node.js 20.19 or newer, and a current stable Rust toolchain.

```bash
npm install
npm run app:dev       # builds the Swift helper, then launches the app
npm run app:build     # builds the helper, the .app and the .dmg
```

The app and DMG end up in `src-tauri/target/release/bundle/`. `npm run dev` starts just the interface in a browser, but file actions only work inside the desktop app.

### How it fits together

The interface is React and TypeScript. It talks to a Rust backend through Tauri commands, and a small Swift helper does the work that needs Apple frameworks: video frames, ImageIO formats, PDF page rendering and document layout. Each job gets an ID and a cancel token, runs off the main thread, and reports progress back to the window. Errors are reported per file along with the result, so one bad file never hides the rest of a batch.

<details>
<summary>Project layout</summary>

```text
src/                          React 19 + TypeScript
  components/                 One workspace per tool, plus PDF panels, palette and settings
  store/workbench.tsx         Queues, jobs, activity, toasts and preferences
  lib/api.ts                  Typed bridge to the Tauri commands
  lib/pdfPreview.ts           Local PDF.js page thumbnails
  styles.css                  Light and dark themes
src-tauri/src/
  lib.rs                      Tauri commands and job wiring
  job.rs                      Job registry, cancel tokens, progress events
  media.rs                    Image decoding, resizing and encoding
  pdf.rs                      Merge, split, organize, compress, images to PDF, export
  docs.rs                     Documents (textutil and AppKit) and spreadsheets (calamine)
  video.rs                    Runs the Swift helper with progress, cancel and timeouts
  archive.rs                  Create, inspect, test and unpack, with the safety checks
  files.rs                    Safe names, templates, collisions, atomic writes
scripts/video_helper.swift    The Swift helper (built into src-tauri/binaries/)
```

</details>

### Tests

```bash
npm test                    # Rust test suite (53 tests)
npm run lint:rust           # cargo clippy --all-targets -- -D warnings
npm run fmt:rust            # cargo fmt
npm run build               # type-check and build the interface
```

The tests use real files and real macOS tools. They cover image conversion (including HEIC, AVIF and TIFF), every PDF operation, a real video-to-GIF run, document and spreadsheet round trips, archive round trips for every format it can create, and unpacking RAR, ISO, CPIO and PKG. They also cover the cases most likely to go wrong: corrupt and oversized inputs, path traversal and symlink attacks on unpacking, archive bombs, conflicts and cancellation.

### Releasing

Bump the version in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` and `src/lib/tools.ts`, add the release to [CHANGELOG.md](CHANGELOG.md), then push a tag such as `v1.2.0`. The [release workflow](.github/workflows/release.yml) builds the Apple Silicon DMG, writes a checksum file and attaches both to the GitHub release. If Developer ID signing secrets are set on the repository, it uses them.

## License

MIT. See [LICENSE](LICENSE), and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for the open-source pieces Reformat builds on.
