//! `dreist-flp <file.flp> [out_dir]`: extract the legacy instrument's presets
//! saved inside an FL Studio project as standalone `.geist` documents, which
//! the editor then opens directly.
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
    let Some(flp) = args.next() else {
        eprintln!("usage: dreist-flp <file.flp> [out_dir]");
        return ExitCode::FAILURE;
    };
    let flp = PathBuf::from(flp);
    let out_dir = args.next().map(PathBuf::from).unwrap_or_else(|| flp.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(".")));
    let data = match std::fs::read(&flp) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{}: {e}", flp.display());
            return ExitCode::FAILURE;
        }
    };
    let docs = extract_documents(&data);
    if docs.is_empty() {
        eprintln!("{}: no legacy project documents found", flp.display());
        return ExitCode::FAILURE;
    }
    if let Err(e) = std::fs::create_dir_all(&out_dir) {
        eprintln!("{}: {e}", out_dir.display());
        return ExitCode::FAILURE;
    }
    let stem = flp.file_stem().and_then(|s| s.to_str()).unwrap_or("project");
    let mut failed = false;
    for (i, doc) in docs.iter().enumerate() {
        let name = format!("{stem}_geist_{i}.geist");
        let path = out_dir.join(&name);
        match std::fs::write(&path, doc) {
            Ok(()) => {
                let summary = Project::from_node(Node::parse(doc).expect("validated")).expect("validated");
                println!("{}: {} engines, {} audio files, tempo {:?}", name, summary.engines.len(), summary.audio_files.len(), summary.tempo);
            }
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                failed = true;
            }
        }
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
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
}
