// Embed every `projects/<name>.md` as `PROJECT_FILES` and every
// `hunt/<mode>.md` as `HUNT_FILES`, so a project file or a hunt mode is picked
// up by being added, with no list of them to keep in step.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let manifest = PathBuf::from(manifest);
    let mut out = String::new();
    embed(&mut out, &manifest.join("projects"), "PROJECT_FILES");
    embed(&mut out, &manifest.join("hunt"), "HUNT_FILES");
    let dest =
        PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("embedded.rs");
    std::fs::write(dest, out).expect("OUT_DIR is writable");
}

/// Append `const NAME: &[(&str, &str)]` holding every `.md` file in `dir`, keyed
/// by file stem, sorted by it.
fn embed(out: &mut String, dir: &Path, name: &str) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries {
            let path = entry.expect("directory entry is readable").path();
            if path.extension().is_some_and(|x| x == "md")
                && let Some(stem) = path.file_stem()
            {
                files.push((stem.to_string_lossy().into_owned(), path));
            }
        }
    }
    files.sort();
    writeln!(out, "const {name}: &[(&str, &str)] = &[").expect("writing to a String");
    for (stem, path) in &files {
        println!("cargo:rerun-if-changed={}", path.display());
        let shown = path.display().to_string();
        writeln!(out, "    ({stem:?}, include_str!({shown:?})),").expect("writing to a String");
    }
    out.push_str("];\n");
}
