//! PdfCmd Rust implementation.
//!
//! This file intentionally keeps the full CLI pipeline in one place:
//! argument parsing, merge/compress execution, stream deduplication, and tests.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{CommandFactory, Parser};
use lopdf::{Document, Object, ObjectId};
use thiserror::Error;

#[derive(Parser, Debug)]
#[command(
    name = "PdfCmd",
    about = "A CLI tool to merge PDFs and compress PDF files"
)]
struct Cli {
    /// Output file path.
    ///
    /// Required for merge mode and optional for single-file compression mode.
    #[arg(short = 'o', long = "outputfile")]
    output_file: Option<PathBuf>,
    /// Input files to merge.
    ///
    /// At least two files are required when this mode is selected.
    #[arg(short = 'm', long = "merge", num_args = 1..)]
    merge: Vec<PathBuf>,
    /// Single-file compression input.
    ///
    /// This mode is active when `--file` is provided (with `--compress`).
    #[arg(short = 'f', long = "file")]
    file: Option<PathBuf>,
    /// Optional page ranges in `start end` pairs, one pair per merged file.
    ///
    /// Example for 2 files: `-r 0 2 1 3`.
    #[arg(short = 'r', long = "ranges", num_args = 1..)]
    ranges: Vec<u32>,
    /// Enable compression pass.
    ///
    /// In merge mode, compression is applied after the merged PDF is written.
    /// In single-file mode, compression is the primary action.
    #[arg(short = 'c', long = "compress", default_value_t = false)]
    compress: bool,
}

#[derive(Debug, Clone)]
struct PdfMergeRange {
    path: PathBuf,
    merge_start: Option<u32>,
    merge_end: Option<u32>,
}

#[derive(Debug, Error)]
enum AppError {
    /// Merge mode requires an output path.
    #[error("Need to specify an output file")]
    MissingOutputFile,
    /// Merge mode requires at least two inputs.
    #[error("Need to select at least two files to merge")]
    NotEnoughMergeFiles,
    /// Single-file mode only makes sense with compression enabled.
    #[error("Use --compress with --file to compress a single PDF")]
    MissingCompressFlagForSingleFile,
    /// Range argument count must be exactly `2 * merge_files`.
    #[error("Did not specify all ranges to merge")]
    InvalidRangeCount,
    /// Input path does not exist.
    #[error("Incorrect path to input file '{0}'")]
    MissingInputFile(String),
    /// Range start must be strictly lower than range end.
    #[error("Specified a wrong merge range for path {path}: {start} >= {end}")]
    MergeRangeError { path: String, start: u32, end: u32 },
    /// Error from lopdf parsing/writing/manipulation.
    #[error("Failed to process pdf: {0}")]
    Lopdf(#[from] lopdf::Error),
    /// General filesystem error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Expected structural roots were not found while assembling merged output.
    #[error("Invalid PDF structure: {0}")]
    InvalidPdfStructure(&'static str),
}

/// Program entrypoint.
///
/// Converts `Result`-based execution into shell exit codes:
/// - `0` on success
/// - `1` on any handled application error
fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::from(1)
        }
    }
}

/// Dispatches CLI behavior between:
/// 1) merge mode (`--merge`)
/// 2) single-file compression mode (`--file --compress`)
/// 3) help output (no mode selected)
fn run(cli: Cli) -> Result<(), AppError> {
    if !cli.merge.is_empty() {
        let output_file = cli.output_file.ok_or(AppError::MissingOutputFile)?;
        if cli.merge.len() <= 1 {
            return Err(AppError::NotEnoughMergeFiles);
        }

        // Build normalized merge instructions from files and ranges.
        let merge_ranges = parse_merge_ranges(&cli.merge, &cli.ranges)?;
        merge_pdf(&merge_ranges, &output_file)?;
        if cli.compress {
            // Keep user-facing feedback explicit with exact byte deltas.
            let (before, after) = compress_pdf(&output_file, None)?;
            println!("{}", format_compression_summary(before, after));
        }
        return Ok(());
    }

    if let Some(file) = cli.file {
        if !cli.compress {
            return Err(AppError::MissingCompressFlagForSingleFile);
        }
        let (before, after) = compress_pdf(&file, cli.output_file.as_deref())?;
        println!("{}", format_compression_summary(before, after));
        return Ok(());
    }

    println!("{}", Cli::command().render_long_help());
    Ok(())
}

