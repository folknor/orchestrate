// The builtins that manage packages rather than emit them: `check` validates a
// package as the registry would were it installed, `install` checks and then
// places it under the data root, and `list` shows what is loaded and what the
// current project's overlay fills.
//
// `check` and `install` read a package once and act on what they read: a tar
// is validated from its bytes and those same bytes are written, and a
// directory is validated from its files and those same files are written, so a
// package cannot change between the check and the copy.
//
// Install is atomic per form: the package is written under a dot-prefixed
// temporary name in the destination directory and renamed into place. A name
// never exists twice: without `--force` any install of the name, tar or
// directory, is refused; with it, both are removed as the new one goes in.
// The install being replaced is never read, so a broken one can be fixed by
// installing over it.

use crate::package::{self, Files, Kind, Package};
use crate::registry::{Broken, Registry};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

/// A package as read from the path given, with the bytes to install.
struct Input {
    package: Package,
    payload: Payload,
}

enum Payload {
    Tar(Vec<u8>),
    Dir(Files),
}

fn read_input(path: &Path) -> Result<Input> {
    let meta = std::fs::metadata(path).with_context(|| format!("reading {}", path.display()))?;
    let (files, payload) = if meta.is_dir() {
        let files = package::read_files(path)?;
        (files.clone(), Payload::Dir(files))
    } else {
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let files = package::files_from_tar(&bytes)
            .with_context(|| format!("package tar {}", path.display()))?;
        (files, Payload::Tar(bytes))
    };
    let package = package::parse(files).with_context(|| format!("package {}", path.display()))?;
    Ok(Input { package, payload })
}

/// Validate `input` against the packages under `root` as if it were
/// installed there. Installed packages that do not load are left out of the
/// check rather than blocking it, and each is named on stderr.
fn validate(root: &Path, input: &Input, origin: &str) -> Result<()> {
    let pkg = input.package.clone();
    let mut broken = match &pkg.kind {
        Kind::Base => Registry::with_candidate(root, pkg, origin.to_string())?.1,
        Kind::Overlay { .. } => {
            let (registry, mut broken) = Registry::load_lenient(root)?;
            broken.extend(registry.check_overlay(pkg, origin)?);
            broken
        }
    };
    broken.sort_by(|a, b| a.origin.cmp(&b.origin));
    for b in &broken {
        eprintln!(
            "orchestrate: skipped broken install {}: {:#}",
            b.origin, b.error
        );
    }
    Ok(())
}

/// One line naming a package: kind, name and version.
fn describe(pkg: &Package) -> String {
    let version = pkg
        .version
        .as_ref()
        .map_or_else(String::new, |v| format!(" {v}"));
    match &pkg.kind {
        Kind::Base => format!("base `{}`{version}", pkg.name),
        Kind::Overlay { project, extends } => format!(
            "overlay `{}`{version} for project `{project}`, extending `{extends}`",
            pkg.name
        ),
    }
}

/// `orchestrate check PATH`: the one-line verdict on success.
pub fn check(root: &Path, path: &Path) -> Result<String> {
    let input = read_input(path)?;
    validate(root, &input, &path.display().to_string())?;
    Ok(format!(
        "ok: {} at {}",
        describe(&input.package),
        path.display()
    ))
}

