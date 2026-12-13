//! Documents and spreadsheets.
//!
//! Documents (DOCX, DOC, RTF, ODT, HTML, TXT) are converted by macOS's own
//! `textutil`; PDF output is laid out by the helper with AppKit. Spreadsheets are
//! read with calamine (XLSX, XLS, ODS) or parsed here (CSV, TSV, JSON), and XLSX
//! is written here with the `zip` crate.

use crate::files::{display_name, prepare_output_dir, sanitize_stem, unique_output_path};
use crate::job::{cancelled, emit_progress, FileError, JobOutcome, OutputFile};
use calamine::{open_workbook_auto, Data, Reader};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::fmt::Write as _;
use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
use tauri::AppHandle;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const MAX_INPUT_BYTES: u64 = 256 * 1024 * 1024;
pub const DOCUMENT_INPUTS: [&str; 7] = ["docx", "doc", "rtf", "odt", "html", "htm", "txt"];
pub const SHEET_INPUTS: [&str; 7] = ["csv", "tsv", "xlsx", "xlsm", "xls", "ods", "json"];
const DOCUMENT_OUTPUTS: [&str; 6] = ["pdf", "docx", "odt", "rtf", "html", "txt"];
const SHEET_OUTPUTS: [&str; 4] = ["csv", "tsv", "xlsx", "json"];
const EXCEL_MAX_ROWS: usize = 1_048_576;
const EXCEL_MAX_COLUMNS: usize = 16_384;
const EXCEL_MAX_CELL_CHARS: usize = 32_767;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertDocumentsRequest {
    pub job_id: String,
    pub inputs: Vec<String>,
    pub output_dir: Option<String>,
    /// Target for document inputs: pdf, docx, odt, rtf, html or txt.
    pub document_format: String,
    /// Target for spreadsheet inputs: csv, tsv, xlsx or json.
    pub sheet_format: String,
}

type Rows = Vec<Vec<String>>;

struct Sheet {
    name: String,
    rows: Rows,
}

