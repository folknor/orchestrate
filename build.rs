// Embed every `projects/<name>.md` as `PROJECT_FILES`, so a project file is
// picked up by being added, with no list of them to keep in step.

use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let dir = PathBuf::from(manifest).join("projects");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries {
            let path = entry.expect("projects/ entry is readable").path();
            if path.extension().is_some_and(|x| x == "md")
                && let Some(stem) = path.file_stem()
            {
                files.push((stem.to_string_lossy().into_owned(), path));
            }
        }
    }
    files.sort();
    let mut out = String::from("const PROJECT_FILES: &[(&str, &str)] = &[\n");
    for (name, path) in &files {
        println!("cargo:rerun-if-changed={}", path.display());
        let shown = path.display().to_string();
        writeln!(out, "    ({name:?}, include_str!({shown:?})),").expect("writing to a String");
    }
    out.push_str("];\n");
    let dest =
        PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("projects.rs");
    std::fs::write(dest, out).expect("OUT_DIR is writable");
}
