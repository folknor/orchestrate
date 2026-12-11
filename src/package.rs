// Procedure packages: the unit orchestrate installs and resolves. A package is
// an uncompressed tar, or an unpacked directory with the same layout, holding a
// `package.toml` manifest and the markdown it names. A base package carries
// procedures (masters, optionally with a directory of mode files), the slots
// those procedures expose, and the shared snippets they expand. An overlay
// carries one project's `values.md`, filling the slots of the base it extends.
//
// This module only reads and structurally validates one package. Checks that
// need several packages at once (an overlay's values naming real slots of its
// base, `uses` naming installed bases, commands colliding across packages)
// belong to whatever loads the installed set.

use crate::template::sections;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Component, Path};

/// Largest single file a package may carry.
pub const MAX_FILE_BYTES: u64 = 1 << 20;
/// Largest total of file bytes a package may carry.
pub const MAX_TOTAL_BYTES: u64 = 16 << 20;
/// Most files a package may carry.
pub const MAX_FILES: usize = 4096;

/// The one manifest format this reader understands.
pub const FORMAT: u32 = 1;

/// Package names that would shadow a fixed part of the install layout.
pub const RESERVED_NAMES: &[&str] = &["projects"];
/// First command words the tool itself answers, which no procedure may claim.
pub const RESERVED_COMMANDS: &[&str] = &[
    "flush",
    "transcripts",
    "cost",
    "install",
    "check",
    "list",
    "help",
];

/// A package's files, by `/`-separated relative path, as UTF-8 text.
pub type Files = BTreeMap<String, String>;

/// A `# name` section file, in order: (section name, body).
pub type Sections = Vec<(String, String)>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: Option<String>,
    pub kind: Kind,
    /// Base packages whose shared snippets this one may expand.
    pub uses: Vec<String>,
    pub procedures: Vec<Procedure>,
    /// Slot name (`gate`, `user-only-ex`) to its declaration.
    pub slots: BTreeMap<String, Slot>,
    /// `shared.md`, split into sections; empty when the package has none.
    pub shared: Sections,
    /// `values.md` of an overlay, split into sections; empty for a base.
    pub values: Sections,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Base,
    /// Fills the slots of base package `extends` for project `project`.
    Overlay {
        project: String,
        extends: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Procedure {
    /// The words that select it, as `["resolve", "waves"]`.
    pub command: Vec<String>,
    /// Path of the master within the package.
    pub source: String,
    /// The master's text.
    pub text: String,
    pub summary: String,
    pub modes: Option<Modes>,
}

/// A procedure run in one of several modes, the mode named by the word after
/// its command. Each mode file's `# name` section fills `{{PREFIX_NAME}}`.
// Nothing reads `dir` yet; it is kept as the manifest states it.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modes {
    /// Directory of the mode files within the package.
    pub dir: String,
    /// Token prefix, as `HUNT`.
    pub prefix: String,
    /// Mode name (file stem) to its sections.
    pub modes: BTreeMap<String, Sections>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    /// The value a project that does not fill the slot gets; may be empty.
    pub default: String,
    /// The slot's documentation from the manifest, shown by `list`.
    pub doc: String,
}