/// Converts CLI merge inputs into structured per-file merge ranges.
///
/// If no ranges are provided, each file is taken entirely.
fn parse_merge_ranges(files: &[PathBuf], ranges: &[u32]) -> Result<Vec<PdfMergeRange>, AppError> {
    if ranges.is_empty() {
        return Ok(files
            .iter()
            .cloned()
            .map(|path| PdfMergeRange {
                path,
                merge_start: None,
                merge_end: None,
            })
            .collect());
    }

    if ranges.len() != 2 * files.len() {
        return Err(AppError::InvalidRangeCount);
    }

    let mut out = Vec::with_capacity(files.len());
    for (idx, file_path) in files.iter().enumerate() {
        let start = ranges[2 * idx];
        let end = ranges[2 * idx + 1];
        out.push(PdfMergeRange {
            path: file_path.clone(),
            merge_start: Some(start),
            merge_end: Some(end),
        });
    }
    Ok(out)
}

/// Merges input PDFs using selected page ranges and writes a new output PDF.
///
/// Implementation strategy:
/// - load each source doc
/// - renumber object IDs to avoid collisions
/// - collect selected page objects + all supporting objects
/// - rebuild merged Catalog/Pages roots
/// - deduplicate stream content and finalize
fn merge_pdf(merge_ranges: &[PdfMergeRange], output_path: &Path) -> Result<(), AppError> {
    let mut max_id = 1;
    let mut documents_pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut document = Document::with_version("1.5");

    for merge_range in merge_ranges {
        if !merge_range.path.exists() {
            return Err(AppError::MissingInputFile(
                merge_range.path.display().to_string(),
            ));
        }

        let mut source_doc = Document::load(&merge_range.path)?;
        // Ensure object ids from different PDFs do not overlap.
        source_doc.renumber_objects_with(max_id);
        max_id = source_doc.max_id + 1;

        let selected_page_numbers = select_pages(&source_doc, merge_range)?;
        let pages = source_doc.get_pages();
        for page_number in selected_page_numbers {
            if let Some(object_id) = pages.get(&page_number) {
                documents_pages.insert(*object_id, source_doc.get_object(*object_id)?.to_owned());
            }
        }
        // Keep the full object graph so selected pages retain references.
        documents_objects.extend(source_doc.objects);
    }

    // Keep one Catalog root and one Pages root while folding all objects together.
    let mut catalog_object: Option<(ObjectId, Object)> = None;
    let mut pages_object: Option<(ObjectId, Object)> = None;
    for (object_id, object) in documents_objects {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => {
                catalog_object = Some((
                    if let Some((id, _)) = catalog_object {
                        id
                    } else {
                        object_id
                    },
                    object,
                ));
            }
            b"Pages" => {
                if let Ok(dictionary) = object.as_dict() {
                    let mut dictionary = dictionary.clone();
                    if let Some((_, ref prev_object)) = pages_object {
                        if let Ok(prev_dictionary) = prev_object.as_dict() {
                            dictionary.extend(prev_dictionary);
                        }
                    }
                    pages_object = Some((
                        if let Some((id, _)) = pages_object {
                            id
                        } else {
                            object_id
                        },
                        Object::Dictionary(dictionary),
                    ));
                }
            }
            b"Page" | b"Outlines" | b"Outline" => {}
            _ => {
                document.objects.insert(object_id, object);
            }
        }
    }

    let (pages_id, pages_root_object) =
        pages_object.ok_or(AppError::InvalidPdfStructure("Pages root not found"))?;
    let (catalog_id, catalog_root_object) =
        catalog_object.ok_or(AppError::InvalidPdfStructure("Catalog root not found"))?;

    // Re-parent all collected Page objects under the merged Pages root.
    for (object_id, object) in &documents_pages {
        if let Ok(dictionary) = object.as_dict() {
            let mut dictionary = dictionary.clone();
            dictionary.set("Parent", pages_id);
            document
                .objects
                .insert(*object_id, Object::Dictionary(dictionary));
        }
    }

    if let Ok(dictionary) = pages_root_object.as_dict() {
        let mut dictionary = dictionary.clone();
        dictionary.set("Count", documents_pages.len() as u32);
        // Kids is the ordered page reference list of the merged document.
        dictionary.set(
            "Kids",
            documents_pages
                .keys()
                .copied()
                .map(Object::Reference)
                .collect::<Vec<_>>(),
        );
        document
            .objects
            .insert(pages_id, Object::Dictionary(dictionary));
    }

    if let Ok(dictionary) = catalog_root_object.as_dict() {
        let mut dictionary = dictionary.clone();
        dictionary.set("Pages", pages_id);
        // Outlines are not rebuilt yet in this implementation.
        dictionary.remove(b"Outlines");
        document
            .objects
            .insert(catalog_id, Object::Dictionary(dictionary));
    }

    document.trailer.set("Root", catalog_id);
    // Reuse identical stream objects before final compression/write.
    deduplicate_stream_objects(&mut document);
    document.max_id = document.objects.len() as u32;
    document.renumber_objects();
    document.adjust_zero_pages();
    document.compress();
    document.save(output_path)?;
    Ok(())
}