fn extension(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn run_convert_documents(
    app: Option<&AppHandle>,
    token: std::sync::Arc<AtomicBool>,
    request: ConvertDocumentsRequest,
) -> Result<JobOutcome, String> {
    let started = Instant::now();
    if !DOCUMENT_OUTPUTS.contains(&request.document_format.as_str())
        || !SHEET_OUTPUTS.contains(&request.sheet_format.as_str())
    {
        return Err("Choose a supported output format.".to_string());
    }
    if request.inputs.is_empty() {
        return Err("Add at least one document or spreadsheet.".to_string());
    }
    let total = request.inputs.len();
    let mut outputs = Vec::new();
    let mut errors = Vec::new();
    let mut was_cancelled = false;
    emit_progress(
        app,
        &request.job_id,
        "documents",
        total,
        0,
        request.inputs.first().cloned(),
        "running",
    );
    for (index, input) in request.inputs.iter().enumerate() {
        if cancelled(&token) {
            was_cancelled = true;
            break;
        }
        match convert_one(input, &request, &token) {
            Ok(mut written) => outputs.append(&mut written),
            Err(error) if error == "Cancelled" => {
                was_cancelled = true;
                break;
            }
            Err(error) => errors.push(FileError {
                path: input.clone(),
                name: display_name(input),
                message: error,
            }),
        }
        emit_progress(
            app,
            &request.job_id,
            "documents",
            total,
            index + 1,
            request.inputs.get(index + 1).cloned(),
            "running",
        );
    }
    emit_progress(
        app,
        &request.job_id,
        "documents",
        total,
        total,
        None,
        if was_cancelled {
            "cancelled"
        } else {
            "finished"
        },
    );
    Ok(JobOutcome {
        job_id: request.job_id,
        outputs,
        errors,
        cancelled: was_cancelled,
        elapsed_ms: started.elapsed().as_millis(),
    })
}

fn convert_one(
    input: &str,
    request: &ConvertDocumentsRequest,
    token: &AtomicBool,
) -> Result<Vec<OutputFile>, String> {
    let source = crate::files::validate_input_file(input)?;
    let size = fs::metadata(&source).map(|m| m.len()).unwrap_or(0);
    if size > MAX_INPUT_BYTES {
        return Err(format!(
            "{} is larger than 256 MB, beyond Reformat's safe working limit.",
            display_name(input)
        ));
    }
    let dir = prepare_output_dir(&source, request.output_dir.as_deref())?;
    let stem = sanitize_stem(
        &source
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        "document",
    );
    let ext = extension(input);
    if DOCUMENT_INPUTS.contains(&ext.as_str()) {
        let bytes = convert_document(input, &ext, &request.document_format)?;
        let target = unique_output_path(&dir, &stem, &request.document_format);
        Ok(vec![publish(&target, input, &bytes, token)?])
    } else if SHEET_INPUTS.contains(&ext.as_str()) {
        let sheets = read_sheets(input, &ext, &stem)?;
        write_sheets(&sheets, &request.sheet_format, &dir, &stem, input, token)
    } else {
        Err(format!(
            "{} isn't a document or spreadsheet Reformat can convert.",
            display_name(input)
        ))
    }
}

fn publish(
    target: &Path,
    source: &str,
    bytes: &[u8],
    token: &AtomicBool,
) -> Result<OutputFile, String> {
    let written = crate::pdf::write_bytes_atomically(target, bytes, token)?;
    Ok(OutputFile {
        path: target.to_string_lossy().into_owned(),
        name: display_name(&target.to_string_lossy()),
        source_path: source.to_string(),
        bytes: written,
        width: None,
        height: None,
        pages: None,
    })
}

// ---- Documents -------------------------------------------------------------

fn convert_document(input: &str, ext: &str, format: &str) -> Result<Vec<u8>, String> {
    let work =
        tempfile::tempdir().map_err(|e| format!("Couldn't create a temporary folder: {e}"))?;
    let produced = if format == "pdf" {
        // textutil can't write PDF: go through RTFD (keeps images) and let AppKit paginate it.
        let rtfd = work.path().join("document.rtfd");
        textutil(input, ext, "rtfd", &rtfd)?;
        let pdf = work.path().join("document.pdf");
        let mut command = Command::new(crate::video::helper_path()?);
        command
            .args(["--mode", "doc-pdf", "--input"])
            .arg(&rtfd)
            .arg("--output")
            .arg(&pdf);
        let output = crate::video::run_probe_helper(&mut command)?;
        if !output.status.success() || !pdf.is_file() {
            return Err(format!(
                "{} couldn't be laid out as a PDF.",
                display_name(input)
            ));
        }
        pdf
    } else {
        let out = work.path().join(format!("document.{format}"));
        textutil(input, ext, format, &out)?;
        out
    };
    fs::read(&produced).map_err(|e| format!("Couldn't read the converted document: {e}"))
}

/// textutil falls back to reading unknown bytes as plain text, which would turn a
/// damaged Word file into a page of garbage. Office files must start like one
/// (ZIP for DOCX/ODT, OLE for DOC, `{\rtf` for RTF); any of them is accepted, so
/// a misnamed file still converts.
fn looks_like_rich_document(input: &str) -> bool {
    let mut head = [0u8; 5];
    let read = fs::File::open(input)
        .and_then(|mut file| std::io::Read::read(&mut file, &mut head))
        .unwrap_or(0);
    let head = &head[..read];
    head.starts_with(b"PK\x03\x04")
        || head.starts_with(b"\xD0\xCF\x11\xE0")
        || head.starts_with(b"{\\rtf")
}

fn textutil(input: &str, ext: &str, format: &str, output: &Path) -> Result<(), String> {
    if matches!(ext, "docx" | "doc" | "odt" | "rtf") && !looks_like_rich_document(input) {
        return Err(format!(
            "{} isn't a valid {} file. It may be damaged.",
            display_name(input),
            ext.to_ascii_uppercase()
        ));
    }
    let mut command = Command::new("/usr/bin/textutil");
    // Never fetch images or styles an HTML file points at: Reformat stays offline.
    command.arg("-noload");
    let is_utf8 = || fs::read(input).is_ok_and(|bytes| std::str::from_utf8(&bytes).is_ok());
    if matches!(ext, "html" | "htm" | "txt") && is_utf8() {
        // Without this, HTML that doesn't declare a charset is read as Latin-1.
        command.args(["-inputencoding", "UTF-8"]);
    }
    command.args(["-convert", format]);
    if matches!(format, "txt" | "html") {
        command.args(["-encoding", "UTF-8"]);
    }
    command.arg("-output").arg(output).arg(input);
    let result = crate::video::run_probe_helper(&mut command)?;
    if !result.status.success() || !output.exists() {
        return Err(format!(
            "{} couldn't be converted. It may be damaged or password-protected.",
            display_name(input)
        ));
    }
    Ok(())
}

// ---- Spreadsheets: reading ------------------------------------------------------

fn read_sheets(input: &str, ext: &str, stem: &str) -> Result<Vec<Sheet>, String> {
    let single = |rows: Rows| {
        vec![Sheet {
            name: stem.to_string(),
            rows,
        }]
    };
    let sheets = match ext {
        "csv" | "tsv" => {
            let text = decode_text(
                &fs::read(input)
                    .map_err(|e| format!("Couldn't read {}: {e}", display_name(input)))?,
            );
            let delimiter = if ext == "tsv" {
                '\t'
            } else {
                sniff_delimiter(&text)
            };
            single(parse_delimited(&text, delimiter))
        }
        "json" => {
            let text = decode_text(
                &fs::read(input)
                    .map_err(|e| format!("Couldn't read {}: {e}", display_name(input)))?,
            );
            single(json_rows(&text)?)
        }
        _ => read_workbook(input)?,
    };
    if sheets.iter().all(|sheet| sheet.rows.is_empty()) {
        return Err(format!("{} is empty.", display_name(input)));
    }
    Ok(sheets)
}

/// Text exported by spreadsheet apps may be UTF-8 (with or without a BOM),
/// UTF-16 ("Unicode text") or Windows-1252.
fn decode_text(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], little: bool| {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| {
                if little {
                    u16::from_le_bytes(pair)
                } else {
                    u16::from_be_bytes(pair)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(b"\xFF\xFE") {
        return utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(b"\xFE\xFF") {
        return utf16(rest, false);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
    }
}

/// Pick `,`, `;` or tab by what the first line uses most outside quotes.
fn sniff_delimiter(text: &str) -> char {
    let mut counts = [(',', 0usize), (';', 0), ('\t', 0)];
    let mut quoted = false;
    for ch in text.chars() {
        if ch == '"' {
            quoted = !quoted;
        } else if !quoted && (ch == '\n' || ch == '\r') {
            break;
        } else if !quoted {
            for (delimiter, count) in counts.iter_mut() {
                if ch == *delimiter {
                    *count += 1;
                }
            }
        }
    }
    // On a tie the earlier entry wins, so plain CSV stays comma-separated.
    let (mut best, mut most) = (',', 0);
    for (delimiter, count) in counts {
        if count > most {
            (best, most) = (delimiter, count);
        }
    }
    best
}

/// RFC 4180: quoted fields may hold delimiters, doubled quotes and line breaks.
fn parse_delimited(text: &str, delimiter: char) -> Rows {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(ch);
            }
        } else if ch == '"' && field.is_empty() {
            quoted = true;
        } else if ch == delimiter {
            row.push(std::mem::take(&mut field));
        } else if ch == '\n' || ch == '\r' {
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(ch);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// An array of objects (keys become the header row) or an array of arrays.
fn json_rows(text: &str) -> Result<Rows, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| format!("This JSON couldn't be read: {e}"))?;
    let items = value.as_array().ok_or_else(|| {
        "To become a spreadsheet, a JSON file must hold a list of rows.".to_string()
    })?;
    let cell = |value: Option<&Value>| match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    };
    if items.iter().all(Value::is_object) {
        let mut header: Vec<String> = Vec::new();
        for item in items.iter().filter_map(Value::as_object) {
            for key in item.keys() {
                if !header.contains(key) {
                    header.push(key.clone());
                }
            }
        }
        let mut rows = vec![header.clone()];
        for item in items.iter().filter_map(Value::as_object) {
            rows.push(header.iter().map(|key| cell(item.get(key))).collect());
        }
        Ok(rows)
    } else if items.iter().all(Value::is_array) {
        Ok(items
            .iter()
            .filter_map(Value::as_array)
            .map(|row| row.iter().map(|value| cell(Some(value))).collect())
            .collect())
    } else {
        Err(
            "To become a spreadsheet, a JSON list must hold only objects or only lists."
                .to_string(),
        )
    }
}

fn read_workbook(input: &str) -> Result<Vec<Sheet>, String> {
    let mut workbook = open_workbook_auto(input).map_err(|e| {
        format!(
            "{} couldn't be opened as a spreadsheet. It may be damaged or password-protected. ({e})",
            display_name(input)
        )
    })?;
    let mut sheets = Vec::new();
    for name in workbook.sheet_names() {
        let range = workbook
            .worksheet_range(&name)
            .map_err(|e| format!("The sheet “{name}” couldn't be read: {e}"))?;
        // Keep cells where they were: a table starting at C3 still starts at C3.
        let (top, left) = range.start().unwrap_or((0, 0));
        let mut rows: Rows = vec![Vec::new(); top as usize];
        rows.extend(range.rows().map(|row| {
            let mut cells = vec![String::new(); left as usize];
            cells.extend(row.iter().map(cell_text));
            cells
        }));
        if range.is_empty() {
            rows.clear();
        }
        sheets.push(Sheet { name, rows });
    }
    Ok(sheets)
}

fn number_text(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        value.to_string()
    }
}

