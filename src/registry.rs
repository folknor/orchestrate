// The set of packages one invocation resolves against, layered: the packages
// bundled into the binary, then the base packages installed under the data
// root, then the overlays of the current project.
//
// Layout of the data root:
//
//   <root>/<name>.tar or <root>/<name>/                        a base package
//   <root>/projects/<project>/<name>.tar or .../<name>/        an overlay
//
// A missing root, or a missing project folder, is simply empty. Everything
// found is validated loudly, and every error names the offending path: a
// package's name must match its file or directory stem, an overlay's project
// must match its folder, and anything at either level that is neither a `.tar`
// nor a directory is a stray file. Only the current project's folder is read,
// so a broken overlay of another project cannot break this one.
//
// Commands: an installed base may add commands or replace a bundled command
// outright. Two installed bases claiming one command, a command that is a
// prefix of another from a different package, and two packages sharing a name
// are errors.
//
// Overlays: the binary bundles overlays under `procedures/projects/`, laid out
// as the installed ones are. Any installed overlay for a project replaces all
// of that project's bundled ones. An overlay fills only slots declared by the
// package it extends, that package must be loaded, and two overlays of one
// project setting the same slot is an error. The bundled overlays are checked
// against the bases on every load; that each resolves every procedure it
// reaches is held by the test suite.
//
// Every base's `uses` must name a loaded package, no base may declare a slot
// none of its procedures reads, and every procedure of an installed base, in
// every mode, must resolve on its slot defaults, which includes passing the
// character policy of `template::check_text`. Bundled
// bases are held to that by the test suite instead, so loading does not pay to
// resolve them on every run.
//
// `check` and `install` validate a package through the same code: a base
// candidate is loaded as if installed, in place of any installed base of its
// name, and an overlay candidate is checked against the loaded bases in place
// of any installed overlay of its name in its project's folder. The one
// replaced is skipped by its path's name without being read, so a broken
// install can be fixed by installing over it. Both are lenient about the rest:
// a base candidate joins the installed bases that load cleanly, an overlay
// candidate is checked against them and its project's readable overlays, and
// whatever is left out is returned for the caller to report. A candidate fails
// only on its own conflicts or on depending on something left out.
//
// `load_lenient`, for `list`, sets broken installed bases aside with their
// errors instead of failing. A project's overlays are looked up by its name
// lower-cased (`overlay_key`).

use crate::package::{self, Kind, Package, Procedure};
use crate::template;
use anyhow::{Context, Result, bail};
use std::path::{Component, Path, PathBuf};

/// The project name procedures are resolved for when a base is checked on its
/// slot defaults alone.
const CHECK_PROJECT: &str = "project";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Bundled,
    Installed,
}

impl Layer {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bundled => "bundled",
            Self::Installed => "installed",
        }
    }
}

/// What a lenient load admits: the bundled set, the installed bases that load
/// together cleanly with their origins, and the ones left out.
type Admitted = (package::BundledSet, Vec<(Package, String)>, Vec<Broken>);

/// An installed package left out of a lenient load, with why.
#[derive(Debug)]
pub struct Broken {
    pub origin: String,
    pub error: anyhow::Error,
}

/// The name a project's overlays are looked up by: `project` lower-cased.
/// Overlay project names are lower-case identifiers, and a name read from
/// `brokkr.toml` or a git remote (`MyRepo`) is not always; lower-casing the
/// lookup lets such a project reach its overlay while the documents still show
/// the name as found.
pub fn overlay_key(project: &str) -> String {
    project.to_ascii_lowercase()
}

/// An overlay with where it came from.
#[derive(Debug)]
pub struct Overlay {
    pub package: Package,
    pub layer: Layer,
    pub origin: String,
}

#[derive(Debug)]
pub struct Registry {
    /// The data root; `None` when it cannot be determined, which leaves the
    /// bundled packages alone.
    root: Option<PathBuf>,
    /// Every base package, bundled first, in load order.
    bases: Vec<Package>,
    /// Parallel to `bases`: where each came from, for errors.
    origins: Vec<(Layer, String)>,
    /// The commands in force, as (index into `bases`, index into its
    /// procedures), in help order. A bundled command an installed base
    /// replaces is swapped in place.
    commands: Vec<(usize, usize)>,
    /// Every bundled overlay with its origin, each project's checked against
    /// the bases.
    bundled_overlays: Vec<(Package, String)>,
}

impl Registry {
    /// The bundled packages, then every base package installed under `root`.
    pub fn load(root: &Path) -> Result<Self> {
        Self::build(Some(root))
    }

    /// The bundled packages alone, for when the data root cannot be
    /// determined or an installed package is broken: enough to parse the
    /// builtins and print help.
    pub fn bundled_only() -> Result<Self> {
        Self::build(None)
    }

    /// `load`, but an installed base that is broken, or breaks the set, is
    /// left out and returned with its error instead of failing the load. The
    /// bases are admitted one at a time until none more can be, so a base that
    /// uses another still loads whatever order they are read in. For `list`,
    /// which must show a broken install rather than fail on it.
    pub fn load_lenient(root: &Path) -> Result<(Self, Vec<Broken>)> {
        let (bundled, accepted, broken) = Self::admit_lenient(root, None)?;
        Ok((Self::assemble(Some(root), bundled, accepted)?, broken))
    }