/// Computes selected page numbers for a source document and one merge instruction.
///
/// Ranges are half-open: `[start, end)`.
fn select_pages(doc: &Document, merge_range: &PdfMergeRange) -> Result<Vec<u32>, AppError> {
    let page_numbers: Vec<u32> = doc.get_pages().keys().copied().collect();
    if merge_range.merge_start.is_none() || merge_range.merge_end.is_none() {
        return Ok(page_numbers);
    }

    let start = merge_range.merge_start.expect("range start checked");
    let end = merge_range.merge_end.expect("range end checked");
    if start >= end {
        return Err(AppError::MergeRangeError {
            path: merge_range.path.display().to_string(),
            start,
            end,
        });
    }

    Ok(page_numbers
        .into_iter()
        .skip(start as usize)
        .take((end - start) as usize)
        .collect())
}

/// Compresses a PDF and writes atomically to destination.
///
/// - If `output` is `None`, compresses in-place.
/// - Uses a sibling temp file and `rename` to avoid partial writes.
/// - Returns `(source_size, destination_size)` for user reporting.
fn compress_pdf(source: &Path, output: Option<&Path>) -> Result<(u64, u64), AppError> {
    if !source.exists() {
        return Err(AppError::MissingInputFile(source.display().to_string()));
    }

    let destination = output.unwrap_or(source);
    let temp_path = temp_path_for(destination)?;
    let source_size = fs::metadata(source)?.len();

    let mut doc = Document::load(source)?;
    doc.prune_objects();
    // Dedup + deflate gives significantly better results on repetitive PDFs.
    deduplicate_stream_objects(&mut doc);
    doc.renumber_objects();
    doc.compress();
    doc.save(&temp_path)?;

    fs::rename(&temp_path, destination)?;
    let destination_size = fs::metadata(destination)?.len();
    Ok((source_size, destination_size))
}

/// Builds a temporary output path in the same directory as destination.
///
/// Same-directory temp files keep `rename` atomic on standard filesystems.
fn temp_path_for(destination: &Path) -> Result<PathBuf, AppError> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(std::io::Error::other)?
        .as_millis();
    let filename = destination
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("pdfcmd_output");
    Ok(destination.with_file_name(format!(".{filename}.{millis}.tmp")))
}

/// Formats human-readable compression stats.
fn format_compression_summary(before: u64, after: u64) -> String {
    let delta = before as i128 - after as i128;
    let pct = if before == 0 {
        0.0
    } else {
        (delta as f64 / before as f64) * 100.0
    };
    let sign = if delta >= 0 { "-" } else { "+" };
    format!(
        "Compression result: {before} -> {after} bytes ({sign}{} bytes, {sign}{:.2}%)",
        delta.unsigned_abs(),
        pct.abs()
    )
}

/// Deduplicates identical stream objects and rewrites references.
///
/// This helps merged documents where the same content appears multiple times
/// (for example, merging the same PDF repeatedly).
fn deduplicate_stream_objects(document: &mut Document) {
    let mut canonical_by_key: HashMap<Vec<u8>, ObjectId> = HashMap::new();
    let mut replacement_map: HashMap<ObjectId, ObjectId> = HashMap::new();

    for (object_id, object) in &document.objects {
        if let Object::Stream(stream) = object {
            let key = stream_dedup_key(stream);
            if let Some(existing_id) = canonical_by_key.get(&key) {
                replacement_map.insert(*object_id, *existing_id);
            } else {
                canonical_by_key.insert(key, *object_id);
            }
        }
    }

    if replacement_map.is_empty() {
        return;
    }

    // Rewrite all references so duplicate stream object IDs point to canonical IDs.
    for object in document.objects.values_mut() {
        rewrite_object_references(object, &replacement_map);
    }

    // Remove no-longer-referenced duplicate stream objects.
    for duplicate_id in replacement_map.keys() {
        document.objects.remove(duplicate_id);
    }
}

