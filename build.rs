// Embed every file under `procedures/` as `PROCEDURE_FILES`, keyed by its
// `/`-separated path below `procedures/`, so the binary carries its bundled
// packages and builds them through the same reader an installed package goes
// through, base packages and the overlays under `procedures/projects/` alike.
// A file or package is picked up by being added, with no list of them to keep
// in step. Anything unreadable fails the build rather than silently dropping
// out of the binary.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let manifest = PathBuf::from(manifest);
    let mut out = String::new();
    embed_tree(&mut out, &manifest.join("procedures"));
    let dest =
        PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("embedded.rs");
    std::fs::write(dest, out).expect("OUT_DIR is writable");
}

/// The sorted entries of `dir`, failing on anything unreadable.
fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("listing {}: {e}", dir.display()))
        .map(|entry| {
            entry
                .unwrap_or_else(|e| panic!("listing {}: {e}", dir.display()))
                .path()
        })
        .collect();
    paths.sort();
    paths
}

/// Append `PROCEDURE_FILES`, every file under `root` keyed by its path below
/// it, sorted. Which files a package may hold is the package reader's call.
fn embed_tree(out: &mut String, root: &Path) {
    let mut files = Vec::new();
    walk(root, "", &mut files);
    files.sort();
    writeln!(
        out,
        "pub(crate) const PROCEDURE_FILES: &[(&str, &str)] = &["
    )
    .expect("writing to a String");
    for (rel, path) in &files {
        let shown = path.display().to_string();
        writeln!(out, "    ({rel:?}, include_str!({shown:?})),").expect("writing to a String");
    }
    out.push_str("];\n");
}

fn walk(dir: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) {
    println!("cargo:rerun-if-changed={}", dir.display());
    for path in entries(dir) {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_else(|| panic!("{}: name is not UTF-8", path.display()));
        let rel = format!("{prefix}{name}");
        let meta =
            std::fs::symlink_metadata(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        if meta.is_dir() {
            walk(&path, &format!("{rel}/"), files);
        } else if meta.is_file() {
            println!("cargo:rerun-if-changed={}", path.display());
            files.push((rel, path));
        } else {
            panic!("{}: not a regular file or directory", path.display());
        }
    }
}