// ---------------------------------------------------------------- manifest

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    package: ManifestPackage,
    #[serde(default)]
    procedure: Vec<ManifestProcedure>,
    #[serde(default)]
    slots: BTreeMap<String, ManifestSlot>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum ManifestKind {
    Base,
    Overlay,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestPackage {
    name: String,
    kind: ManifestKind,
    version: Option<String>,
    #[serde(default)]
    uses: Vec<String>,
    project: Option<String>,
    extends: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ManifestProcedure {
    command: Vec<String>,
    source: String,
    summary: String,
    modes: Option<String>,
    mode_prefix: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestSlot {
    default: String,
    doc: String,
}

// ---------------------------------------------------------------- reading

/// Read the package at `path`, a directory or an uncompressed tar.
pub fn read(path: &Path) -> Result<Package> {
    let files = read_files(path)?;
    parse(files).with_context(|| format!("package {}", path.display()))
}

/// Read the files of the package at `path`, a directory or an uncompressed tar,
/// enforcing the same entry rules either way.
pub fn read_files(path: &Path) -> Result<Files> {
    let meta = std::fs::metadata(path).with_context(|| format!("reading {}", path.display()))?;
    if meta.is_dir() {
        let mut files = Files::new();
        let mut total = 0;
        walk_dir(path, "", &mut files, &mut total)
            .with_context(|| format!("package directory {}", path.display()))?;
        Ok(files)
    } else {
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        files_from_tar(&bytes).with_context(|| format!("package tar {}", path.display()))
    }
}

/// Read a package's files out of uncompressed tar bytes.
pub fn files_from_tar(bytes: &[u8]) -> Result<Files> {
    let mut archive = tar::Archive::new(bytes);
    let mut files = Files::new();
    let mut total = 0;
    for entry in archive.entries().context("reading tar entries")? {
        let mut entry = entry.context("reading a tar entry")?;
        let raw = entry.path().context("tar entry path")?.into_owned();
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            // `tar -C pkg -cf pkg.tar .` writes a `./` entry, empty once
            // normalized; any other directory must still be a safe path.
            if raw.components().any(|c| !matches!(c, Component::CurDir)) {
                normalize(&raw)?;
            }
            continue;
        }
        if !kind.is_file() {
            bail!("{}: not a regular file ({kind:?})", raw.display());
        }
        let rel = normalize(&raw)?;
        let size = entry.size();
        let mut bytes = Vec::new();
        (&mut entry)
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .with_context(|| format!("{rel}: reading"))?;
        admit(
            &mut files,
            &mut total,
            rel,
            size.max(bytes.len() as u64),
            bytes,
        )?;
    }
    Ok(files)
}

fn walk_dir(dir: &Path, prefix: &str, files: &mut Files, total: &mut u64) -> Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("listing {}", dir.display()))?
        .collect::<std::io::Result<_>>()
        .with_context(|| format!("listing {}", dir.display()))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            bail!("{prefix}{}: name is not UTF-8", name.to_string_lossy());
        };
        let rel = format!("{prefix}{name}");
        // symlink_metadata, so a symlink is seen as one rather than followed.
        let meta = std::fs::symlink_metadata(entry.path())
            .with_context(|| format!("{rel}: reading metadata"))?;
        let ft = meta.file_type();
        if ft.is_dir() {
            walk_dir(&entry.path(), &format!("{rel}/"), files, total)?;
        } else if ft.is_file() {
            if meta.len() > MAX_FILE_BYTES {
                bail!(
                    "{rel}: {} bytes, over the {MAX_FILE_BYTES} byte cap",
                    meta.len()
                );
            }
            let bytes = std::fs::read(entry.path()).with_context(|| format!("{rel}: reading"))?;
            admit(files, total, rel, meta.len(), bytes)?;
        } else {
            bail!("{rel}: not a regular file");
        }
    }
    Ok(())
}

/// Turn an entry path into the `/`-separated relative key, refusing anything
/// that could reach outside the package.
fn normalize(path: &Path) -> Result<String> {
    let mut parts = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => {
                let Some(part) = part.to_str() else {
                    bail!("{}: path is not UTF-8", path.display());
                };
                parts.push(part);
            }
            Component::CurDir => {}
            Component::ParentDir => bail!("{}: path climbs out with `..`", path.display()),
            Component::RootDir | Component::Prefix(_) => {
                bail!("{}: absolute path", path.display())
            }
        }
    }
    if parts.is_empty() {
        bail!("{}: empty path", path.display());
    }
    Ok(parts.join("/"))
}

/// Add one file, enforcing extension, size caps, count cap, UTF-8 and
/// uniqueness.
fn admit(files: &mut Files, total: &mut u64, rel: String, size: u64, bytes: Vec<u8>) -> Result<()> {
    if !(rel.ends_with(".md") || rel.ends_with(".toml")) {
        bail!("{rel}: only .md and .toml files may be in a package");
    }
    if size > MAX_FILE_BYTES {
        bail!("{rel}: {size} bytes, over the {MAX_FILE_BYTES} byte cap");
    }
    *total += size;
    if *total > MAX_TOTAL_BYTES {
        bail!("package is over the {MAX_TOTAL_BYTES} byte total cap");
    }
    if files.len() >= MAX_FILES {
        bail!("package carries more than {MAX_FILES} files");
    }
    let text = String::from_utf8(bytes).map_err(|_| anyhow::anyhow!("{rel}: not UTF-8"))?;
    if files.contains_key(&rel) {
        bail!("{rel}: appears twice");
    }
    files.insert(rel, text);
    Ok(())
}