fn cell_text(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(text) | Data::DateTimeIso(text) | Data::DurationIso(text) => text.clone(),
        Data::Int(value) => value.to_string(),
        Data::Float(value) => number_text(*value),
        Data::Bool(value) => if *value { "TRUE" } else { "FALSE" }.to_string(),
        Data::Error(error) => error.to_string(),
        Data::DateTime(date) => match date.as_datetime() {
            Some(moment) if !date.is_duration() => {
                let pattern = if date.as_f64() < 1.0 {
                    "%H:%M:%S" // a time of day with no date
                } else if moment.time() == chrono::NaiveTime::MIN {
                    "%Y-%m-%d"
                } else {
                    "%Y-%m-%d %H:%M:%S"
                };
                moment.format(pattern).to_string()
            }
            _ => number_text(date.as_f64()),
        },
    }
}

// ---- Spreadsheets: writing ------------------------------------------------------

fn write_sheets(
    sheets: &[Sheet],
    format: &str,
    dir: &Path,
    stem: &str,
    source: &str,
    token: &AtomicBool,
) -> Result<Vec<OutputFile>, String> {
    if format == "xlsx" {
        let bytes = xlsx_bytes(sheets)?;
        let target = unique_output_path(dir, stem, "xlsx");
        return Ok(vec![publish(&target, source, &bytes, token)?]);
    }
    // CSV, TSV and JSON hold one table, so a workbook becomes one file per sheet.
    let filled: Vec<&Sheet> = sheets
        .iter()
        .filter(|sheet| !sheet.rows.is_empty())
        .collect();
    let mut outputs = Vec::new();
    for sheet in &filled {
        let name = if filled.len() == 1 {
            stem.to_string()
        } else {
            sanitize_stem(&format!("{stem}-{}", sheet.name), stem)
        };
        let text = match format {
            "csv" => write_delimited(&sheet.rows, ','),
            "tsv" => write_delimited(&sheet.rows, '\t'),
            _ => json_text(&sheet.rows)?,
        };
        let target = unique_output_path(dir, &name, format);
        outputs.push(publish(&target, source, text.as_bytes(), token)?);
    }
    Ok(outputs)
}

