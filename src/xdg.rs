// Where installed procedure packages live: `$XDG_DATA_HOME/orchestrate/procedures`.
// Per the XDG base directory spec, an empty or relative XDG_DATA_HOME is
// ignored and `$HOME/.local/share` stands in; HOME must then be absolute.

use anyhow::{Result, bail};
use std::{ffi::OsString, path::PathBuf};

/// The root directory of installed procedure packages, from the process env.
// No caller until the package store is wired into a verb.
#[allow(dead_code)]
pub fn data_root() -> Result<PathBuf> {
    data_root_from(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

/// `data_root` over explicit `XDG_DATA_HOME` and `HOME` values.
fn data_root_from(xdg_data_home: Option<OsString>, home: Option<OsString>) -> Result<PathBuf> {
    let usable =
        |value: Option<OsString>| value.map(PathBuf::from).filter(|path| path.is_absolute());
    let base = match usable(xdg_data_home) {
        Some(base) => base,
        None => match usable(home) {
            Some(home) => home.join(".local").join("share"),
            None => bail!(
                "cannot locate the data directory: XDG_DATA_HOME is unset or not absolute, \
                 and HOME is unset or not absolute"
            ),
        },
    };
    Ok(base.join("orchestrate").join("procedures"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::data_root_from;
    use std::{ffi::OsString, path::PathBuf};

    fn os(s: &str) -> Option<OsString> {
        Some(OsString::from(s))
    }

    #[test]
    fn xdg_data_home_wins_when_absolute() {
        assert_eq!(
            data_root_from(os("/x/data"), os("/home/u")).unwrap(),
            PathBuf::from("/x/data/orchestrate/procedures")
        );
    }

    #[test]
    fn empty_or_relative_xdg_falls_back_to_home() {
        let want = PathBuf::from("/home/u/.local/share/orchestrate/procedures");
        assert_eq!(data_root_from(None, os("/home/u")).unwrap(), want);
        assert_eq!(data_root_from(os(""), os("/home/u")).unwrap(), want);
        assert_eq!(data_root_from(os("rel/data"), os("/home/u")).unwrap(), want);
    }

    #[test]
    fn unusable_home_is_an_error() {
        assert!(data_root_from(None, None).is_err());
        assert!(data_root_from(os(""), os("")).is_err());
        assert!(data_root_from(None, os("relative")).is_err());
    }
}