/// Everything built into the binary, parsed once: the base packages, then the
/// overlays with their origins.
///
/// Each directory directly under `procedures/` but `projects/` is a base, and
/// every directory `procedures/projects/<project>/<name>/` an overlay,
/// mirroring the installed layout. Each is parsed through `parse` like an
/// installed package, and each overlay is held to the same placement rules: an
/// overlay, named for its directory, for the project of its folder. Checks
/// against the bases are the registry's.
pub fn bundled_set() -> Result<BundledSet> {
    bundled_from(crate::embedded::PROCEDURE_FILES)
}

/// The bundled base packages alone.
#[cfg(test)]
pub fn bundled() -> Result<Vec<Package>> {
    Ok(bundled_set()?.0)
}

pub type BundledSet = (Vec<Package>, Vec<(Package, String)>);

fn bundled_from(entries: &[(&str, &str)]) -> Result<BundledSet> {
    let mut bases: BTreeMap<&str, Files> = BTreeMap::new();
    let mut overlays: BTreeMap<(&str, &str), Files> = BTreeMap::new();
    for (path, text) in entries {
        let Some((dir, rel)) = path.split_once('/') else {
            bail!("procedures/{path}: a bundled file must sit inside a package directory");
        };
        if dir == "projects" {
            let mut parts = rel.splitn(3, '/');
            let (Some(project), Some(name), Some(rel)) = (parts.next(), parts.next(), parts.next())
            else {
                bail!(
                    "procedures/{path}: a bundled overlay file must sit in \
                     procedures/projects/<project>/<name>/"
                );
            };
            overlays
                .entry((project, name))
                .or_default()
                .insert(rel.to_string(), (*text).to_string());
        } else {
            bases
                .entry(dir)
                .or_default()
                .insert(rel.to_string(), (*text).to_string());
        }
    }
    let bases = bases
        .into_iter()
        .map(|(dir, files)| {
            let origin = format!("procedures/{dir}");
            let pkg = parse(files).with_context(|| format!("bundled package {origin}"))?;
            if pkg.name != dir {
                bail!("bundled package {origin} is named `{}`", pkg.name);
            }
            if !matches!(pkg.kind, Kind::Base) {
                bail!("{origin}: an overlay belongs under procedures/projects/<project>/");
            }
            Ok(pkg)
        })
        .collect::<Result<_>>()?;
    let overlays = overlays
        .into_iter()
        .map(|((project, dir), files)| {
            let origin = format!("procedures/projects/{project}/{dir}");
            let pkg = parse(files).with_context(|| format!("bundled package {origin}"))?;
            if pkg.name != dir {
                bail!("bundled package {origin} is named `{}`", pkg.name);
            }
            match &pkg.kind {
                Kind::Overlay { project: p, .. } if p == project => {}
                Kind::Overlay { project: p, .. } => bail!(
                    "{origin}: overlay is for project `{p}`, but sits in the folder of `{project}`"
                ),
                Kind::Base => bail!("{origin}: a base package belongs directly under procedures/"),
            }
            Ok((pkg, origin))
        })
        .collect::<Result<_>>()?;
    Ok((bases, overlays))
}

impl Package {
    /// The procedure `command` selects, exactly.
    #[cfg(test)]
    pub fn procedure(&self, command: &[String]) -> Option<&Procedure> {
        self.procedures.iter().find(|p| p.command == command)
    }
}

impl Modes {
    /// The mode named `name`, as `{{PREFIX_*}}` values.
    pub fn values(&self, name: &str) -> Option<Vec<(String, String)>> {
        let secs = self.modes.get(name)?;
        Some(
            secs.iter()
                .map(|(key, body)| {
                    (
                        crate::template::section_token(&self.prefix, key),
                        body.clone(),
                    )
                })
                .collect(),
        )
    }
}

