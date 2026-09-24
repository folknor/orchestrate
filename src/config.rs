// Autodetected project context: the project name from the nearest
// `brokkr.toml`, found by walking up from the working directory, so the CLI
// resolves whatever project it is invoked inside.
//
// What `review` can launch here - providers, archetypes, profiles - is not read
// at all. It merges the project's `.review.toml` with a global config, so no
// single file answers it; the emitted documents send the agent to
// `review config` at session start instead.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// Walk up from `start` (inclusive) looking for a file named `name`. Returns the
/// first match, or `None` at the filesystem root.
fn nearest(start: &Path, name: &str) -> Option<PathBuf> {
    for dir in start.ancestors() {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Project name from the nearest `brokkr.toml` (`project = "..."`).
pub fn project_name(start: &Path) -> Result<String> {
    let path = nearest(start, "brokkr.toml")
        .context("no brokkr.toml found walking up from the working directory")?;
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let table: toml::Table = text
        .parse()
        .with_context(|| format!("parsing {}", path.display()))?;
    let name = table
        .get("project")
        .and_then(|v| v.as_str())
        .with_context(|| format!("{} has no string `project` key", path.display()))?;
    Ok(name.to_string())
}
