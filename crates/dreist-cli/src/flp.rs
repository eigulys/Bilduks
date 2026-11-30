//! `dreist-flp <file.flp|dir> [out_dir]`: extract the legacy instrument's
//! presets saved inside FL Studio projects as standalone `.geist` documents,
//! which the editor then opens directly.
//!
//! With a file, writes the presets to `out_dir` (default: beside the `.flp`).
//! With a directory, walks it recursively and writes each project's presets
//! beside its own `.flp`, skipping projects that do not use the instrument.
//!
//! FL Studio stores each plugin instance's state chunk in the `.flp`. The
//! legacy instrument's chunk is a plain XML project document (`<root
//! version="...">`); this tool lifts those documents out verbatim. Sample
//! references are left untouched (they resolve through the original content
//! paths or `DREIST_CONTENT` at load time).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dreist_formats::{Node, Project};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(target) = args.next() else {
        eprintln!("usage: dreist-flp <file.flp|dir> [out_dir]");
        return ExitCode::FAILURE;
    };
    let target = PathBuf::from(target);
    let out_arg = args.next().map(PathBuf::from);
    if target.is_dir() {
        return scan_dir(&target);
    }
    let out_dir = out_arg.unwrap_or_else(|| target.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(".")));
    match extract_to(&target, &out_dir) {
        Ok(0) => {
            eprintln!("{}: no legacy project documents found", target.display());
            ExitCode::FAILURE
        }
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}: {e}", target.display());
            ExitCode::FAILURE
        }
    }
}

/// Walk a folder recursively, extracting presets beside each `.flp` that uses
/// the instrument. Returns failure only if a read/write errored.
fn scan_dir(root: &Path) -> ExitCode {
    let mut flps = Vec::new();
    collect_flps(root, &mut flps);
    flps.sort();
    let (mut scanned, mut with_presets, mut written, mut errors) = (0, 0, 0, 0);
    for flp in &flps {
        scanned += 1;
        let out_dir = flp.parent().unwrap_or(root);
        match extract_to(flp, out_dir) {
            Ok(0) => {}
            Ok(n) => {
                with_presets += 1;
                written += n;
            }
            Err(e) => {
                eprintln!("{}: {e}", flp.display());
                errors += 1;
            }
        }
    }
    println!("scanned {scanned} .flp: {with_presets} with legacy presets, {written} .geist written");
    if errors > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

/// Collect `.flp` files (case-insensitive) under `dir`, without following
/// directory symlinks.
fn collect_flps(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        let path = entry.path();
        if ft.is_dir() {
            collect_flps(&path, out);
        } else if ft.is_file() && path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("flp")) {
            out.push(path);
        }
    }
}

/// Extract a single project's presets into `out_dir`; returns how many were
/// written (0 when the project does not use the instrument).
fn extract_to(flp: &Path, out_dir: &Path) -> Result<usize, std::io::Error> {
    let data = std::fs::read(flp)?;
    let docs = extract_documents(&data);
    if docs.is_empty() {
        return Ok(0);
    }
    std::fs::create_dir_all(out_dir)?;
    let stem = flp.file_stem().and_then(|s| s.to_str()).unwrap_or("project");
    let mut written = 0;
    for (i, doc) in docs.iter().enumerate() {
        let path = out_dir.join(format!("{stem}_geist_{i}.geist"));
        std::fs::write(&path, doc)?;
        let summary = Project::from_node(Node::parse(doc).expect("validated")).expect("validated");
        println!("{}: {} engines, {} audio files, tempo {:?}", path.display(), summary.engines.len(), summary.audio_files.len(), summary.tempo);
        written += 1;
    }
    Ok(written)
}

/// The legacy instrument's project documents embedded in a `.flp`: plain XML
/// `<root version="...">...</root>` blocks that parse as a project. The app's
/// own state uses `StateVersion` and escaped XML, so it is skipped.
fn extract_documents(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(rel) = find_sub(&data[pos..], b"<root") {
        let start = pos + rel;
        let Some(tag_end) = find_sub(&data[start..], b">").map(|r| start + r) else { break };
        let opening = &data[start..=tag_end];
        pos = tag_end + 1;
        if !contains_sub(opening, b"version=") || contains_sub(opening, b"StateVersion") {
            continue;
        }
        let Some(end) = find_sub(&data[pos..], b"</root>").map(|r| pos + r + b"</root>".len()) else { break };
        let block = &data[start..end];
        pos = end;
        let Ok(text) = std::str::from_utf8(block) else { continue };
        let Ok(node) = Node::parse(text) else { continue };
        if Project::from_node(node).is_ok() {
            out.push(text.to_owned());
        }
    }
    out
}

fn find_sub(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn contains_sub(haystack: &[u8], needle: &[u8]) -> bool {
    find_sub(haystack, needle).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str =
        r#"<root version="3000" CurrentEngine="1"><AudioFileManager name="FileManager" version="2" NumberOfSamples="0"></AudioFileManager><Engine name="Engine0" version="2"></Engine></root>"#;

    #[test]
    fn extracts_plain_project_document() {
        let mut flp = b"FLhd\x06\0\0\0\0\0\x02\0\x60\0FLdt".to_vec();
        flp.extend_from_slice(b"\x04\0\0\0\0\0\0\0FxG2");
        flp.extend_from_slice(DOC.as_bytes());
        flp.extend_from_slice(b"\0\0trailing");
        let docs = extract_documents(&flp);
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0], DOC);
    }

    #[test]
    fn skips_the_apps_own_escaped_state() {
        let escaped = r#"<root StateVersion=\"2\" CurrentEngine=\"5\"><Engine name=\"Engine0\"></Engine></root>"#;
        let docs = extract_documents(escaped.as_bytes());
        assert!(docs.is_empty());
    }

    #[test]
    fn extracts_multiple_instances() {
        let mut flp = DOC.as_bytes().to_vec();
        flp.extend_from_slice(b"\0\0");
        flp.extend_from_slice(DOC.as_bytes());
        assert_eq!(extract_documents(&flp).len(), 2);
    }

    #[test]
    fn collects_flp_recursively_case_insensitive() {
        let dir = std::env::temp_dir().join(format!("dreist_flp_test_{}", std::process::id()));
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join("a.flp"), b"x").unwrap();
        std::fs::write(sub.join("b.FLP"), b"x").unwrap();
        std::fs::write(dir.join("c.txt"), b"x").unwrap();
        let mut found = Vec::new();
        collect_flps(&dir, &mut found);
        found.sort();
        assert_eq!(found.len(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