// ---------------------------------------------------------------- parsing

/// Build a typed package from its files, validating its structure.
pub fn parse(mut files: Files) -> Result<Package> {
    let manifest_text = files
        .remove("package.toml")
        .context("no package.toml at the package root")?;
    let m: Manifest = toml::from_str(&manifest_text).context("package.toml")?;
    if m.format != FORMAT {
        bail!(
            "package.toml: format {} is not supported (expected {FORMAT})",
            m.format
        );
    }
    let name = m.package.name;
    check_ident("package name", &name)?;
    if RESERVED_NAMES.contains(&name.as_str()) {
        bail!("package name `{name}` is reserved");
    }
    for used in &m.package.uses {
        check_ident("uses entry", used)?;
        if *used == name {
            bail!("package `{name}` lists itself in uses");
        }
    }
    let shared = take_sections(&mut files, "shared.md")?;
    let values = take_sections(&mut files, "values.md")?;
    let kind = match m.package.kind {
        ManifestKind::Base => {
            if m.package.project.is_some() || m.package.extends.is_some() {
                bail!("base package `{name}`: project and extends belong to overlays");
            }
            if values.is_some() {
                bail!("base package `{name}` carries values.md; values belong to overlays");
            }
            Kind::Base
        }
        ManifestKind::Overlay => {
            if !m.procedure.is_empty() || !m.slots.is_empty() {
                bail!("overlay `{name}` declares procedures or slots; those belong to bases");
            }
            if !m.package.uses.is_empty() {
                bail!("overlay `{name}` lists uses; an overlay carries no snippets to expand");
            }
            let (Some(project), Some(extends)) = (m.package.project, m.package.extends) else {
                bail!("overlay `{name}` needs both project and extends");
            };
            check_ident("project", &project)?;
            check_ident("extends", &extends)?;
            if values.is_none() {
                bail!("overlay `{name}` carries no values.md");
            }
            Kind::Overlay { project, extends }
        }
    };
    let mut slots = BTreeMap::new();
    for (slot, decl) in m.slots {
        check_ident("slot name", &slot)?;
        slots.insert(
            slot,
            Slot {
                default: decl.default,
                doc: decl.doc,
            },
        );
    }
    let mut procedures: Vec<Procedure> = Vec::new();
    for p in m.procedure {
        let proc = procedure(&mut files, p)?;
        if let Some(other) = procedures
            .iter()
            .find(|o| prefixes(&o.command, &proc.command))
        {
            bail!(
                "commands `{}` and `{}` collide: one would shadow the other",
                other.command.join(" "),
                proc.command.join(" ")
            );
        }
        procedures.push(proc);
    }
    if let Some(stray) = files.keys().next() {
        bail!("{stray}: not named by package.toml");
    }
    Ok(Package {
        name,
        version: m.package.version,
        kind,
        uses: m.package.uses,
        procedures,
        slots,
        shared: shared.unwrap_or_default(),
        values: values.unwrap_or_default(),
    })
}

fn procedure(files: &mut Files, p: ManifestProcedure) -> Result<Procedure> {
    let shown = p.command.join(" ");
    let Some(first) = p.command.first() else {
        bail!("a procedure has an empty command");
    };
    for word in &p.command {
        check_ident(&format!("command `{shown}` word"), word)?;
    }
    if RESERVED_COMMANDS.contains(&first.as_str()) {
        bail!("command `{shown}`: `{first}` is reserved for the tool itself");
    }
    crate::template::check_text(&p.summary)
        .with_context(|| format!("command `{shown}`: summary"))?;
    if !p.source.ends_with(".md") {
        bail!("command `{shown}`: source {} is not a .md file", p.source);
    }
    let Some(text) = files.remove(&p.source) else {
        bail!(
            "command `{shown}`: source {} is not in the package",
            p.source
        );
    };
    let modes = match (p.modes, p.mode_prefix) {
        (None, None) => None,
        (Some(dir), Some(prefix)) => Some(modes(files, &shown, &dir, prefix)?),
        _ => bail!("command `{shown}`: modes and mode-prefix go together"),
    };
    Ok(Procedure {
        command: p.command,
        source: p.source,
        text,
        summary: p.summary,
        modes,
    })
}