/// Recursively rewrites indirect object references using the replacement map.
fn rewrite_object_references(object: &mut Object, replacement_map: &HashMap<ObjectId, ObjectId>) {
    match object {
        Object::Reference(object_id) => {
            if let Some(canonical_id) = replacement_map.get(object_id) {
                *object_id = *canonical_id;
            }
        }
        Object::Array(items) => {
            for item in items {
                rewrite_object_references(item, replacement_map);
            }
        }
        Object::Dictionary(dict) => {
            for (_, value) in dict.iter_mut() {
                rewrite_object_references(value, replacement_map);
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter_mut() {
                rewrite_object_references(value, replacement_map);
            }
        }
        _ => {}
    }
}

/// Builds a stable key for stream identity:
/// - normalized stream dictionary (excluding `Length`)
/// - raw stream bytes
fn stream_dedup_key(stream: &lopdf::Stream) -> Vec<u8> {
    let mut key = Vec::new();
    key.extend_from_slice(b"S|");
    serialize_dictionary(&stream.dict, true, &mut key);
    key.extend_from_slice(b"|C|");
    key.extend_from_slice(&stream.content);
    key
}

/// Deterministically serializes dictionary content for dedup key generation.
fn serialize_dictionary(dict: &lopdf::Dictionary, skip_length: bool, out: &mut Vec<u8>) {
    let mut entries: Vec<(&Vec<u8>, &Object)> = dict.iter().collect();
    entries.sort_by_key(|(key, _)| *key);

    out.extend_from_slice(b"<<");
    for (key, value) in entries {
        if skip_length && key.as_slice() == b"Length" {
            continue;
        }
        out.extend_from_slice(b"/");
        out.extend_from_slice(key);
        out.extend_from_slice(b"=");
        serialize_object(value, out);
        out.extend_from_slice(b";");
    }
    out.extend_from_slice(b">>");
}

/// Deterministically serializes object content for dedup key generation.
///
/// Notes:
/// - references are normalized to a generic marker (`R`)
/// - stream content is included verbatim
fn serialize_object(object: &Object, out: &mut Vec<u8>) {
    match object {
        Object::Null => out.extend_from_slice(b"null"),
        Object::Boolean(value) => {
            if *value {
                out.extend_from_slice(b"true");
            } else {
                out.extend_from_slice(b"false");
            }
        }
        Object::Integer(value) => out.extend_from_slice(value.to_string().as_bytes()),
        Object::Real(value) => out.extend_from_slice(value.to_string().as_bytes()),
        Object::Name(name) => {
            out.extend_from_slice(b"/");
            out.extend_from_slice(name);
        }
        Object::String(text, _) => {
            out.extend_from_slice(b"(");
            out.extend_from_slice(text);
            out.extend_from_slice(b")");
        }
        Object::Array(items) => {
            out.extend_from_slice(b"[");
            for item in items {
                serialize_object(item, out);
                out.extend_from_slice(b",");
            }
            out.extend_from_slice(b"]");
        }
        Object::Dictionary(dict) => serialize_dictionary(dict, false, out),
        Object::Stream(stream) => {
            serialize_dictionary(&stream.dict, true, out);
            out.extend_from_slice(b"|");
            out.extend_from_slice(&stream.content);
        }
        Object::Reference(_) => out.extend_from_slice(b"R"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::content::{Content, Operation};
    use lopdf::dictionary;
    use lopdf::{Dictionary, Stream};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Ensures empty ranges means full-file merge for every input.
    #[test]
    fn parse_merge_ranges_without_ranges_uses_full_file() {
        let files = vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")];
        let ranges = parse_merge_ranges(&files, &[]).expect("ranges should parse");
        assert_eq!(ranges.len(), 2);
        assert!(ranges
            .iter()
            .all(|r| r.merge_start.is_none() && r.merge_end.is_none()));
    }

    /// Ensures invalid range count is rejected early.
    #[test]
    fn parse_merge_ranges_with_invalid_count_fails() {
        let files = vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")];
        let result = parse_merge_ranges(&files, &[0, 2, 1]);
        assert!(matches!(result, Err(AppError::InvalidRangeCount)));
    }

    /// Ensures summary formatting includes byte and percentage deltas.
    #[test]
    fn compression_summary_reports_delta() {
        let summary = format_compression_summary(1000, 750);
        assert!(summary.contains("-250 bytes"));
        assert!(summary.contains("-25.00%"));
    }

    /// Ensures dedup pass rewrites duplicate stream references to one canonical stream.
    #[test]
    fn stream_deduplication_rewrites_duplicate_references() {
        let mut document = Document::with_version("1.5");
        let first_stream_id = document.add_object(Object::Stream(Stream::new(
            Dictionary::new(),
            b"duplicate-stream".to_vec(),
        )));
        let duplicate_stream_id = document.add_object(Object::Stream(Stream::new(
            Dictionary::new(),
            b"duplicate-stream".to_vec(),
        )));
        let container_id = document.add_object(Object::Array(vec![
            Object::Reference(first_stream_id),
            Object::Reference(duplicate_stream_id),
        ]));

        deduplicate_stream_objects(&mut document);

        assert!(document.objects.contains_key(&first_stream_id));
        assert!(!document.objects.contains_key(&duplicate_stream_id));

        let container = document
            .get_object(container_id)
            .expect("container object should exist");
        let refs = container.as_array().expect("container should be an array");
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].as_reference().expect("first ref"), first_stream_id);
        assert_eq!(refs[1].as_reference().expect("second ref"), first_stream_id);
    }

    /// Nominal range-merge test with real generated PDFs.
    ///
    /// first.pdf has 3 pages, second.pdf has 3 pages.
    /// Merge ranges select 2 pages from first and 1 page from second => 3 total.
    #[test]
    fn merge_pdf_with_nominal_ranges_merges_expected_pages() {
        let base = std::env::temp_dir().join(format!(
            "pdfcmd-range-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock should be monotonic")
                .as_nanos()
        ));
        fs::create_dir_all(&base).expect("temp dir should be created");

        let first_input = base.join("first.pdf");
        let second_input = base.join("second.pdf");
        let output = base.join("merged.pdf");

        create_test_pdf(&first_input, &["A1", "A2", "A3"]);
        create_test_pdf(&second_input, &["B1", "B2", "B3"]);

        let ranges = vec![
            PdfMergeRange {
                path: first_input.clone(),
                merge_start: Some(1),
                merge_end: Some(3),
            },
            PdfMergeRange {
                path: second_input.clone(),
                merge_start: Some(0),
                merge_end: Some(1),
            },
        ];

        merge_pdf(&ranges, &output).expect("range merge should succeed");

        let merged = Document::load(&output).expect("merged output should load");
        assert_eq!(merged.get_pages().len(), 3);

        let _ = fs::remove_file(first_input);
        let _ = fs::remove_file(second_input);
        let _ = fs::remove_file(output);
        let _ = fs::remove_dir(base);
    }

    /// Creates a tiny valid PDF fixture with one text label per page.
    ///
    /// This helper keeps tests hermetic and independent of repo fixture files.
    fn create_test_pdf(path: &Path, page_labels: &[&str]) {
        let mut document = Document::with_version("1.5");
        let pages_id = document.new_object_id();
        let font_id = document.add_object(lopdf::dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Courier",
        });
        let resources_id = document.add_object(lopdf::dictionary! {
            "Font" => lopdf::dictionary! {
                "F1" => font_id,
            },
        });

        let page_objects: Vec<Object> = page_labels
            .iter()
            .map(|label| {
                let content = Content {
                    operations: vec![
                        Operation::new("BT", vec![]),
                        Operation::new("Tf", vec!["F1".into(), 24.into()]),
                        Operation::new("Td", vec![50.into(), 750.into()]),
                        Operation::new("Tj", vec![Object::string_literal(*label)]),
                        Operation::new("ET", vec![]),
                    ],
                };
                let content_id = document.add_object(Stream::new(
                    lopdf::dictionary! {},
                    content.encode().expect("content should encode"),
                ));
                document
                    .add_object(lopdf::dictionary! {
                        "Type" => "Page",
                        "Parent" => pages_id,
                        "Contents" => content_id,
                    })
                    .into()
            })
            .collect();

        let pages_dict = lopdf::dictionary! {
            "Type" => "Pages",
            "Kids" => page_objects,
            "Count" => page_labels.len() as i64,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        };
        document
            .objects
            .insert(pages_id, Object::Dictionary(pages_dict));

        let catalog_id = document.add_object(lopdf::dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        document.trailer.set("Root", catalog_id);
        document.compress();
        document.save(path).expect("pdf fixture should save");
    }
}