    /// The registry as it would load were base package `candidate` installed
    /// under `root`, replacing any installed base of the same name, which is
    /// skipped by its path's name unread so a broken install can be replaced.
    /// It joins the installed bases that load cleanly (`load_lenient`), so an
    /// unrelated broken install or stray file does not block it: it fails only
    /// when the candidate itself conflicts with the set or depends on
    /// something left out. Returns what was left out.
    pub fn with_candidate(
        root: &Path,
        candidate: Package,
        origin: String,
    ) -> Result<(Self, Vec<Broken>)> {
        if !matches!(candidate.kind, Kind::Base) {
            bail!("{origin}: not a base package");
        }
        let (bundled, mut accepted, broken) =
            Self::admit_lenient(root, Some(candidate.name.as_str()))?;
        accepted.push((candidate, origin));
        Ok((Self::assemble(Some(root), bundled, accepted)?, broken))
    }

    /// The bundled set, the installed bases that load together cleanly, and
    /// the ones left out with why. An installed base named `skip` by its path
    /// is passed over unread.
    fn admit_lenient(root: &Path, skip: Option<&str>) -> Result<Admitted> {
        let bundled = package::bundled_set()?;
        let mut broken = Vec::new();
        let mut pending = Vec::new();
        for (path, stem) in package_entries(root, true)? {
            let origin = path.display().to_string();
            if let Ok(stem) = &stem
                && skip == Some(stem.as_str())
            {
                continue;
            }
            match stem.and_then(|stem| read_base(root, &path, &stem)) {
                Ok(pkg) => pending.push((pkg, origin)),
                Err(error) => broken.push(Broken { origin, error }),
            }
        }
        let mut accepted: Vec<(Package, String)> = Vec::new();
        loop {
            let mut progress = false;
            let mut left = Vec::new();
            for (pkg, origin) in pending {
                let mut trial = accepted.clone();
                trial.push((pkg.clone(), origin.clone()));
                match Self::assemble(Some(root), bundled.clone(), trial) {
                    Ok(_) => {
                        accepted.push((pkg, origin));
                        progress = true;
                    }
                    Err(e) => left.push((pkg, origin, e)),
                }
            }
            if !progress {
                broken.extend(
                    left.into_iter()
                        .map(|(_, origin, error)| Broken { origin, error }),
                );
                break;
            }
            pending = left.into_iter().map(|(p, o, _)| (p, o)).collect();
        }
        broken.sort_by(|a, b| a.origin.cmp(&b.origin));
        Ok((bundled, accepted, broken))
    }

    fn build(root: Option<&Path>) -> Result<Self> {
        let mut installed = Vec::new();
        if let Some(root) = root {
            for (path, stem) in package_entries(root, true)? {
                let pkg = read_base(root, &path, &stem?)?;
                installed.push((pkg, path.display().to_string()));
            }
        }
        Self::assemble(root, package::bundled_set()?, installed)
    }

    /// The registry of the bundled set and the `installed` bases, validated.
    fn assemble(
        root: Option<&Path>,
        (bundled, bundled_overlays): package::BundledSet,
        installed: Vec<(Package, String)>,
    ) -> Result<Self> {
        let mut reg = Self {
            root: root.map(Path::to_path_buf),
            bases: Vec::new(),
            origins: Vec::new(),
            commands: Vec::new(),
            bundled_overlays,
        };
        for pkg in bundled {
            let origin = format!("procedures/{}", pkg.name);
            reg.add_base(pkg, Layer::Bundled, origin)?;
        }
        for (pkg, origin) in installed {
            reg.add_base(pkg, Layer::Installed, origin)?;
        }
        reg.validate_bases()?;
        for project in reg.bundled_projects() {
            check_overlays(&reg.bases, &reg.bundled_of(project))?;
        }
        Ok(reg)
    }