fn modes(files: &mut Files, shown: &str, dir: &str, prefix: String) -> Result<Modes> {
    let dir = dir.trim_end_matches('/').to_string();
    if prefix.is_empty()
        || !prefix.chars().all(|c| c.is_ascii_uppercase() || c == '_')
        || ["SHARED", "PROJECT"]
            .iter()
            .any(|r| prefix == *r || prefix.starts_with(&format!("{r}_")))
    {
        // A prefix of `PROJECT_FOO` would make mode section `bar` and slot
        // `foo-bar` one name, `PROJECT_FOO_BAR`.
        bail!(
            "command `{shown}`: mode-prefix `{prefix}` must be upper-case, and neither be nor \
             start with SHARED_ or PROJECT_"
        );
    }
    let lead = format!("{dir}/");
    let paths: Vec<String> = files
        .keys()
        .filter(|k| {
            k.strip_prefix(&lead)
                .is_some_and(|rest| !rest.contains('/'))
        })
        .cloned()
        .collect();
    let mut modes = BTreeMap::new();
    for path in paths {
        let Some(text) = files.remove(&path) else {
            continue;
        };
        let Some(stem) = path[lead.len()..].strip_suffix(".md") else {
            bail!("{path}: a mode file must be .md");
        };
        check_ident("mode name", stem)?;
        let secs = named_sections(&text).with_context(|| path.clone())?;
        modes.insert(stem.to_string(), secs);
    }
    let Some((first_name, first)) = modes.iter().next() else {
        bail!("command `{shown}`: mode directory {dir} holds no mode files");
    };
    let keys = |s: &Sections| s.iter().map(|(k, _)| k.clone()).collect::<BTreeSet<_>>();
    let want = keys(first);
    for (name, secs) in &modes {
        let got = keys(secs);
        if got != want {
            let missing: Vec<_> = want.difference(&got).cloned().collect();
            let extra: Vec<_> = got.difference(&want).cloned().collect();
            bail!(
                "command `{shown}`: mode `{name}` fills different sections than `{first_name}` \
                 (missing: {missing:?}, extra: {extra:?})"
            );
        }
    }
    Ok(Modes { dir, prefix, modes })
}

fn take_sections(files: &mut Files, path: &str) -> Result<Option<Sections>> {
    files
        .remove(path)
        .map(|text| named_sections(&text).with_context(|| path.to_string()))
        .transpose()
}

/// `sections`, with every name held to an identifier: a section fills the
/// token its name maps to, and a name that is not one (`two words`) would map
/// to a token the template engine cannot parse as a name.
fn named_sections(text: &str) -> Result<Sections> {
    let secs = sections(text)?;
    for (name, _) in &secs {
        check_ident("section name", name)?;
    }
    Ok(secs)
}

/// Whether one command is a prefix of the other (equal included): the longer
/// would be unreachable, or read as a mode of the shorter.
fn prefixes(a: &[String], b: &[String]) -> bool {
    let n = a.len().min(b.len());
    a[..n] == b[..n]
}