fn write_delimited(rows: &Rows, delimiter: char) -> String {
    let mut out = String::new();
    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            if index > 0 {
                out.push(delimiter);
            }
            let needs_quotes = cell.contains([delimiter, '"', '\n', '\r'])
                || cell.starts_with(' ')
                || cell.ends_with(' ');
            if needs_quotes {
                out.push('"');
                out.push_str(&cell.replace('"', "\"\""));
                out.push('"');
            } else {
                out.push_str(cell);
            }
        }
        out.push('\n');
    }
    out
}

/// A value that reads as a plain number. Leading zeros, a `+`, padding or more
/// than 15 characters (IDs, phone numbers, ZIP codes) stay text.
fn as_number(text: &str) -> Option<f64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || text.len() > 15 || text.trim() != text || digits.starts_with('+') {
        return None;
    }
    if digits.len() > 1 && digits.starts_with('0') && !digits[1..].starts_with('.') {
        return None;
    }
    if !digits
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '-' | '+'))
    {
        return None;
    }
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

/// The first row becomes the keys when it looks like a header; otherwise each
/// row stays a list.
fn json_text(rows: &Rows) -> Result<String, String> {
    let value = |cell: &String| match as_number(cell) {
        Some(number) if number.fract() == 0.0 && number.abs() < 9e15 => Value::from(number as i64),
        Some(number) => Value::from(number),
        None => Value::from(cell.as_str()),
    };
    let header = rows.first().filter(|first| {
        let mut seen = std::collections::HashSet::new();
        rows.len() > 1
            && first
                .iter()
                .all(|key| !key.trim().is_empty() && as_number(key).is_none() && seen.insert(key))
    });
    let items: Vec<Value> = match header {
        Some(keys) => rows[1..]
            .iter()
            .map(|row| {
                let mut object = Map::new();
                for (index, key) in keys.iter().enumerate() {
                    let cell = row.get(index).cloned().unwrap_or_default();
                    object.insert(key.clone(), value(&cell));
                }
                Value::Object(object)
            })
            .collect(),
        None => rows
            .iter()
            .map(|row| Value::Array(row.iter().map(value).collect()))
            .collect(),
    };
    serde_json::to_string_pretty(&Value::Array(items))
        .map(|mut text| {
            text.push('\n');
            text
        })
        .map_err(|e| format!("Couldn't write the JSON: {e}"))
}

