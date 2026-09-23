// Autodetected project context: the codex profiles from the nearest
// `.review.toml`, and the project name from the nearest `brokkr.toml`. Both are
// found by walking up from the working directory, so the CLI resolves whatever
// project it is invoked inside.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

/// One codex profile that can fill a role: a name the `review --profile` flag
/// takes, and the model and effort it runs at.
pub struct Profile {
    pub name: String,
    pub model: String,
    pub effort: String,
}

/// Every codex profile the current host defines in the nearest `.review.toml`,
/// split by sandbox. Nothing here is chosen: which profile fills a role is the
/// user's call, so the emitted document lists them all and asks.
pub struct ReviewTiers {
    pub host: String,
    pub read: Vec<Profile>,
    pub write: Vec<Profile>,
}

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

/// Read the current host's codex profiles from the nearest `.review.toml`.
/// Profiles are sorted into tiers by sandbox, not by name (the names drift
/// `deep`/`build` vs `read`/`write` across projects). A profile that cannot fill
/// a role - another sandbox, or no `sandbox`/`model`/`effort` - is passed over
/// rather than fatal: it exists for some other `review` use.
pub fn review_tiers(start: &Path) -> Result<ReviewTiers> {
    let path = nearest(start, ".review.toml")
        .context("no .review.toml found walking up from the working directory")?;
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let table: toml::Table = text
        .parse()
        .with_context(|| format!("parsing {}", path.display()))?;

    let host = gethostname::gethostname().to_string_lossy().into_owned();

    let codex = table
        .get(&host)
        .and_then(|v| v.as_table())
        .and_then(|host_tbl| host_tbl.get("codex"))
        .and_then(|v| v.as_table())
        .with_context(|| {
            format!(
                "{} defines no [{host}.codex.*] profiles for this host",
                path.display()
            )
        })?;

    let (read, write) = split_tiers(codex);
    for (tier, sandbox) in [(&read, "read-only"), (&write, "workspace-write")] {
        if tier.is_empty() {
            bail!(
                "[{host}.codex.*] in {} defines no usable {sandbox} profile \
                 (needs sandbox = \"{sandbox}\", model and effort)",
                path.display()
            );
        }
    }

    Ok(ReviewTiers { host, read, write })
}

/// Sort a host's `codex` table into read-only and workspace-write profiles, in
/// name order (the table iterates sorted), skipping any that cannot fill a role.
fn split_tiers(codex: &toml::Table) -> (Vec<Profile>, Vec<Profile>) {
    let mut read = Vec::new();
    let mut write = Vec::new();
    for (name, value) in codex {
        let Some(prof) = value.as_table() else {
            continue;
        };
        let field = |key: &str| prof.get(key).and_then(|v| v.as_str()).map(str::to_string);
        let (Some(sandbox), Some(model), Some(effort)) =
            (field("sandbox"), field("model"), field("effort"))
        else {
            continue;
        };
        let profile = Profile {
            name: name.clone(),
            model,
            effort,
        };
        match sandbox.as_str() {
            "read-only" => read.push(profile),
            "workspace-write" => write.push(profile),
            _ => {}
        }
    }
    (read, write)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(tier: &[Profile]) -> Vec<&str> {
        tier.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn several_profiles_per_sandbox_are_all_kept() {
        let codex: toml::Table = r#"
            [deep]
            model = "sol"
            effort = "xhigh"
            sandbox = "read-only"

            [quick]
            model = "sol"
            effort = "low"
            sandbox = "read-only"

            [build]
            model = "terra"
            effort = "medium"
            sandbox = "workspace-write"

            [heavy]
            model = "sol"
            effort = "high"
            sandbox = "workspace-write"
        "#
        .parse()
        .expect("fixture parses");
        let (read, write) = split_tiers(&codex);
        assert_eq!(names(&read), ["deep", "quick"]);
        assert_eq!(names(&write), ["build", "heavy"]);
    }

    #[test]
    fn profiles_that_cannot_fill_a_role_are_skipped() {
        let codex: toml::Table = r#"
            [deep]
            model = "sol"
            effort = "xhigh"
            sandbox = "read-only"

            [yolo]
            model = "sol"
            effort = "low"
            sandbox = "danger-full-access"

            [unset]
            model = "sol"
            effort = "low"

            [envonly]
            sandbox = "workspace-write"
        "#
        .parse()
        .expect("fixture parses");
        let (read, write) = split_tiers(&codex);
        assert_eq!(names(&read), ["deep"]);
        assert!(write.is_empty());
    }
}