/// Names and command words: lower-case ascii, digits and inner dashes.
fn check_ident(what: &str, s: &str) -> Result<()> {
    let ok = !s.is_empty()
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !ok {
        bail!("{what} `{s}` must be lower-case letters, digits and inner dashes");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE_TOML: &str = r#"
format = 1
[package]
name = "core"
kind = "base"
version = "0.1.0"

[[procedure]]
command = ["resolve", "waves"]
source = "resolve-waves.md"
summary = "Waves."

[[procedure]]
command = ["hunt"]
source = "hunt.md"
summary = "Hunt."
modes = "hunt"
mode-prefix = "HUNT"

[slots.gate]
default = ""
doc = "The gate."
"#;

    fn base() -> Files {
        Files::from([
            ("package.toml".into(), BASE_TOML.into()),
            ("resolve-waves.md".into(), "{{PROJECT_GATE}}".into()),
            ("hunt.md".into(), "{{HUNT_BRIEF}}".into()),
            ("hunt/defect.md".into(), "# brief\nwrong\n".into()),
            ("hunt/design.md".into(), "# brief\nshape\n".into()),
            ("shared.md".into(), "# launch\nhow\n".into()),
        ])
    }

    fn with(mut files: Files, path: &str, text: &str) -> Files {
        files.insert(path.into(), text.into());
        files
    }

    fn err(files: Files) -> String {
        format!("{:#}", parse(files).expect_err("should be refused"))
    }

    /// Build tar bytes in memory. Headers are written raw so hostile entries
    /// (absolute paths, `..`, symlinks) can be expressed, which `tar::Builder`
    /// would refuse.
    fn tar_of(entries: &[(&str, tar::EntryType, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (path, kind, data) in entries {
            let mut h = tar::Header::new_ustar();
            let name = &mut h.as_old_mut().name;
            name[..path.len()].copy_from_slice(path.as_bytes());
            h.set_entry_type(*kind);
            h.set_size(data.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            out.extend_from_slice(h.as_bytes());
            out.extend_from_slice(data);
            out.resize(out.len().div_ceil(512) * 512, 0);
        }
        out.resize(out.len() + 1024, 0);
        out
    }

    #[test]
    fn a_base_package_parses() {
        let p = parse(base()).expect("parses");
        assert_eq!(p.name, "core");
        assert_eq!(p.kind, Kind::Base);
        assert_eq!(p.procedures.len(), 2);
        let hunt = p
            .procedures
            .iter()
            .find(|x| x.command == ["hunt"])
            .expect("hunt");
        let modes = hunt.modes.as_ref().expect("modes");
        assert_eq!(modes.prefix, "HUNT");
        assert_eq!(modes.modes.keys().collect::<Vec<_>>(), ["defect", "design"]);
        assert_eq!(p.slots["gate"].doc, "The gate.");
        assert_eq!(p.shared, vec![("launch".to_string(), "how".to_string())]);
    }

    #[test]
    fn an_overlay_parses() {
        let files = Files::from([
            (
                "package.toml".into(),
                "format = 1\n[package]\nname = \"core-orchestrate\"\nkind = \"overlay\"\n\
                 project = \"orchestrate\"\nextends = \"core\"\n"
                    .into(),
            ),
            ("values.md".into(), "# gate\nbrokkr check\n".into()),
        ]);
        let p = parse(files).expect("parses");
        assert_eq!(
            p.kind,
            Kind::Overlay {
                project: "orchestrate".into(),
                extends: "core".into()
            }
        );
        assert_eq!(
            p.values,
            vec![("gate".to_string(), "brokkr check".to_string())]
        );
    }

    #[test]
    fn a_tar_reads_like_a_directory() {
        let files = base();
        let entries: Vec<(&str, tar::EntryType, &[u8])> = files
            .iter()
            .map(|(k, v)| (k.as_str(), tar::EntryType::Regular, v.as_bytes()))
            .collect();
        let mut all = vec![
            ("./", tar::EntryType::Directory, &b""[..]),
            ("hunt/", tar::EntryType::Directory, &b""[..]),
        ];
        all.extend(entries);
        let got = files_from_tar(&tar_of(&all)).expect("reads");
        assert_eq!(got, files);
        parse(got).expect("parses");
    }

    #[test]
    fn a_dot_slash_prefix_is_normalized() {
        let got =
            files_from_tar(&tar_of(&[("./a.md", tar::EntryType::Regular, b"x")])).expect("reads");
        assert!(got.contains_key("a.md"));
    }

    #[test]
    fn hostile_tar_entries_are_refused() {
        let cases: &[(&str, tar::EntryType, &[u8], &str)] = &[
            ("/abs.md", tar::EntryType::Regular, b"x", "absolute"),
            ("../up.md", tar::EntryType::Regular, b"x", ".."),
            ("a/../../up.md", tar::EntryType::Regular, b"x", ".."),
            (
                "link.md",
                tar::EntryType::Symlink,
                b"",
                "not a regular file",
            ),
            ("dev.md", tar::EntryType::Char, b"", "not a regular file"),
            (
                "run.sh",
                tar::EntryType::Regular,
                b"x",
                "only .md and .toml",
            ),
            ("bad.md", tar::EntryType::Regular, b"\xff\xfe", "not UTF-8"),
        ];
        for (path, kind, data, want) in cases {
            let e = files_from_tar(&tar_of(&[(path, *kind, data)])).expect_err(path);
            let e = format!("{e:#}");
            assert!(e.contains(want), "{path}: {e}");
        }
    }

    #[test]
    fn duplicate_tar_entries_are_refused() {
        let t = tar_of(&[
            ("a.md", tar::EntryType::Regular, b"x"),
            ("a.md", tar::EntryType::Regular, b"y"),
        ]);
        assert!(format!("{:#}", files_from_tar(&t).expect_err("dup")).contains("twice"));
    }

    #[test]
    fn oversized_entries_are_refused() {
        let big = vec![b'a'; usize::try_from(MAX_FILE_BYTES).expect("fits") + 1];
        let t = tar_of(&[("big.md", tar::EntryType::Regular, &big)]);
        assert!(format!("{:#}", files_from_tar(&t).expect_err("big")).contains("cap"));
    }

    #[test]
    fn oversized_totals_are_refused() {
        let chunk = vec![b'a'; usize::try_from(MAX_FILE_BYTES).expect("fits")];
        let names: Vec<String> = (0..=MAX_TOTAL_BYTES / MAX_FILE_BYTES)
            .map(|i| format!("f{i}.md"))
            .collect();
        let entries: Vec<_> = names
            .iter()
            .map(|n| (n.as_str(), tar::EntryType::Regular, chunk.as_slice()))
            .collect();
        let e = format!(
            "{:#}",
            files_from_tar(&tar_of(&entries)).expect_err("total")
        );
        assert!(e.contains("total cap"), "{e}");
    }

    #[test]
    fn a_directory_package_reads() {
        // Under the crate's target dir, never /tmp.
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("package-test-dir");
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("clear a previous run");
        }
        for (rel, text) in base() {
            let path = dir.join(&rel);
            std::fs::create_dir_all(path.parent().expect("has parent")).expect("mkdir");
            std::fs::write(path, text).expect("write");
        }
        let got = read_files(&dir).expect("reads");
        assert_eq!(got, base());
        read(&dir).expect("parses");
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn unknown_manifest_fields_are_refused() {
        let toml = BASE_TOML.replace("version = \"0.1.0\"", "version = \"0.1.0\"\nauthor = \"x\"");
        assert!(err(with(base(), "package.toml", &toml)).contains("author"));
    }

    #[test]
    fn a_wrong_format_is_refused() {
        let toml = BASE_TOML.replace("format = 1", "format = 2");
        assert!(err(with(base(), "package.toml", &toml)).contains("format 2"));
    }

    #[test]
    fn reserved_names_and_commands_are_refused() {
        let toml = BASE_TOML.replace("name = \"core\"", "name = \"projects\"");
        assert!(err(with(base(), "package.toml", &toml)).contains("reserved"));
        let toml = BASE_TOML.replace("[\"hunt\"]", "[\"install\"]");
        assert!(err(with(base(), "package.toml", &toml)).contains("reserved"));
    }

    #[test]
    fn a_missing_source_is_refused() {
        let mut files = base();
        files.remove("hunt.md");
        assert!(err(files).contains("hunt.md is not in the package"));
    }

    #[test]
    fn a_missing_mode_dir_is_refused() {
        let mut files = base();
        files.remove("hunt/defect.md");
        files.remove("hunt/design.md");
        assert!(err(files).contains("holds no mode files"));
    }

    #[test]
    fn modes_must_fill_the_same_sections() {
        let files = with(base(), "hunt/design.md", "# brief\nx\n# extra\ny\n");
        assert!(err(files).contains("fills different sections"));
    }

    #[test]
    fn modes_without_a_prefix_are_refused() {
        let toml = BASE_TOML.replace("mode-prefix = \"HUNT\"\n", "");
        assert!(err(with(base(), "package.toml", &toml)).contains("go together"));
    }

    #[test]
    fn colliding_commands_are_refused() {
        let toml = BASE_TOML.replace("[\"hunt\"]", "[\"resolve\", \"waves\"]");
        assert!(err(with(base(), "package.toml", &toml)).contains("collide"));
        let toml = BASE_TOML.replace("[\"hunt\"]", "[\"resolve\"]");
        assert!(err(with(base(), "package.toml", &toml)).contains("collide"));
    }

    #[test]
    fn a_base_with_values_is_refused() {
        assert!(err(with(base(), "values.md", "# gate\nx\n")).contains("values belong"));
    }

    #[test]
    fn an_overlay_with_procedures_is_refused() {
        let toml = BASE_TOML.replace(
            "kind = \"base\"",
            "kind = \"overlay\"\nproject = \"p\"\nextends = \"core\"",
        );
        let files = with(
            with(base(), "package.toml", &toml),
            "values.md",
            "# gate\nx\n",
        );
        assert!(err(files).contains("belong to bases"));
    }

    #[test]
    fn an_overlay_needs_project_and_extends() {
        let files = Files::from([
            (
                "package.toml".into(),
                "format = 1\n[package]\nname = \"o\"\nkind = \"overlay\"\nproject = \"p\"\n".into(),
            ),
            ("values.md".into(), "# gate\nx\n".into()),
        ]);
        assert!(err(files).contains("project and extends"));
    }

    #[test]
    fn an_overlay_with_uses_is_refused() {
        let files = Files::from([
            (
                "package.toml".into(),
                "format = 1\n[package]\nname = \"o\"\nkind = \"overlay\"\nproject = \"p\"\n\
                 extends = \"core\"\nuses = [\"core\"]\n"
                    .into(),
            ),
            ("values.md".into(), "# gate\nx\n".into()),
        ]);
        assert!(err(files).contains("lists uses"));
    }

    fn overlay_files(name: &str, project: &str) -> String {
        format!(
            "format = 1\n[package]\nname = \"{name}\"\nkind = \"overlay\"\n\
             project = \"{project}\"\nextends = \"core\"\n"
        )
    }

    fn bundled_err(entries: &[(&str, &str)]) -> String {
        format!(
            "{:#}",
            bundled_from(entries).expect_err("should be refused")
        )
    }

    #[test]
    fn bundled_overlays_mirror_the_installed_layout() {
        let owned = overlay_files("o", "fx");
        let toml = owned.as_str();
        let (bases, overlays) = bundled_from(&[
            ("projects/fx/o/package.toml", toml),
            ("projects/fx/o/values.md", "# gate\nx\n"),
        ])
        .expect("loads");
        assert!(bases.is_empty());
        assert_eq!(overlays.len(), 1);
        assert_eq!(overlays[0].1, "procedures/projects/fx/o");

        let e = bundled_err(&[
            ("projects/fx/wrong/package.toml", toml),
            ("projects/fx/wrong/values.md", "# gate\nx\n"),
        ]);
        assert!(e.contains("named `o`"), "{e}");

        let e = bundled_err(&[
            ("projects/other/o/package.toml", toml),
            ("projects/other/o/values.md", "# gate\nx\n"),
        ]);
        assert!(e.contains("folder of `other`"), "{e}");

        let e = bundled_err(&[("projects/fx/values.md", "# gate\nx\n")]);
        assert!(e.contains("<project>/<name>"), "{e}");

        let e = bundled_err(&[("o/package.toml", toml), ("o/values.md", "# gate\nx\n")]);
        assert!(e.contains("overlay belongs under"), "{e}");

        let base: Vec<(String, String)> = base()
            .into_iter()
            .map(|(k, v)| (format!("projects/fx/core/{k}"), v))
            .collect();
        let base: Vec<(&str, &str)> = base.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert!(bundled_err(&base).contains("base package belongs"));
    }

    #[test]
    fn a_stray_file_is_refused() {
        assert!(err(with(base(), "notes.md", "x")).contains("not named by package.toml"));
    }
}
