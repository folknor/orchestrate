// orchestrate: emit the spec-loop workflow document, resolved for the project it
// is invoked inside. Project-specific tokens are hardcoded; the codex review
// tiers and host block are autodetected from the nearest `.review.toml`, and the
// project name from the nearest `brokkr.toml`.
//
// Default output is the resolved raw markdown. `--color` renders it to ANSI for
// a terminal (stripped when NO_COLOR is set).

mod config;
mod render;
mod template;

use anyhow::Result;
use std::path::Path;

/// The authoring master, embedded at build time.
pub const MASTER: &str = include_str!("../orchestrate.master.md");

fn main() -> Result<()> {
    let mut color = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--color" => color = true,
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            other => anyhow::bail!("unknown argument: {other} (try --help)"),
        }
    }

    let cwd = std::env::current_dir()?;
    let resolved = resolve(&cwd)?;

    if color {
        let no_color = std::env::var_os("NO_COLOR").is_some();
        print!("{}", render::render(&resolved, no_color));
    } else {
        print!("{resolved}");
    }
    Ok(())
}

/// Strip the authoring metadata and substitute every token for `start`'s project.
fn resolve(start: &Path) -> Result<String> {
    let tiers = config::review_tiers(start)?;
    let project = config::project_name(start)?;
    let map = template::token_map(&tiers, &project);
    let doc = template::strip_project_variables(MASTER);
    template::substitute(&doc, &map)
}

fn print_help() {
    println!(
        "orchestrate - emit the spec-loop workflow document, resolved for this project.\n\n\
         USAGE:\n    orchestrate [--color]\n\n\
         OPTIONS:\n    \
         --color      Render to ANSI for a terminal (stripped when NO_COLOR is set).\n    \
         -h, --help   Print this help.\n\n\
         Reads the nearest .review.toml (codex tiers, by sandbox) and brokkr.toml\n\
         (project name), walking up from the working directory."
    );
}