    /// The projects with bundled overlays, sorted, each once.
    pub fn bundled_projects(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self
            .bundled_overlays
            .iter()
            .filter_map(|(p, _)| match &p.kind {
                Kind::Overlay { project, .. } => Some(project.as_str()),
                Kind::Base => None,
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The bundled overlays of `project`, with their origins.
    fn bundled_of(&self, project: &str) -> Vec<(Package, String)> {
        self.bundled_overlays
            .iter()
            .filter(|(p, _)| matches!(&p.kind, Kind::Overlay { project: q, .. } if q == project))
            .cloned()
            .collect()
    }

    /// The checks that need every base loaded: dependencies, unused slots,
    /// and that every installed procedure resolves.
    fn validate_bases(&self) -> Result<()> {
        for (pkg, (_, origin)) in self.bases.iter().zip(&self.origins) {
            for used in &pkg.uses {
                if !self.bases.iter().any(|b| b.name == *used) {
                    bail!(
                        "{origin}: package `{}` uses `{used}`, which is not loaded: \
                         install `{used}` first",
                        pkg.name
                    );
                }
            }
        }
        for (pkg, (layer, origin)) in self.bases.iter().zip(&self.origins) {
            let unused = template::unused_slots(&self.bases, pkg).context(origin.clone())?;
            if !unused.is_empty() {
                bail!("{origin}: no procedure uses slots {unused:?}");
            }
            if *layer == Layer::Installed {
                resolve_all(&self.bases, &[], pkg, CHECK_PROJECT).context(origin.clone())?;
            }
        }
        Ok(())
    }

    /// Where each base came from, parallel to `packages()`.
    pub fn origins(&self) -> &[(Layer, String)] {
        &self.origins
    }

    /// Check overlay `candidate` as if installed in its project's folder,
    /// replacing any installed overlay of the same name there: it extends a
    /// loaded base, its values are slots of that base, it sets no slot another
    /// installed overlay of the project sets, and every procedure its values
    /// reach resolves with them. An installed overlay of the project that is
    /// itself broken is left out and returned, rather than blocking the check.
    pub fn check_overlay(&self, candidate: Package, origin: &str) -> Result<Vec<Broken>> {
        let Kind::Overlay { project, extends } = &candidate.kind else {
            bail!("{origin}: not an overlay");
        };
        let project = project.clone();
        let extends = extends.clone();
        let mut broken = Vec::new();
        let mut found =
            self.installed_overlays(&project, Some(&candidate.name), Some(&mut broken))?;
        found.push((candidate, origin.to_string()));
        check_overlays(&self.bases, &found)?;
        let overlays: Vec<Package> = found.into_iter().map(|(p, _)| p).collect();
        for pkg in &self.bases {
            if pkg.name == extends || pkg.uses.contains(&extends) {
                resolve_all(&self.bases, &overlays, pkg, &project)
                    .with_context(|| format!("{origin}: resolving `{}`", pkg.name))?;
            }
        }
        Ok(broken)
    }

    fn add_base(&mut self, pkg: Package, layer: Layer, origin: String) -> Result<()> {
        if let Some(i) = self.bases.iter().position(|p| p.name == pkg.name) {
            let other = self.origins.get(i).map_or("?", |(_, o)| o.as_str());
            bail!(
                "{origin}: package `{}` is already loaded from {other}",
                pkg.name
            );
        }
        // Each command is checked against the table as it stood before this
        // package: collisions within one package are the reader's check, and
        // the package is not in `bases` yet, so the table must not point at
        // it until every command has passed.
        let idx = self.bases.len();
        let mut replaced = Vec::new();
        let mut added = Vec::new();
        for (pi, proc) in pkg.procedures.iter().enumerate() {
            match self.placement(proc, layer, &origin)? {
                Some(slot) => replaced.push((slot, pi)),
                None => added.push(pi),
            }
        }
        for (slot, pi) in replaced {
            let Some(entry) = self.commands.get_mut(slot) else {
                bail!("{origin}: command table out of step at entry {slot}");
            };
            *entry = (idx, pi);
        }
        self.commands.extend(added.into_iter().map(|pi| (idx, pi)));
        self.bases.push(pkg);
        self.origins.push((layer, origin));
        Ok(())
    }

    /// Where `proc` goes in the command table: `Some(entry)` when it replaces
    /// a bundled command, `None` when it is new. A conflict is an error.
    fn placement(&self, proc: &Procedure, layer: Layer, origin: &str) -> Result<Option<usize>> {
        let shown = proc.command.join(" ");
        let mut replace = None;
        for (slot, &(bi, pi)) in self.commands.iter().enumerate() {
            let (Some(pkg), Some((other_layer, other_origin))) =
                (self.bases.get(bi), self.origins.get(bi))
            else {
                bail!("{origin}: command table out of step at entry {slot}");
            };
            let Some(other_proc) = pkg.procedures.get(pi) else {
                bail!("{origin}: command table out of step at entry {slot}");
            };
            let other = &other_proc.command;
            let n = other.len().min(proc.command.len());
            if other.get(..n) != proc.command.get(..n) {
                continue;
            }
            if *other == proc.command && layer == Layer::Installed && *other_layer == Layer::Bundled
            {
                replace = Some(slot);
                continue;
            }
            if *other == proc.command {
                bail!("{origin}: command `{shown}` is already claimed by {other_origin}");
            }
            bail!(
                "{origin}: command `{shown}` collides with `{}` of {other_origin}: one would \
                 shadow the other",
                other.join(" ")
            );
        }
        Ok(replace)
    }

    /// Every base package, bundled first.
    pub fn packages(&self) -> &[Package] {
        &self.bases
    }

    /// The commands in force, each with its package.
    pub fn procedures(&self) -> impl Iterator<Item = (&Package, &Procedure)> {
        self.commands.iter().filter_map(|&(bi, pi)| {
            let pkg = self.bases.get(bi)?;
            Some((pkg, pkg.procedures.get(pi)?))
        })
    }

    /// The overlays of `project`: those installed under its folder, else the
    /// bundled project file, else none. Each is checked against the bases.
    pub fn overlays_for(&self, project: &str) -> Result<Vec<Package>> {
        Ok(self
            .overlays_with_origins(project)?
            .into_iter()
            .map(|o| o.package)
            .collect())
    }

    /// `overlays_for`, with each overlay's layer and origin.
    /// `project` is looked up by its `overlay_key`.
    pub fn overlays_with_origins(&self, project: &str) -> Result<Vec<Overlay>> {
        let key = overlay_key(project);
        let mut found = self.installed_overlays(&key, None, None)?;
        let mut layer = Layer::Installed;
        if found.is_empty() {
            // Checked against the bases at load.
            found = self.bundled_of(&key);
            layer = Layer::Bundled;
        } else {
            check_overlays(&self.bases, &found)?;
        }
        Ok(found
            .into_iter()
            .map(|(package, origin)| Overlay {
                package,
                layer,
                origin,
            })
            .collect())
    }

    /// The projects with an overlay, bundled or installed, sorted, each once.
    /// An installed project folder counts whatever it holds.
    pub fn overlay_projects(&self) -> Result<Vec<String>> {
        let mut out: Vec<String> = self
            .bundled_projects()
            .into_iter()
            .map(str::to_string)
            .collect();
        if let Some(root) = &self.root {
            for (path, name) in entries(&root.join("projects"))? {
                if path.is_dir() {
                    out.push(name);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        Ok(out)
    }

    /// The overlays installed in `project`'s folder, read and placed but not
    /// yet checked against the bases, but for one named `skip`, which is
    /// passed over by its path's name before it is read, so a broken install
    /// can be replaced; none without a data root. With `lenient`, an entry
    /// that fails to read or is misplaced, and a stray file in `projects/`, is
    /// pushed there instead of failing.
    fn installed_overlays(
        &self,
        project: &str,
        skip: Option<&str>,
        mut lenient: Option<&mut Vec<Broken>>,
    ) -> Result<Vec<(Package, String)>> {
        let folder = folder_name(project)?;
        let Some(root) = &self.root else {
            return Ok(Vec::new());
        };
        let mut fail = |origin: &Path, error: anyhow::Error| match lenient.as_deref_mut() {
            Some(broken) => {
                broken.push(Broken {
                    origin: origin.display().to_string(),
                    error,
                });
                Ok(())
            }
            None => Err(error),
        };
        let dir = root.join("projects");
        // Every project folder must be a folder, though only ours is read.
        for (path, _) in entries(&dir)? {
            if !path.is_dir() {
                let e =
                    anyhow::anyhow!("{}: stray file, expected a project folder", path.display());
                fail(&path, e)?;
            }
        }
        let mut found = Vec::new();
        for (path, stem) in package_entries(&dir.join(folder), false)? {
            if let Ok(stem) = &stem
                && skip == Some(stem.as_str())
            {
                continue;
            }
            match stem.and_then(|stem| read_overlay(root, &path, &stem, project)) {
                Ok(pkg) => found.push((pkg, path.display().to_string())),
                Err(e) => fail(&path, e)?,
            }
        }
        Ok(found)
    }
}

/// Resolve every procedure of `pkg`, in every mode, for `project` through
/// `overlays`; resolution holds each document to `template::check_text`.
fn resolve_all(
    bases: &[Package],
    overlays: &[Package],
    pkg: &Package,
    project: &str,
) -> Result<()> {
    for proc in &pkg.procedures {
        let modes: Vec<Option<&str>> = match &proc.modes {
            None => vec![None],
            Some(m) => m.modes.keys().map(|k| Some(k.as_str())).collect(),
        };
        for mode in modes {
            let shown = match mode {
                Some(m) => format!("{} {m}", proc.command.join(" ")),
                None => proc.command.join(" "),
            };
            template::resolve(bases, overlays, pkg, proc, mode, project)
                .with_context(|| format!("`{shown}` does not resolve"))?;
        }
    }
    Ok(())
}

/// Each overlay extends a loaded base, fills only that base's slots, and no
/// two set the same slot of the same base.
fn check_overlays(bases: &[Package], overlays: &[(Package, String)]) -> Result<()> {
    let mut set: Vec<(&str, &str, &str)> = Vec::new();
    for (pkg, origin) in overlays {
        let Kind::Overlay { extends, .. } = &pkg.kind else {
            bail!("{origin}: not an overlay");
        };
        let Some(base) = bases.iter().find(|b| b.name == *extends) else {
            bail!("{origin}: extends `{extends}`, which is not loaded");
        };
        for (slot, _) in &pkg.values {
            if !base.slots.contains_key(slot) {
                bail!("{origin}: `{extends}` declares no slot for section `# {slot}`");
            }
            if let Some((_, _, other)) = set
                .iter()
                .find(|(e, s, _)| *e == extends.as_str() && *s == slot.as_str())
            {
                bail!("{origin}: slot `{slot}` of `{extends}` is already set by {other}");
            }
            set.push((extends.as_str(), slot.as_str(), origin.as_str()));
        }
    }
    Ok(())
}

/// A project name as one path component, so it cannot reach outside the
/// projects folder.
fn folder_name(project: &str) -> Result<&str> {
    let mut comps = Path::new(project).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) if !project.contains('/') => Ok(project),
        _ => bail!("project name `{project}` cannot name a folder"),
    }
}

/// The entries of `dir`, sorted, with their UTF-8 names; none when it is
/// missing.
fn entries(dir: &Path) -> Result<Vec<(PathBuf, String)>> {
    let listing = match std::fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).with_context(|| format!("listing {}", dir.display())),
    };
    let mut out = Vec::new();
    for entry in listing {
        let path = entry
            .with_context(|| format!("listing {}", dir.display()))?
            .path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            bail!("{}: name is not UTF-8", path.display());
        };
        let name = name.to_string();
        out.push((path, name));
    }
    out.sort();
    Ok(out)
}

/// The packages in `dir`, as (path, the name its path gives it, or why it is
/// not a package). With `skip_projects`, the `projects` folder is passed over
/// as the overlay tree. Only failing to list `dir` itself is an error here, so
/// a lenient caller can set a stray entry aside like a broken package.
fn package_entries(dir: &Path, skip_projects: bool) -> Result<Vec<(PathBuf, Result<String>)>> {
    let mut out = Vec::new();
    for (path, name) in entries(dir)? {
        // Follows symlinks, so a package may be linked in from a checkout.
        let is_dir = path.is_dir();
        if skip_projects && name == "projects" {
            if !is_dir {
                let e = anyhow::anyhow!(
                    "{}: stray file, expected the overlay folder",
                    path.display()
                );
                out.push((path, Err(e)));
            }
            continue;
        }
        let stem = if is_dir {
            Ok(name)
        } else if let Some(stem) = name.strip_suffix(".tar")
            && path.is_file()
        {
            Ok(stem.to_string())
        } else {
            Err(anyhow::anyhow!(
                "{}: stray file, expected a package directory or .tar",
                path.display()
            ))
        };
        out.push((path, stem));
    }
    Ok(out)
}

/// Read the overlay installed at `path` in `project`'s folder under `root`.
fn read_overlay(root: &Path, path: &Path, stem: &str, project: &str) -> Result<Package> {
    let pkg = read_named(path, stem)?;
    match &pkg.kind {
        Kind::Overlay { project: p, .. } if p == project => Ok(pkg),
        Kind::Overlay { project: p, .. } => bail!(
            "{}: overlay is for project `{p}`, but sits in the folder of `{project}`",
            path.display()
        ),
        Kind::Base => bail!(
            "{}: a base package belongs directly under {}",
            path.display(),
            root.display()
        ),
    }
}

/// Read the base package installed at `path` under `root`.
fn read_base(root: &Path, path: &Path, stem: &str) -> Result<Package> {
    let pkg = read_named(path, stem)?;
    if !matches!(pkg.kind, Kind::Base) {
        bail!(
            "{}: an overlay belongs under {}",
            path.display(),
            root.join("projects").join("<project>").display()
        );
    }
    Ok(pkg)
}

/// Read the package at `path`, which its path names `stem`.
fn read_named(path: &Path, stem: &str) -> Result<Package> {
    let pkg = package::read(path)?;
    if pkg.name != stem {
        bail!(
            "{}: package is named `{}`, but its path names it `{stem}`",
            path.display(),
            pkg.name
        );
    }
    Ok(pkg)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A fresh, empty fixture root under the crate's target dir, never /tmp.
    pub(crate) fn fixture_root(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("registry-test")
            .join(name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("clear a previous run");
        }
        std::fs::create_dir_all(&dir).expect("mkdir fixture root");
        dir
    }

    /// Write `files` as a package directory at `dir`.
    pub(crate) fn write_dir(dir: &Path, files: &[(&str, &str)]) {
        for (rel, text) in files {
            let path = dir.join(rel);
            std::fs::create_dir_all(path.parent().expect("has parent")).expect("mkdir");
            std::fs::write(path, text).expect("write");
        }
    }

    /// Write `files` as an uncompressed tar at `path`.
    pub(crate) fn write_tar(path: &Path, files: &[(&str, &str)]) {
        std::fs::create_dir_all(path.parent().expect("has parent")).expect("mkdir");
        let mut b = tar::Builder::new(Vec::new());
        for (rel, text) in files {
            let mut h = tar::Header::new_ustar();
            h.set_size(text.len() as u64);
            h.set_mode(0o644);
            h.set_entry_type(tar::EntryType::Regular);
            h.set_cksum();
            b.append_data(&mut h, rel, text.as_bytes()).expect("append");
        }
        std::fs::write(path, b.into_inner().expect("finish tar")).expect("write tar");
    }

    pub(crate) fn overlay_toml(name: &str, project: &str, extends: &str) -> String {
        format!(
            "format = 1\n[package]\nname = \"{name}\"\nkind = \"overlay\"\n\
             project = \"{project}\"\nextends = \"{extends}\"\n"
        )
    }

    pub(crate) fn base_toml(name: &str, command: &str) -> String {
        let words: Vec<String> = command.split(' ').map(|w| format!("\"{w}\"")).collect();
        format!(
            "format = 1\n[package]\nname = \"{name}\"\nkind = \"base\"\n\n\
             [[procedure]]\ncommand = [{}]\nsource = \"main.md\"\nsummary = \"Fixture.\"\n\n\
             [slots.knob]\ndefault = \"knob-default\"\ndoc = \"A knob.\"\n",
            words.join(", ")
        )
    }

    /// A base package directory `name` under `root` with one command.
    pub(crate) fn add_base(root: &Path, name: &str, command: &str, body: &str) {
        write_dir(
            &root.join(name),
            &[
                ("package.toml", &base_toml(name, command)),
                ("main.md", body),
            ],
        );
    }

    fn load_err(root: &Path) -> String {
        format!("{:#}", Registry::load(root).expect_err("should be refused"))
    }

    fn overlay_err(root: &Path, project: &str) -> String {
        let reg = Registry::load(root).expect("bases load");
        format!(
            "{:#}",
            reg.overlays_for(project).expect_err("should be refused")
        )
    }

    fn emit(reg: &Registry, command: &str, project: &str) -> String {
        let words: Vec<String> = command.split(' ').map(str::to_string).collect();
        let (pkg, proc) = reg
            .procedures()
            .find(|(_, p)| p.command == words)
            .expect("command in force");
        let overlays = reg.overlays_for(project).expect("overlays load");
        template::resolve(reg.packages(), &overlays, pkg, proc, None, project).expect("resolves")
    }

    #[test]
    fn a_missing_root_is_empty() {
        let root = fixture_root("missing").join("nope");
        let reg = Registry::load(&root).expect("loads");
        assert_eq!(reg.packages().len(), package::bundled().expect("b").len());
        assert!(reg.overlays_for("nobody").expect("none").is_empty());
    }

    #[test]
    fn an_installed_overlay_changes_the_gate() {
        let root = fixture_root("overlay-gate");
        let plain = emit(
            &Registry::load(&root).expect("loads"),
            "resolve waves",
            "fx",
        );
        assert!(!plain.contains("FIXTURE-GATE"));
        write_tar(
            &root.join("projects/fx/fx-core.tar"),
            &[
                ("package.toml", &overlay_toml("fx-core", "fx", "core")),
                ("values.md", "# gate\nFIXTURE-GATE runs here.\n"),
            ],
        );
        let reg = Registry::load(&root).expect("loads");
        assert!(emit(&reg, "resolve waves", "fx").contains("FIXTURE-GATE runs here."));
    }

    #[test]
    fn an_installed_overlay_replaces_the_bundled_one() {
        let root = fixture_root("overlay-replace");
        let reg = Registry::load(&root).expect("loads");
        let bundled = reg.overlays_for("piners").expect("bundled");
        assert_eq!(bundled.len(), 1);
        assert!(bundled[0].values.iter().any(|(s, _)| s == "scout"));
        write_dir(
            &root.join("projects/piners/mine"),
            &[
                ("package.toml", &overlay_toml("mine", "piners", "core")),
                ("values.md", "# gate\nmine\n"),
            ],
        );
        let got = reg.overlays_for("piners").expect("installed");
        assert_eq!(got.len(), 1);
        assert_eq!(
            got[0].values,
            vec![("gate".to_string(), "mine".to_string())]
        );
    }

    #[test]
    fn an_installed_base_adds_a_command() {
        let root = fixture_root("base-add");
        add_base(
            &root,
            "extra",
            "tidy",
            "Tidy {{PROJECT}}: {{PROJECT_KNOB}}.",
        );
        let reg = Registry::load(&root).expect("loads");
        assert_eq!(emit(&reg, "tidy", "fx"), "Tidy fx: knob-default.");
        assert!(reg.procedures().any(|(_, p)| p.command == ["spar"]));
        write_dir(
            &root.join("projects/fx/knobs"),
            &[
                ("package.toml", &overlay_toml("knobs", "fx", "extra")),
                ("values.md", "# knob\nturned\n"),
            ],
        );
        assert_eq!(emit(&reg, "tidy", "fx"), "Tidy fx: turned.");
    }

    #[test]
    fn an_installed_base_replaces_a_bundled_command() {
        let root = fixture_root("base-replace");
        add_base(&root, "myspar", "spar", "My spar {{PROJECT_KNOB}}.");
        let reg = Registry::load(&root).expect("loads");
        let spars: Vec<_> = reg
            .procedures()
            .filter(|(_, p)| p.command == ["spar"])
            .collect();
        assert_eq!(spars.len(), 1);
        assert_eq!(spars[0].0.name, "myspar");
        assert_eq!(emit(&reg, "spar", "fx"), "My spar knob-default.");
    }

    #[test]
    fn command_conflicts_are_refused() {
        let root = fixture_root("dup-command");
        add_base(&root, "one", "spar", "{{PROJECT_KNOB}}");
        add_base(&root, "two", "spar", "{{PROJECT_KNOB}}");
        let e = load_err(&root);
        assert!(e.contains("two") && e.contains("already claimed"), "{e}");

        let root = fixture_root("prefix-command");
        add_base(&root, "pre", "resolve", "{{PROJECT_KNOB}}");
        let e = load_err(&root);
        assert!(e.contains("pre") && e.contains("collides"), "{e}");

        let root = fixture_root("prefix-installed");
        add_base(&root, "a", "tidy", "{{PROJECT_KNOB}}");
        add_base(&root, "b", "tidy up", "{{PROJECT_KNOB}}");
        let e = load_err(&root);
        assert!(e.contains("/b") && e.contains("collides"), "{e}");
    }

    #[test]
    fn names_must_match_paths() {
        let root = fixture_root("base-name");
        write_dir(
            &root.join("wrong"),
            &[
                ("package.toml", &base_toml("right", "tidy")),
                ("main.md", "{{PROJECT_KNOB}}"),
            ],
        );
        let e = load_err(&root);
        assert!(e.contains("wrong") && e.contains("named `right`"), "{e}");

        let root = fixture_root("overlay-name");
        write_dir(
            &root.join("projects/fx/wrong"),
            &[
                ("package.toml", &overlay_toml("right", "fx", "core")),
                ("values.md", "# gate\nx\n"),
            ],
        );
        let e = overlay_err(&root, "fx");
        assert!(e.contains("wrong") && e.contains("named `right`"), "{e}");
    }

    #[test]
    fn an_overlay_project_must_match_its_folder() {
        let root = fixture_root("overlay-project");
        write_dir(
            &root.join("projects/fx/o"),
            &[
                ("package.toml", &overlay_toml("o", "other", "core")),
                ("values.md", "# gate\nx\n"),
            ],
        );
        let e = overlay_err(&root, "fx");
        assert!(e.contains("projects/fx/o") && e.contains("`other`"), "{e}");
        // Another project's folder is not read at all.
        Registry::load(&root)
            .expect("loads")
            .overlays_for("else")
            .expect("not read");
    }

    #[test]
    fn misplaced_kinds_are_refused() {
        let root = fixture_root("overlay-at-root");
        write_dir(
            &root.join("o"),
            &[
                ("package.toml", &overlay_toml("o", "fx", "core")),
                ("values.md", "# gate\nx\n"),
            ],
        );
        assert!(load_err(&root).contains("an overlay belongs under"));

        let root = fixture_root("base-in-projects");
        add_base(&root.join("projects/fx"), "b", "tidy", "{{PROJECT_KNOB}}");
        let e = overlay_err(&root, "fx");
        assert!(
            e.contains("projects/fx/b") && e.contains("base package"),
            "{e}"
        );
    }

    #[test]
    fn stray_files_are_refused() {
        let root = fixture_root("stray-root");
        write_dir(&root, &[("notes.md", "x")]);
        let e = load_err(&root);
        assert!(e.contains("notes.md") && e.contains("stray"), "{e}");

        let root = fixture_root("stray-projects");
        write_dir(&root, &[("projects/readme.md", "x")]);
        let e = overlay_err(&root, "fx");
        assert!(e.contains("readme.md") && e.contains("stray"), "{e}");

        let root = fixture_root("stray-project-folder");
        write_dir(&root, &[("projects/fx/values.md", "x")]);
        let e = overlay_err(&root, "fx");
        assert!(e.contains("values.md") && e.contains("stray"), "{e}");
    }

    #[test]
    fn overlay_slot_errors_are_refused() {
        let root = fixture_root("overlay-unknown-slot");
        write_dir(
            &root.join("projects/fx/o"),
            &[
                ("package.toml", &overlay_toml("o", "fx", "core")),
                ("values.md", "# nope\nx\n"),
            ],
        );
        let e = overlay_err(&root, "fx");
        assert!(e.contains("projects/fx/o") && e.contains("# nope"), "{e}");

        let root = fixture_root("overlay-missing-base");
        write_dir(
            &root.join("projects/fx/o"),
            &[
                ("package.toml", &overlay_toml("o", "fx", "ghost")),
                ("values.md", "# gate\nx\n"),
            ],
        );
        let e = overlay_err(&root, "fx");
        assert!(
            e.contains("projects/fx/o") && e.contains("not loaded"),
            "{e}"
        );

        let root = fixture_root("overlay-same-slot");
        for name in ["a", "b"] {
            write_dir(
                &root.join("projects/fx").join(name),
                &[
                    ("package.toml", &overlay_toml(name, "fx", "core")),
                    ("values.md", "# gate\nx\n"),
                ],
            );
        }
        let e = overlay_err(&root, "fx");
        assert!(
            e.contains("projects/fx/b") && e.contains("already set"),
            "{e}"
        );
    }

    #[test]
    fn an_unused_slot_is_refused_at_load() {
        let root = fixture_root("unused-slot");
        add_base(&root, "lazy", "tidy", "No knob here.");
        let e = load_err(&root);
        assert!(e.contains("lazy") && e.contains("knob"), "{e}");
    }

    #[test]
    fn a_missing_dependency_is_named() {
        let root = fixture_root("missing-uses");
        let toml = base_toml("needy", "tidy")
            .replace("kind = \"base\"\n", "kind = \"base\"\nuses = [\"ghost\"]\n");
        write_dir(
            &root.join("needy"),
            &[("package.toml", &toml), ("main.md", "{{PROJECT_KNOB}}")],
        );
        let e = load_err(&root);
        assert!(
            e.contains("`needy` uses `ghost`") && e.contains("not loaded"),
            "{e}"
        );
    }

    /// An overlay carries a project's own prose in any language; what it may
    /// not carry is a control character, refused both when it is checked and
    /// when a document it reaches is emitted, so an overlay placed by hand
    /// rather than installed is held to the same rule.
    #[test]
    fn an_overlay_may_carry_utf8_but_no_control_characters() {
        let root = fixture_root("overlay-utf8");
        let dir = root.join("projects/fx/words");
        write_dir(
            &dir,
            &[
                ("package.toml", &overlay_toml("words", "fx", "core")),
                (
                    "values.md",
                    "# gate\nSvar \u{e6}rlig: \"bl\u{e5}b\u{e6}r\u{f8}l\".\n",
                ),
            ],
        );
        let reg = Registry::load(&root).expect("loads");
        let pkg = package::read(&dir).expect("reads");
        reg.check_overlay(pkg, "words")
            .expect("utf-8 prose passes check");
        assert!(emit(&reg, "resolve waves", "fx").contains("bl\u{e5}b\u{e6}r\u{f8}l"));

        for (name, bad) in [
            ("esc", "\u{1b}[2J"),
            ("csi", "\u{9b}2J"),
            ("bidi", "\u{202e}x"),
        ] {
            let root = fixture_root(&format!("overlay-{name}"));
            let dir = root.join("projects/fx/words");
            write_dir(
                &dir,
                &[
                    ("package.toml", &overlay_toml("words", "fx", "core")),
                    ("values.md", &format!("# gate\nok {bad}\n")),
                ],
            );
            let reg = Registry::load(&root).expect("loads");
            let pkg = package::read(&dir).expect("reads");
            let e = format!("{:#}", reg.check_overlay(pkg, "words").expect_err(name));
            assert!(e.contains("refused character"), "{name}: {e}");
            let overlays = reg.overlays_for("fx").expect("placed by hand, still read");
            let (pkg, proc) = reg
                .procedures()
                .find(|(_, p)| p.command == ["resolve", "waves"])
                .expect("command");
            let e = template::resolve(reg.packages(), &overlays, pkg, proc, None, "fx")
                .expect_err("emit refuses it");
            assert!(
                format!("{e:#}").contains("refused character"),
                "{name}: {e:#}"
            );
        }
    }

    #[test]
    fn a_summary_with_a_control_character_is_refused() {
        let root = fixture_root("summary-esc");
        let toml = base_toml("loud", "tidy").replace("Fixture.", "Fix\\u001b[31mture.");
        write_dir(
            &root.join("loud"),
            &[("package.toml", &toml), ("main.md", "{{PROJECT_KNOB}}")],
        );
        let e = load_err(&root);
        assert!(
            e.contains("summary") && e.contains("refused character"),
            "{e}"
        );
    }

    #[test]
    fn an_installed_base_must_resolve() {
        let root = fixture_root("unresolved");
        add_base(&root, "broken", "tidy", "{{PROJECT_KNOB}} {{STRAY}}");
        let e = load_err(&root);
        assert!(e.contains("broken") && e.contains("STRAY"), "{e}");
    }

    /// Every bundled overlay is held to what `check` holds an installed one
    /// to: every procedure its values reach resolves, in every mode, under the
    /// character policy.
    #[test]
    fn every_bundled_overlay_resolves() {
        let reg = Registry::bundled_only().expect("loads");
        let projects = reg.bundled_projects();
        assert!(projects.contains(&"piners"), "{projects:?}");
        for project in projects {
            let overlays = reg.overlays_for(project).expect("bundled overlays");
            assert!(!overlays.is_empty(), "{project}");
            for o in &overlays {
                let Kind::Overlay { extends, .. } = &o.kind else {
                    panic!("{project}: {} is not an overlay", o.name);
                };
                for pkg in reg.packages() {
                    if pkg.name == *extends || pkg.uses.contains(extends) {
                        resolve_all(reg.packages(), &overlays, pkg, project)
                            .unwrap_or_else(|e| panic!("{project}: {e:#}"));
                    }
                }
            }
        }
    }

    #[test]
    fn bundled_only_has_no_installed_overlays() {
        let reg = Registry::bundled_only().expect("loads");
        assert_eq!(reg.overlays_for("piners").expect("bundled").len(), 1);
    }

    #[test]
    fn a_duplicate_package_name_is_refused() {
        let root = fixture_root("dup-name");
        add_base(&root, "core", "tidy", "{{PROJECT_KNOB}}");
        let e = load_err(&root);
        assert!(e.contains("already loaded from procedures/core"), "{e}");
    }

    #[test]
    fn overlays_are_found_by_the_lower_cased_name() {
        let root = fixture_root("overlay-case");
        let reg = Registry::load(&root).expect("loads");
        assert_eq!(reg.overlays_for("Piners").expect("bundled").len(), 1);
        write_dir(
            &root.join("projects/fx/o"),
            &[
                ("package.toml", &overlay_toml("o", "fx", "core")),
                ("values.md", "# gate\nx\n"),
            ],
        );
        assert_eq!(reg.overlays_for("FX").expect("installed").len(), 1);
        let projects = reg.overlay_projects().expect("lists");
        assert!(projects.iter().any(|p| p == "fx"), "{projects:?}");
        assert!(projects.iter().any(|p| p == "piners"), "{projects:?}");
    }

    #[test]
    fn a_project_name_cannot_climb_out() {
        let root = fixture_root("climb");
        let reg = Registry::load(&root).expect("loads");
        for bad in ["..", "a/b", "/abs", "."] {
            reg.overlays_for(bad).expect_err(bad);
        }
    }
}