/// `orchestrate install PATH [--force]`: where the package went.
pub fn install(root: &Path, path: &Path, force: bool) -> Result<PathBuf> {
    let input = read_input(path)?;
    validate(root, &input, &path.display().to_string())?;
    let name = &input.package.name;
    let parent = match &input.package.kind {
        Kind::Base => root.to_path_buf(),
        Kind::Overlay { project, .. } => root.join("projects").join(project),
    };
    let as_dir = parent.join(name);
    let as_tar = parent.join(format!("{name}.tar"));
    let existing: Vec<&PathBuf> = [&as_dir, &as_tar]
        .into_iter()
        .filter(|p| p.symlink_metadata().is_ok())
        .collect();
    if !force && let Some(first) = existing.first() {
        bail!(
            "{name} is already installed at {}: pass --force to replace it",
            first.display()
        );
    }
    std::fs::create_dir_all(&parent).with_context(|| format!("creating {}", parent.display()))?;
    let pid = std::process::id();
    let temp = parent.join(format!(".{name}.install-{pid}"));
    let (written, dest) = match &input.payload {
        Payload::Tar(bytes) => (
            std::fs::write(&temp, bytes).with_context(|| format!("writing {}", temp.display())),
            &as_tar,
        ),
        Payload::Dir(files) => (write_files(&temp, files), &as_dir),
    };
    if let Err(e) = written {
        return Err(match remove(&temp) {
            Ok(()) => e,
            Err(cleanup) => e.context(format!("and cleaning up failed: {cleanup:#}")),
        });
    }
    // The other form goes first, so the name never exists twice.
    for old in &existing {
        if old.as_path() != dest.as_path() {
            remove(old)?;
        }
    }
    let into_place = |temp: &Path| {
        std::fs::rename(temp, dest)
            .with_context(|| format!("renaming {} to {}", temp.display(), dest.display()))
    };
    match dest.symlink_metadata() {
        Ok(meta) if meta.is_dir() => {
            // A directory cannot be renamed over: move the old one aside.
            let aside = parent.join(format!(".{name}.old-{pid}"));
            std::fs::rename(dest, &aside)
                .with_context(|| format!("moving {} aside", dest.display()))?;
            into_place(temp.as_path())?;
            remove(&aside)?;
        }
        // A directory cannot replace a file by rename either.
        Ok(_) if matches!(input.payload, Payload::Dir(_)) => {
            remove(dest)?;
            into_place(temp.as_path())?;
        }
        // A file renamed over a file replaces it atomically.
        _ => into_place(temp.as_path())?,
    }
    Ok(dest.clone())
}

fn write_files(dir: &Path, files: &Files) -> Result<()> {
    for (rel, text) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(())
}

