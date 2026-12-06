//! The marked strings reach the catalogue: `scripts/i18n/extract.sh` finds
//! the Rust ones by the macros' bare names, in the window's domain.

use std::fs;
use std::path::{Path, PathBuf};

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn the_rust_strings_share_the_windows_domain() {
    // slint-build names the window's domain after its crate.
    let manifest = fs::read_to_string(crates().join("nexus-ui/Cargo.toml")).unwrap();
    let name = manifest
        .lines()
        .find_map(|l| l.strip_prefix("name = "))
        .map(|n| n.trim_matches('"'));
    assert_eq!(name, Some(nexus_core::i18n::DOMAIN));
}

#[test]
fn every_mark_is_written_where_the_extractor_finds_it() {
    let mut files = Vec::new();
    for entry in fs::read_dir(crates()).unwrap().flatten() {
        let src = entry.path().join("src");
        if src.is_dir() {
            rust_files(&src, &mut files);
        }
    }
    assert!(files.len() > 50, "found only {} files", files.len());
    let mut found = Vec::new();
    for file in &files {
        // The macros' own definitions call each other by path.
        if file.ends_with("nexus-core/src/i18n.rs") {
            continue;
        }
        let text = fs::read_to_string(file).unwrap();
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for mark in ["tr!", "trc!", "trn!", "tr_noop!"] {
                if code.contains(&format!("::{mark}")) {
                    found.push(format!("{}:{}: {}", file.display(), n + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "write these bare (use nexus_core::tr; then tr!), or xgettext misses them:\n{}",
        found.join("\n")
    );
}