fn column_name(mut index: usize) -> String {
    let mut name = Vec::new();
    loop {
        name.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_default()
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Other control characters are not allowed in XML at all.
            '\t' | '\n' | '\r' => out.push(ch),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Excel sheet names: at most 31 characters, none of `[]:*?/\`, unique.
fn sheet_names(sheets: &[Sheet]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (index, sheet) in sheets.iter().enumerate() {
        let cleaned: String = sheet
            .name
            .chars()
            .filter(|c| !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') && !c.is_control())
            .take(31)
            .collect();
        let mut name = if cleaned.trim().is_empty() {
            format!("Sheet{}", index + 1)
        } else {
            cleaned.trim().to_string()
        };
        let base: String = name.chars().take(27).collect();
        let mut counter = 2;
        while names.iter().any(|taken| taken.eq_ignore_ascii_case(&name)) {
            name = format!("{base} ({counter})");
            counter += 1;
        }
        names.push(name);
    }
    names
}

fn sheet_xml(rows: &Rows) -> Result<String, String> {
    if rows.len() > EXCEL_MAX_ROWS {
        return Err("This table has more rows than Excel allows (1,048,576).".to_string());
    }
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for (row_index, row) in rows.iter().enumerate() {
        if row.len() > EXCEL_MAX_COLUMNS {
            return Err("This table has more columns than Excel allows (16,384).".to_string());
        }
        let line = row_index + 1;
        let _ = write!(xml, r#"<row r="{line}">"#);
        for (column, cell) in row.iter().enumerate() {
            if cell.is_empty() {
                continue;
            }
            let reference = format!("{}{line}", column_name(column));
            // shortcut: dates and times are written as text; add a styles part to keep them as Excel dates.
            match as_number(cell) {
                Some(number) => {
                    let _ = write!(xml, r#"<c r="{reference}"><v>{number}</v></c>"#);
                }
                None => {
                    if cell.chars().count() > EXCEL_MAX_CELL_CHARS {
                        return Err(format!(
                            "Cell {reference} is longer than Excel's 32,767-character limit."
                        ));
                    }
                    let _ = write!(
                        xml,
                        r#"<c r="{reference}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
                        xml_escape(cell)
                    );
                }
            }
        }
        xml.push_str("</row>");
    }
    xml.push_str("</sheetData></worksheet>");
    Ok(xml)
}

fn xlsx_bytes(sheets: &[Sheet]) -> Result<Vec<u8>, String> {
    let names = sheet_names(sheets);
    let mut overrides = String::new();
    let mut entries = String::new();
    let mut relationships = String::new();
    for index in 1..=sheets.len() {
        let _ = write!(
            overrides,
            r#"<Override PartName="/xl/worksheets/sheet{index}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        );
        let _ = write!(
            entries,
            r#"<sheet name="{}" sheetId="{index}" r:id="rId{index}"/>"#,
            xml_escape(&names[index - 1])
        );
        let _ = write!(
            relationships,
            r#"<Relationship Id="rId{index}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{index}.xml"/>"#
        );
    }
    let parts = [
        (
            "[Content_Types].xml".to_string(),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>{overrides}</Types>"#
            ),
        ),
        (
            "_rels/.rels".to_string(),
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_string(),
        ),
        (
            "xl/workbook.xml".to_string(),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>{entries}</sheets></workbook>"#
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels".to_string(),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relationships}</Relationships>"#
            ),
        ),
    ];
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut add = |name: &str, body: &str| -> Result<(), String> {
        zip.start_file(name, options)
            .and_then(|_| zip.write_all(body.as_bytes()).map_err(Into::into))
            .map_err(|e| format!("Couldn't build the XLSX file: {e}"))
    };
    for (name, body) in &parts {
        add(name, body)?;
    }
    for (index, sheet) in sheets.iter().enumerate() {
        add(
            &format!("xl/worksheets/sheet{}.xml", index + 1),
            &sheet_xml(&sheet.rows)?,
        )?;
    }
    zip.finish()
        .map(Cursor::into_inner)
        .map_err(|e| format!("Couldn't finish the XLSX file: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tempfile::tempdir;

    fn convert(inputs: &[&Path], document: &str, sheet: &str) -> JobOutcome {
        run_convert_documents(
            None,
            Arc::new(AtomicBool::new(false)),
            ConvertDocumentsRequest {
                job_id: "docs-test".into(),
                inputs: inputs
                    .iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect(),
                output_dir: None,
                document_format: document.into(),
                sheet_format: sheet.into(),
            },
        )
        .unwrap()
    }

    #[test]
    fn csv_parsing_handles_quotes_breaks_and_delimiters() {
        let rows = parse_delimited(
            "name,note\r\n\"Doe, Jane\",\"said \"\"hi\"\"\nthere\"\n,\n",
            ',',
        );
        assert_eq!(
            rows,
            vec![
                vec!["name", "note"],
                vec!["Doe, Jane", "said \"hi\"\nthere"],
                vec!["", ""],
            ]
        );
        assert_eq!(sniff_delimiter("a;b;\"c,d\"\n1;2;3"), ';');
        assert_eq!(sniff_delimiter("single"), ',');
        assert_eq!(
            write_delimited(&rows, ','),
            "name,note\n\"Doe, Jane\",\"said \"\"hi\"\"\nthere\"\n,\n"
        );
        assert_eq!(decode_text(b"\xEF\xBB\xBFa"), "a");
        assert_eq!(decode_text(b"caf\xE9"), "café");
        assert_eq!(decode_text(b"\xFF\xFEh\0i\0"), "hi");
    }

    #[test]
    fn numbers_keep_ids_as_text() {
        assert_eq!(as_number("42"), Some(42.0));
        assert_eq!(as_number("-3.5"), Some(-3.5));
        assert_eq!(as_number("0.25"), Some(0.25));
        for text in [
            "007",
            "+44",
            " 5",
            "1234567890123456",
            "inf",
            "NaN",
            "1-2",
            "",
        ] {
            assert_eq!(as_number(text), None, "{text}");
        }
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(16_383), "XFD");
    }

    #[test]
    fn spreadsheets_round_trip_between_formats() {
        let dir = tempdir().unwrap();
        let csv = dir.path().join("people.csv");
        fs::write(&csv, "name;age;zip\nAda;36;02139\n\"Lin; Jr\";7;10001\n").unwrap();

        let xlsx = convert(&[&csv], "pdf", "xlsx");
        assert!(xlsx.errors.is_empty(), "{:?}", xlsx.errors);
        let mut book = open_workbook_auto(&xlsx.outputs[0].path).unwrap();
        let range = book.worksheet_range("people").unwrap();
        assert_eq!(range.get_value((1, 0)), Some(&Data::String("Ada".into())));
        assert_eq!(range.get_value((1, 1)), Some(&Data::Float(36.0)));
        assert_eq!(range.get_value((1, 2)), Some(&Data::String("02139".into())));

        let back = convert(&[Path::new(&xlsx.outputs[0].path)], "pdf", "csv");
        let text = fs::read_to_string(&back.outputs[0].path).unwrap();
        assert_eq!(text, "name,age,zip\nAda,36,02139\nLin; Jr,7,10001\n");

        let json = convert(&[&csv], "pdf", "json");
        let parsed: Value =
            serde_json::from_str(&fs::read_to_string(&json.outputs[0].path).unwrap()).unwrap();
        assert_eq!(parsed[0]["name"], "Ada");
        assert_eq!(parsed[0]["age"], 36);
        assert_eq!(parsed[0]["zip"], "02139");

        let tsv = convert(&[Path::new(&json.outputs[0].path)], "pdf", "tsv");
        let text = fs::read_to_string(&tsv.outputs[0].path).unwrap();
        assert_eq!(text, "name\tage\tzip\nAda\t36\t02139\nLin; Jr\t7\t10001\n");
    }

    #[test]
    fn workbook_dates_offsets_and_sheets_survive() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("book.xlsx");
        let mut zip = ZipWriter::new(fs::File::create(&path).unwrap());
        let options = SimpleFileOptions::default();
        let ns = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main""#;
        let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let parts = [
            ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#.to_string()),
            ("_rels/.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{rel}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#)),
            ("xl/workbook.xml", format!(r#"<workbook {ns} xmlns:r="{rel}"><sheets><sheet name="Q1: plan" sheetId="1" r:id="rId1"/><sheet name="Blank" sheetId="2" r:id="rId2"/></sheets></workbook>"#)),
            ("xl/_rels/workbook.xml.rels", format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{rel}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{rel}/worksheet" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Type="{rel}/styles" Target="styles.xml"/></Relationships>"#)),
            ("xl/styles.xml", format!(r#"<styleSheet {ns}><cellXfs count="4"><xf numFmtId="0"/><xf numFmtId="14" applyNumberFormat="1"/><xf numFmtId="22" applyNumberFormat="1"/><xf numFmtId="21" applyNumberFormat="1"/></cellXfs></styleSheet>"#)),
            ("xl/worksheets/sheet1.xml", format!(r#"<worksheet {ns}><sheetData><row r="2"><c r="B2" t="inlineStr"><is><t>Day</t></is></c><c r="C2" t="inlineStr"><is><t>At</t></is></c><c r="D2" t="inlineStr"><is><t>Time</t></is></c></row><row r="3"><c r="B3" s="1"><v>45000</v></c><c r="C3" s="2"><v>45000.5</v></c><c r="D3" s="3"><v>0.25</v></c></row></sheetData></worksheet>"#)),
            ("xl/worksheets/sheet2.xml", format!(r#"<worksheet {ns}><sheetData/></worksheet>"#)),
        ];
        for (name, body) in parts {
            zip.start_file(name, options).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();

        // The empty sheet is skipped, so one CSV comes out under the book's name.
        let csv = convert(&[&path], "pdf", "csv");
        assert!(csv.errors.is_empty(), "{:?}", csv.errors);
        assert_eq!(csv.outputs.len(), 1);
        let text = fs::read_to_string(&csv.outputs[0].path).unwrap();
        assert_eq!(
            text,
            "\n,Day,At,Time\n,2023-03-15,2023-03-15 12:00:00,06:00:00\n"
        );

        // Both sheets stay in an XLSX, under names Excel accepts.
        let xlsx = convert(&[&path], "pdf", "xlsx");
        let book = open_workbook_auto(&xlsx.outputs[0].path).unwrap();
        assert_eq!(book.sheet_names(), vec!["Q1 plan", "Blank"]);
    }

    #[test]
    fn documents_convert_through_textutil_and_appkit() {
        let dir = tempdir().unwrap();
        let html = dir.path().join("notes.html");
        fs::write(&html, "<h1>Plan</h1><p>caf\u{e9} \u{2713} <b>bold</b></p>").unwrap();
        for format in ["docx", "odt", "rtf", "txt", "pdf"] {
            let outcome = convert(&[&html], format, "csv");
            assert!(outcome.errors.is_empty(), "{format}: {:?}", outcome.errors);
            assert!(outcome.outputs[0].name.ends_with(&format!(".{format}")));
            assert!(outcome.outputs[0].bytes > 0);
        }
        let text = fs::read_to_string(dir.path().join("notes.txt")).unwrap();
        assert!(text.contains("café ✓ bold"), "{text}");
        let pdf = fs::read(dir.path().join("notes.pdf")).unwrap();
        assert!(pdf.starts_with(b"%PDF"));

        let junk = dir.path().join("broken.docx");
        fs::write(&junk, b"not a document").unwrap();
        let outcome = convert(&[&junk], "pdf", "csv");
        assert!(outcome.outputs.is_empty());
        assert_eq!(outcome.errors.len(), 1);
    }
}
