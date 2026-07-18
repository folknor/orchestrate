// Autodetected project context: the codex review tiers from the nearest
// `.review.toml`, and the project name from the nearest `brokkr.toml`. Both are
// found by walking up from the working directory, so the CLI resolves whatever
// project it is invoked inside.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

/// The two codex tiers the workflow document references, read from the current
/// host's `[<host>.codex.<profile>]` blocks in the nearest `.review.toml`.
pub struct ReviewTiers {
    pub host: String,
    pub critique_profile: String,
    pub critique_model: String,
    pub critique_effort: String,
    pub implement_profile: String,
    pub implement_model: String,
    pub implement_effort: String,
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

/// Detect the critique/implement tiers from the nearest `.review.toml`, keyed on
/// the current host. Tiers are told apart by sandbox, not by profile name (the
/// names drift `deep`/`build` vs `read`/`write` across projects).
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

    let mut critique: Option<(String, String, String)> = None;
    let mut implement: Option<(String, String, String)> = None;

    for (profile, value) in codex {
        let Some(prof) = value.as_table() else {
            continue;
        };
        let field = |key: &str| -> Result<String> {
            prof.get(key)
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .with_context(|| {
                    format!(
                        "[{host}.codex.{profile}] in {} has no `{key}`",
                        path.display()
                    )
                })
        };
        let sandbox = field("sandbox")?;
        let tier = (profile.clone(), field("model")?, field("effort")?);
        match sandbox.as_str() {
            "read-only" => set_tier(&mut critique, tier, &host, "read-only")?,
            "workspace-write" => set_tier(&mut implement, tier, &host, "workspace-write")?,
            other => bail!(
                "[{host}.codex.{profile}] has unrecognised sandbox `{other}` (expected read-only or workspace-write)"
            ),
        }
    }

    let (critique_profile, critique_model, critique_effort) = critique
        .with_context(|| format!("[{host}.codex.*] defines no read-only (critique) profile"))?;
    let (implement_profile, implement_model, implement_effort) = implement.with_context(|| {
        format!("[{host}.codex.*] defines no workspace-write (implement) profile")
    })?;

    Ok(ReviewTiers {
        host,
        critique_profile,
        critique_model,
        critique_effort,
        implement_profile,
        implement_model,
        implement_effort,
    })
}

/// Assign a tier slot, refusing a second profile of the same sandbox class so an
/// ambiguous config fails loudly rather than silently picking one.
fn set_tier(
    slot: &mut Option<(String, String, String)>,
    tier: (String, String, String),
    host: &str,
    sandbox: &str,
) -> Result<()> {
    if let Some((existing, _, _)) = slot {
        bail!(
            "[{host}.codex.*] has two {sandbox} profiles (`{existing}` and `{}`); cannot pick one",
            tier.0
        );
    }
    *slot = Some(tier);
    Ok(())
}
