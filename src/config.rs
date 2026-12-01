// Project identity: which project the CLI resolves documents for. In order, an
// explicit name, else the nearest `brokkr.toml`'s `project` key walking up from
// the working directory, else the cwd git checkout's origin repository name.
// A `brokkr.toml` found without the key is an error, not a reason to fall
// through to git: the file claims the directory and is malformed.
//
// The name is returned as found, and documents show it so. Overlays are looked
// up by the name lower-cased (`registry::overlay_key`), since an overlay's
// project is a lower-case identifier and a git remote is often not (`MyRepo`).
// A name that is still not an identifier after that (`my_repo`) can never match
// an overlay and simply gets every slot default; it is not refused, since most
// projects have no overlay and must still emit.
//
// What `hrafnar` can launch here - providers and profiles - is not read
// at all. It merges the project's `.hrafnar.toml` with a global config, so no
// single file answers it; the emitted documents send the agent to
// `hrafnar list` at session start instead.

use anyhow::{Context, Result, bail};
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

/// The project name for `start`: `explicit` if given, else the nearest
/// `brokkr.toml`'s `project` key, else the git origin's repository name.
pub fn project_name(start: &Path, explicit: Option<&str>) -> Result<String> {
    if let Some(name) = explicit {
        if name.trim().is_empty() {
            bail!("--project needs a non-empty name");
        }
        return Ok(name.to_string());
    }
    if let Some(name) = brokkr_project(start)? {
        return Ok(name);
    }
    match crate::git::origin_repo_name(start) {
        Ok(name) => Ok(name),
        Err(why) => bail!(
            "cannot tell which project this is: no brokkr.toml walking up from the \
             working directory, and no git origin name ({why}); pass --project NAME"
        ),
    }
}

/// The `project` key of the nearest `brokkr.toml`, or `None` if there is no
/// such file. A file without a string `project` key is an error.
fn brokkr_project(start: &Path) -> Result<Option<String>> {
    let Some(path) = nearest(start, "brokkr.toml") else {
        return Ok(None);
    };
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let table: toml::Table = text
        .parse()
        .with_context(|| format!("parsing {}", path.display()))?;
    let name = table
        .get("project")
        .and_then(|v| v.as_str())
        .with_context(|| format!("{} has no string `project` key", path.display()))?;
    Ok(Some(name.to_string()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::project_name;
    use crate::git::tests::{TestRepo, git_ok};
    use std::fs;

    // Scratch lives under the build directory, inside this repository, so a
    // walk up always finds this repository's brokkr.toml eventually; each test
    // plants its own file nearer, and the git fallback is exercised only by
    // the git module's tests.

    #[test]
    fn explicit_name_wins() {
        let dir = TestRepo::with_git(false);
        fs::write(dir.path.join("brokkr.toml"), "project = \"from-file\"\n").unwrap();
        assert_eq!(project_name(&dir.path, Some("given")).unwrap(), "given");
        assert!(project_name(&dir.path, Some(" ")).is_err());
    }

    #[test]
    fn nearest_brokkr_toml_wins_over_git() {
        let repo = TestRepo::new();
        git_ok(
            &repo.path,
            &[
                "remote",
                "add",
                "origin",
                "https://example.com/o/from-git.git",
            ],
        );
        fs::write(repo.path.join("brokkr.toml"), "project = \"from-file\"\n").unwrap();
        let sub = repo.path.join("a").join("b");
        fs::create_dir_all(&sub).unwrap();
        assert_eq!(project_name(&sub, None).unwrap(), "from-file");
    }

    #[test]
    fn brokkr_toml_without_key_is_an_error() {
        let repo = TestRepo::new();
        git_ok(
            &repo.path,
            &[
                "remote",
                "add",
                "origin",
                "https://example.com/o/from-git.git",
            ],
        );
        fs::write(repo.path.join("brokkr.toml"), "other = 1\n").unwrap();
        let error = project_name(&repo.path, None).unwrap_err().to_string();
        assert!(error.contains("no string `project` key"), "{error}");
    }
}