/// Remove a file, symlink or directory tree.
fn remove(path: &Path) -> Result<()> {
    let is_dir = path.symlink_metadata().is_ok_and(|m| m.is_dir());
    let removed = if is_dir {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    removed.with_context(|| format!("removing {}", path.display()))
}

/// `orchestrate list`: every package, then the project's overlay. `project`
/// is the project, or why it could not be determined.
/// Installed packages the registry left out as broken are listed with their
/// errors, as is an overlay set that fails to load, rather than failing the
/// listing.
pub fn list(registry: &Registry, broken: &[Broken], project: Result<String>) -> Result<String> {
    let mut out = String::from("packages:\n");
    for (pkg, (layer, origin)) in registry.packages().iter().zip(registry.origins()) {
        out.push_str(&format!(
            "  {} ({}) {origin}\n",
            describe(pkg),
            layer.label()
        ));
        for proc in &pkg.procedures {
            let mut line = proc.command.join(" ");
            if let Some(modes) = &proc.modes {
                let names: Vec<&str> = modes.modes.keys().map(String::as_str).collect();
                line.push_str(&format!(" MODE: {}", names.join(", ")));
            }
            let in_force = registry
                .procedures()
                .find(|(_, p)| p.command == proc.command);
            if let Some((by, p)) = in_force
                && !std::ptr::eq(p, proc)
            {
                line.push_str(&format!(" (replaced by `{}`)", by.name));
            }
            out.push_str(&format!("    {line}\n"));
        }
    }
    for b in broken {
        out.push_str(&format!(
            "  broken (installed) {}\n    {:#}\n",
            b.origin, b.error
        ));
    }
    let project = match project {
        Ok(project) => project,
        Err(e) => {
            out.push_str(&format!("project: cannot be determined ({e:#})\n"));
            return Ok(out);
        }
    };
    out.push_str(&format!("project: {project}\n"));
    let overlays = match registry.overlays_with_origins(&project) {
        Ok(overlays) => overlays,
        Err(e) => {
            out.push_str(&format!("  broken overlay: {e:#}\n"));
            return Ok(out);
        }
    };
    if overlays.is_empty() {
        out.push_str("  no overlay\n");
    }
    for o in overlays {
        out.push_str(&format!(
            "  {} ({}) {}\n",
            describe(&o.package),
            o.layer.label(),
            o.origin
        ));
        if o.package.values.is_empty() {
            out.push_str("    fills no slots\n");
        }
        // Each filled slot with its doc from the base the overlay extends.
        let base = match &o.package.kind {
            Kind::Overlay { extends, .. } => {
                registry.packages().iter().find(|b| b.name == *extends)
            }
            Kind::Base => None,
        };
        for (slot, _) in &o.package.values {
            match base.and_then(|b| b.slots.get(slot)) {
                Some(s) if !s.doc.is_empty() => {
                    out.push_str(&format!("    {slot}: {}\n", s.doc.trim()));
                }
                _ => out.push_str(&format!("    {slot}\n")),
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::tests::{
        add_base, base_toml, fixture_root, overlay_toml, write_dir, write_tar,
    };

    fn base_files(name: &str, command: &str) -> Vec<(&'static str, String)> {
        vec![
            ("package.toml", base_toml(name, command)),
            ("main.md", "Run {{PROJECT}}: {{PROJECT_KNOB}}.".to_string()),
        ]
    }

    fn put_dir(dir: &Path, files: &[(&str, String)]) {
        let refs: Vec<(&str, &str)> = files.iter().map(|(p, t)| (*p, t.as_str())).collect();
        write_dir(dir, &refs);
    }

    fn put_tar(path: &Path, files: &[(&str, String)]) {
        let refs: Vec<(&str, &str)> = files.iter().map(|(p, t)| (*p, t.as_str())).collect();
        write_tar(path, &refs);
    }

    fn overlay_files(name: &str, project: &str, extends: &str) -> Vec<(&'static str, String)> {
        vec![
            ("package.toml", overlay_toml(name, project, extends)),
            ("values.md", "# knob\nturned\n".to_string()),
        ]
    }

    #[test]
    fn check_passes_a_good_base_and_overlay() {
        let fx = fixture_root("admin-check-ok");
        let root = fx.join("root");
        let src = fx.join("src");
        put_dir(&src.join("tidy"), &base_files("tidy", "tidy"));
        let ok = check(&root, &src.join("tidy")).expect("base passes");
        assert!(ok.starts_with("ok: base `tidy`"), "{ok}");
        assert!(!ok.contains('\n'));

        // An overlay of an installed base.
        install(&root, &src.join("tidy"), false).expect("installs");
        put_tar(&src.join("o.tar"), &overlay_files("o", "fx", "tidy"));
        let ok = check(&root, &src.join("o.tar")).expect("overlay passes");
        assert!(ok.starts_with("ok: overlay `o`"), "{ok}");
    }

    #[test]
    fn check_refuses_bad_bases() {
        let fx = fixture_root("admin-check-bad-base");
        let root = fx.join("root");
        let src = fx.join("src");

        let unused = src.join("unused");
        put_dir(
            &unused,
            &[
                ("package.toml", base_toml("unused", "tidy")),
                ("main.md", "No knob.".to_string()),
            ],
        );
        let e = format!("{:#}", check(&root, &unused).expect_err("unused slot"));
        assert!(e.contains("knob"), "{e}");

        let clash = src.join("clash");
        put_dir(&clash, &base_files("clash", "resolve"));
        let e = format!("{:#}", check(&root, &clash).expect_err("prefix clash"));
        assert!(e.contains("collides"), "{e}");

        let token = src.join("token");
        put_dir(
            &token,
            &[
                ("package.toml", base_toml("token", "tidy")),
                ("main.md", "{{PROJECT_KNOB}} {{NOPE}}".to_string()),
            ],
        );
        let e = format!("{:#}", check(&root, &token).expect_err("leftover token"));
        assert!(e.contains("NOPE") && e.contains("does not resolve"), "{e}");

        let dep = src.join("dep");
        let toml = base_toml("dep", "tidy")
            .replace("kind = \"base\"\n", "kind = \"base\"\nuses = [\"ghost\"]\n");
        put_dir(
            &dep,
            &[
                ("package.toml", toml),
                ("main.md", "{{PROJECT_KNOB}}".to_string()),
            ],
        );
        let e = format!("{:#}", check(&root, &dep).expect_err("missing dep"));
        assert!(
            e.contains("`dep` uses `ghost`") && e.contains("not loaded"),
            "{e}"
        );
    }

    #[test]
    fn check_refuses_bad_overlays() {
        let fx = fixture_root("admin-check-bad-overlay");
        let root = fx.join("root");
        let src = fx.join("src");

        put_dir(&src.join("ghost"), &overlay_files("ghost", "fx", "ghost"));
        let e = format!(
            "{:#}",
            check(&root, &src.join("ghost")).expect_err("no base")
        );
        assert!(e.contains("not loaded"), "{e}");

        put_dir(&src.join("slot"), &overlay_files("slot", "fx", "core"));
        let e = format!(
            "{:#}",
            check(&root, &src.join("slot")).expect_err("no slot")
        );
        assert!(e.contains("# knob"), "{e}");

        // Two overlays of one project setting one slot; the same name is a
        // replacement instead.
        let one = src.join("one");
        put_dir(
            &one,
            &[
                ("package.toml", overlay_toml("one", "fx", "core")),
                ("values.md", "# gate\nx\n".to_string()),
            ],
        );
        install(&root, &one, false).expect("installs");
        check(&root, &one).expect("replacing itself is fine");
        let two = src.join("two");
        put_dir(
            &two,
            &[
                ("package.toml", overlay_toml("two", "fx", "core")),
                ("values.md", "# gate\ny\n".to_string()),
            ],
        );
        let e = format!("{:#}", check(&root, &two).expect_err("same slot"));
        assert!(e.contains("already set"), "{e}");
    }

    #[test]
    fn a_base_replaces_its_installed_namesake_in_check() {
        let fx = fixture_root("admin-check-replace");
        let root = fx.join("root");
        add_base(&root, "tidy", "tidy", "{{PROJECT_KNOB}}");
        let src = fx.join("src");
        put_dir(&src.join("tidy"), &base_files("tidy", "tidy"));
        check(&root, &src.join("tidy")).expect("a replacement, not a duplicate");
    }

    #[test]
    fn install_places_tar_and_dir_forms() {
        let fx = fixture_root("admin-install-forms");
        let root = fx.join("root");
        let src = fx.join("src");
        put_tar(&src.join("t.tar"), &base_files("t", "tee"));
        let got = install(&root, &src.join("t.tar"), false).expect("tar installs");
        assert_eq!(got, root.join("t.tar"));
        assert!(got.is_file());

        put_dir(&src.join("d"), &base_files("d", "dee"));
        let got = install(&root, &src.join("d"), false).expect("dir installs");
        assert_eq!(got, root.join("d"));
        assert!(got.join("package.toml").is_file());

        put_dir(&src.join("o"), &overlay_files("o", "fx", "d"));
        let got = install(&root, &src.join("o"), false).expect("overlay installs");
        assert_eq!(got, root.join("projects/fx/o"));

        let reg = Registry::load(&root).expect("loads");
        assert!(reg.procedures().any(|(_, p)| p.command == ["tee"]));
        assert!(reg.procedures().any(|(_, p)| p.command == ["dee"]));
        assert_eq!(reg.overlays_for("fx").expect("overlay").len(), 1);
        // No temporary is left behind.
        let names: Vec<_> = std::fs::read_dir(&root)
            .expect("list")
            .filter_map(Result::ok)
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names.len(), 3, "{names:?}");
    }

    #[test]
    fn install_refuses_to_overwrite_without_force() {
        let fx = fixture_root("admin-install-refuse");
        let root = fx.join("root");
        let src = fx.join("src");
        put_dir(&src.join("t"), &base_files("t", "tee"));
        put_tar(&src.join("t.tar"), &base_files("t", "tee"));
        install(&root, &src.join("t"), false).expect("installs");
        let e = format!(
            "{:#}",
            install(&root, &src.join("t"), false).expect_err("same form")
        );
        assert!(e.contains("--force"), "{e}");
        let e = format!(
            "{:#}",
            install(&root, &src.join("t.tar"), false).expect_err("other form")
        );
        assert!(e.contains("--force"), "{e}");
    }

    #[test]
    fn force_replaces_either_form() {
        let fx = fixture_root("admin-install-force");
        let root = fx.join("root");
        let src = fx.join("src");
        put_dir(&src.join("t"), &base_files("t", "tee"));
        put_tar(&src.join("t.tar"), &base_files("t", "tee"));

        install(&root, &src.join("t"), false).expect("dir");
        install(&root, &src.join("t.tar"), true).expect("tar over dir");
        assert!(root.join("t.tar").is_file());
        assert!(!root.join("t").exists());

        install(&root, &src.join("t.tar"), true).expect("tar over tar");
        install(&root, &src.join("t"), true).expect("dir over tar");
        assert!(root.join("t").is_dir());
        assert!(!root.join("t.tar").exists());

        install(&root, &src.join("t"), true).expect("dir over dir");
        assert!(root.join("t").is_dir());
        Registry::load(&root).expect("loads cleanly");
    }

    #[test]
    fn install_runs_check_first() {
        let fx = fixture_root("admin-install-checks");
        let root = fx.join("root");
        let src = fx.join("src");
        put_dir(&src.join("core"), &base_files("core", "tee"));
        install(&root, &src.join("core"), false).expect_err("duplicate of bundled");
        assert!(!root.join("core").exists());
    }

    #[test]
    fn list_shows_packages_and_the_overlay() {
        let fx = fixture_root("admin-list");
        let root = fx.join("root");
        let src = fx.join("src");
        put_dir(&src.join("myspar"), &base_files("myspar", "spar"));
        install(&root, &src.join("myspar"), false).expect("installs");

        let reg = Registry::load(&root).expect("loads");
        let out = list(&reg, &[], Ok("fx".to_string())).expect("lists");
        assert!(out.contains("base `core`"), "{out}");
        assert!(out.contains("(bundled) procedures/core"), "{out}");
        assert!(out.contains("hunt MODE: defect"), "{out}");
        assert!(out.contains("spar (replaced by `myspar`)"), "{out}");
        assert!(
            out.contains(&format!("(installed) {}", root.join("myspar").display())),
            "{out}"
        );
        assert!(out.contains("project: fx\n  no overlay\n"), "{out}");

        put_dir(&src.join("o"), &overlay_files("o", "fx", "myspar"));
        install(&root, &src.join("o"), false).expect("overlay installs");
        let out = list(&reg, &[], Ok("fx".to_string())).expect("lists");
        assert!(
            out.contains("overlay `o` for project `fx`, extending `myspar` (installed)"),
            "{out}"
        );
        assert!(out.contains("\n    knob: A knob.\n"), "{out}");

        let out = list(&reg, &[], Ok("piners".to_string())).expect("lists");
        assert!(
            out.contains("(bundled) procedures/projects/piners/piners"),
            "{out}"
        );

        let out = list(&reg, &[], Err(anyhow::anyhow!("no brokkr.toml"))).expect("lists");
        assert!(
            out.contains("project: cannot be determined (no brokkr.toml)"),
            "{out}"
        );
    }

    /// One broken installed base breaks emitting, loudly and by path, but
    /// neither `list` nor installing a fixed version over it.
    #[test]
    fn a_broken_install_can_be_listed_and_replaced() {
        let fx = fixture_root("admin-broken");
        let root = fx.join("root");
        let src = fx.join("src");
        put_dir(&src.join("good"), &base_files("good", "good"));
        install(&root, &src.join("good"), false).expect("installs");
        // `alpha` uses `good`, which sorts after it, so a lenient load must
        // admit them in more than one pass.
        // It reads `good`'s `knob` rather than declaring its own: a slot
        // declared by both a package and one it uses is refused as declared
        // twice.
        let toml = base_toml("alpha", "alpha")
            .replace("kind = \"base\"\n", "kind = \"base\"\nuses = [\"good\"]\n")
            .replace(
                "[slots.knob]\ndefault = \"knob-default\"\ndoc = \"A knob.\"\n",
                "",
            );
        put_dir(
            &src.join("alpha"),
            &[
                ("package.toml", toml),
                ("main.md", "{{PROJECT_KNOB}}".to_string()),
            ],
        );
        install(&root, &src.join("alpha"), false).expect("installs");
        write_dir(
            &root.join("bad"),
            &[
                ("package.toml", &base_toml("bad", "bad")),
                ("main.md", "{{PROJECT_KNOB}} {{STRAY}}"),
            ],
        );
        let e = format!("{:#}", Registry::load(&root).expect_err("emit cannot load"));
        assert!(e.contains(&root.join("bad").display().to_string()), "{e}");

        write_dir(&root, &[("stray.md", "x")]);
        let e = format!("{:#}", Registry::load(&root).expect_err("emit cannot load"));
        assert!(e.contains("stray.md"), "{e}");

        let (reg, broken) = Registry::load_lenient(&root).expect("lenient loads");
        assert!(reg.procedures().any(|(_, p)| p.command == ["alpha"]));
        assert!(reg.procedures().any(|(_, p)| p.command == ["good"]));
        assert!(!reg.procedures().any(|(_, p)| p.command == ["bad"]));
        let out = list(&reg, &broken, Ok("fx".to_string())).expect("lists");
        assert!(
            out.contains(&format!(
                "broken (installed) {}",
                root.join("bad").display()
            )),
            "{out}"
        );
        assert!(out.contains("STRAY") && out.contains("stray.md"), "{out}");

        // Neither the broken base nor the stray file blocks an unrelated
        // install, but a candidate that uses the broken base fails.
        put_dir(&src.join("other"), &base_files("other", "other"));
        install(&root, &src.join("other"), false).expect("unrelated installs");
        let needy = base_toml("needy", "needy")
            .replace("kind = \"base\"\n", "kind = \"base\"\nuses = [\"bad\"]\n")
            .replace(
                "[slots.knob]\ndefault = \"knob-default\"\ndoc = \"A knob.\"\n",
                "",
            );
        put_dir(
            &src.join("needy"),
            &[
                ("package.toml", needy),
                ("main.md", "{{PROJECT_KNOB}}".to_string()),
            ],
        );
        let e = format!(
            "{:#}",
            check(&root, &src.join("needy")).expect_err("depends on the broken base")
        );
        assert!(e.contains("`needy` uses `bad`"), "{e}");

        put_dir(&src.join("bad"), &base_files("bad", "bad"));
        install(&root, &src.join("bad"), false).expect_err("still needs --force");
        install(&root, &src.join("bad"), true).expect("a fixed version replaces it");
        // A stray file is not a package, so nothing can replace it.
        Registry::load(&root).expect_err("the stray file still fails emit");
        std::fs::remove_file(root.join("stray.md")).expect("rm stray");
        Registry::load(&root).expect("loads cleanly again");
    }

    /// A broken installed overlay can be replaced too, and `list` shows it.
    #[test]
    fn a_broken_overlay_can_be_listed_and_replaced() {
        let fx = fixture_root("admin-broken-overlay");
        let root = fx.join("root");
        let src = fx.join("src");
        write_dir(
            &root.join("projects/fx/o"),
            &[
                ("package.toml", &overlay_toml("o", "fx", "core")),
                ("values.md", "# nope\nx\n"),
            ],
        );
        let reg = Registry::load(&root).expect("bases load");
        let out = list(&reg, &[], Ok("fx".to_string())).expect("lists");
        assert!(
            out.contains("broken overlay") && out.contains("# nope"),
            "{out}"
        );
        put_dir(
            &src.join("o"),
            &[
                ("package.toml", overlay_toml("o", "fx", "core")),
                ("values.md", "# gate\nx\n".to_string()),
            ],
        );
        install(&root, &src.join("o"), true).expect("a fixed overlay replaces it");
        assert_eq!(reg.overlays_for("fx").expect("loads").len(), 1);

        // An unreadable sibling overlay and a stray file in `projects/` are
        // skipped by check, not fatal.
        write_dir(
            &root.join("projects/fx/zz"),
            &[("package.toml", "nonsense")],
        );
        write_dir(&root, &[("projects/readme.md", "x")]);
        check(&root, &src.join("o")).expect("broken siblings are skipped");
    }
}
