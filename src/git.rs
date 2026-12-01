// The git fallback for project identity: the repository name from the cwd
// checkout's `origin` remote, the last path segment of its URL.
//
// Ported from bz's cwd project lookup. `git remote get-url origin` applies
// url.<base>.insteadOf rewrites, so a shorthand origin names the repository git
// actually fetches from. Git runs with repository-redirecting and
// config-injection variables removed (except GIT_CONFIG_GLOBAL, which is
// ordinary user config) so a hook's exported GIT_DIR cannot change which
// checkout is read, and with LC_ALL=C because "not a repository" is recognised
// by git's diagnostic text. Local paths and file:// URLs name no repository.
// Credential userinfo is removed from any URL quoted in an error.

use std::{
    ffi::{OsStr, OsString},
    path::Path,
    process::{Command, ExitStatus},
};

const GIT_REPO_OVERRIDE_ENV: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CEILING_DIRECTORIES",
    "GIT_DISCOVERY_ACROSS_FILESYSTEM",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_CONFIG",
];

#[derive(Debug)]
enum GitFailure {
    Spawn(std::io::Error),
    Command { status: ExitStatus, stderr: String },
}

impl GitFailure {
    fn message(&self) -> String {
        match self {
            Self::Spawn(error) => format!("cannot run git: {error}"),
            Self::Command { status, stderr } => {
                let stderr = stderr.trim();
                if stderr.is_empty() {
                    format!("git exited unsuccessfully ({status})")
                } else {
                    stderr.to_string()
                }
            }
        }
    }

    fn is_no_repository(&self, cwd: &Path) -> bool {
        let Self::Command { stderr, .. } = self else {
            return false;
        };
        // Git uses this diagnostic for an ordinary directory outside a
        // worktree. With a .git marker present the same failure means a broken
        // repository, whose diagnostic must reach the caller instead.
        stderr.trim() == "fatal: not a git repository (or any of the parent directories): .git"
            && !has_git_marker(cwd)
    }
}

fn git_at(
    args: &[&str],
    cwd: &Path,
    path: Option<&OsStr>,
    injected_env: &[(OsString, OsString)],
) -> Result<String, GitFailure> {
    let mut command = Command::new("git");
    command.envs(injected_env.iter().cloned());
    clear_ambient_git_env(&mut command, injected_env);
    #[cfg(test)]
    hermetic_git_env(&mut command, injected_env);
    command.args(args).env("LC_ALL", "C").current_dir(cwd);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let out = command.output().map_err(GitFailure::Spawn)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(GitFailure::Command {
            status: out.status,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

fn clear_ambient_git_env(command: &mut Command, injected_env: &[(OsString, OsString)]) {
    for name in GIT_REPO_OVERRIDE_ENV {
        command.env_remove(name);
    }
    for (key, _) in std::env::vars_os().chain(injected_env.iter().cloned()) {
        let is_config = {
            let name = key.to_string_lossy();
            name == "GIT_CONFIG" || (name.starts_with("GIT_CONFIG_") && name != "GIT_CONFIG_GLOBAL")
        };
        if is_config {
            command.env_remove(key);
        }
    }
}

#[cfg(test)]
fn hermetic_git_env(command: &mut Command, injected_env: &[(OsString, OsString)]) {
    if !injected_env
        .iter()
        .any(|(key, _)| key.as_os_str() == OsStr::new("GIT_CONFIG_GLOBAL"))
    {
        command.env("GIT_CONFIG_GLOBAL", "/dev/null");
    }
    command.env("GIT_CONFIG_NOSYSTEM", "1");
}

fn has_git_marker(cwd: &Path) -> bool {
    let cwd = if cwd.is_absolute() {
        cwd.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(current) => current.join(cwd),
            Err(_) => return true,
        }
    };
    let Ok(cwd) = cwd.canonicalize() else {
        return true;
    };
    cwd.ancestors()
        .any(|ancestor| ancestor.join(".git").exists())
}

/// The repository name from `cwd`'s checkout origin. `Err` carries why there
/// is none (no repository, no origin, an origin naming no repository, or git
/// itself failing), for the caller to quote.
pub fn origin_repo_name(cwd: &Path) -> Result<String, String> {
    origin_repo_name_with(cwd, None, &[])
}

fn origin_repo_name_with(
    cwd: &Path,
    path: Option<&OsStr>,
    env: &[(OsString, OsString)],
) -> Result<String, String> {
    match git_at(&["rev-parse", "--show-toplevel"], cwd, path, env) {
        Ok(_) => {}
        Err(error) if error.is_no_repository(cwd) => {
            return Err("not in a git repository".to_string());
        }
        Err(error) => return Err(error.message()),
    }
    let remotes = git_at(&["remote"], cwd, path, env).map_err(|e| e.message())?;
    if !remotes.lines().any(|remote| remote == "origin") {
        return Err("the git repository has no 'origin' remote".to_string());
    }
    let url = git_at(&["remote", "get-url", "origin"], cwd, path, env).map_err(|e| e.message())?;
    parse_remote(&url).ok_or_else(|| {
        format!(
            "cannot derive a repository name from origin '{}'",
            remote_without_userinfo(&url)
        )
    })
}

fn remote_without_userinfo(url: &str) -> String {
    if let Some((scheme, rest)) = url.split_once("://") {
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..authority_end];
        let Some((_, host)) = authority.rsplit_once('@') else {
            return url.to_string();
        };
        return format!("{scheme}://{host}{}", &rest[authority_end..]);
    }
    // Scp-style SSH remotes also put the login before `@`.
    let Some((_, host_path)) = url.rsplit_once('@') else {
        return url.to_string();
    };
    let Some(colon) = host_path.find(':') else {
        return url.to_string();
    };
    if host_path[..colon].contains('/') {
        return url.to_string();
    }
    host_path.to_string()
}

/// The last path segment of a remote URL, `.git` stripped: works for
/// `https://host/o/n(.git)`, `git@host:o/n.git`, `ssh://host:port/n` and
/// bracketed IPv6 hosts. Local paths and `file://` URLs yield `None`, as does
/// a URL with no path segment.
fn parse_remote(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    if let Some((scheme, rest)) = url.split_once("://") {
        if scheme.eq_ignore_ascii_case("file") {
            return None;
        }
        let (authority, path) = rest.split_once('/')?;
        uri_host(authority)?;
        return last_segment(path);
    }
    // A colon is the host/path boundary only in scp-style syntax; a bare path
    // is not a remote.
    let (host, path) = url.split_once(':')?;
    if host.is_empty() || host.contains('/') || path.starts_with('/') {
        return None;
    }
    let host = host.rsplit('@').next()?;
    if host.is_empty() {
        return None;
    }
    last_segment(path)
}

fn uri_host(authority: &str) -> Option<&str> {
    let host_port = authority.rsplit('@').next()?;
    if host_port.starts_with('[') {
        let end = host_port.find(']')?;
        return (end > 1).then_some(&host_port[1..end]);
    }
    let host = match host_port.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
        _ => host_port,
    };
    (!host.is_empty()).then_some(host)
}

fn last_segment(path: &str) -> Option<String> {
    let path = path.trim_end_matches('/');
    let path = path
        .strip_suffix(".git")
        .unwrap_or(path)
        .trim_end_matches('/');
    path.split('/')
        .rfind(|segment| !segment.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
pub(crate) mod tests {
    use super::{
        clear_ambient_git_env, git_at, hermetic_git_env, origin_repo_name_with, parse_remote,
        remote_without_userinfo,
    };
    use std::{
        ffi::OsString,
        fs,
        path::{Path, PathBuf},
        process::Command,
        sync::atomic::{AtomicUsize, Ordering},
    };

    fn name(url: &str) -> Option<String> {
        parse_remote(url)
    }

    #[test]
    fn remotes() {
        let want = Some("piners".to_string());
        assert_eq!(name("https://github.com/folknor/piners"), want);
        assert_eq!(name("https://github.com/folknor/piners.git"), want);
        assert_eq!(name("https://github.com/folknor/piners/"), want);
        assert_eq!(name("git@github.com:folknor/piners.git"), want);
        assert_eq!(name("ssh://git@github.com/folknor/piners.git"), want);
        assert_eq!(name("ssh://git@speilegg/piners.git"), want);
        assert_eq!(name("piners"), None);
        assert_eq!(name("https://github.com"), None);
        assert_eq!(name("https://github.com/"), None);
    }

    #[test]
    fn remote_ports_and_ipv6_hosts() {
        assert_eq!(
            name("ssh://git@speilegg:2222/piners.git").as_deref(),
            Some("piners")
        );
        assert_eq!(name("https://host:8080/name").as_deref(), Some("name"));
        assert_eq!(
            name("https://host:8080/owner/name.git").as_deref(),
            Some("name")
        );
        assert_eq!(
            name("ssh://git@[::1]:22/owner/name.git").as_deref(),
            Some("name")
        );
        assert_eq!(
            name("https://[fe80::1]/owner/name").as_deref(),
            Some("name")
        );
        assert_eq!(name("https://[]/owner/name"), None);
    }

    #[test]
    fn local_paths_are_not_remotes() {
        assert_eq!(name("/srv/git/bz"), None);
        assert_eq!(name("../git/bz"), None);
        assert_eq!(name("file:///srv/git/bz"), None);
        assert_eq!(name("file://localhost/srv/git/bz"), None);
    }

    #[test]
    fn userinfo_is_redacted() {
        assert_eq!(
            remote_without_userinfo("file://agent:secret@host/repo"),
            "file://host/repo"
        );
        assert_eq!(
            remote_without_userinfo("agent:secret@github.com:owner/repo"),
            "github.com:owner/repo"
        );
    }

    #[test]
    fn origin_errors_redact_url_userinfo() {
        let repo = TestRepo::new();
        git_ok(
            &repo.path,
            &["remote", "add", "origin", "https://agent:secret@github.com"],
        );
        let error = origin_repo_name_with(&repo.path, None, &[]).unwrap_err();
        assert_eq!(
            error,
            "cannot derive a repository name from origin 'https://github.com'"
        );
    }

    #[test]
    fn origin_name_is_read_from_the_checkout() {
        let repo = TestRepo::new();
        git_ok(
            &repo.path,
            &[
                "remote",
                "add",
                "origin",
                "https://example.com/owner/repo.git",
            ],
        );
        let sub = repo.path.join("sub");
        fs::create_dir(&sub).unwrap();
        assert_eq!(origin_repo_name_with(&sub, None, &[]).unwrap(), "repo");
    }

    #[test]
    fn no_origin_is_reported() {
        let repo = TestRepo::new();
        let error = origin_repo_name_with(&repo.path, None, &[]).unwrap_err();
        assert!(error.contains("no 'origin'"), "{error}");
    }

    #[test]
    fn missing_git_is_reported() {
        let repo = TestRepo::new();
        let empty_path = repo.path.join("empty-path");
        fs::create_dir(&empty_path).unwrap();
        let error =
            origin_repo_name_with(&repo.path, Some(empty_path.as_os_str()), &[]).unwrap_err();
        assert!(error.starts_with("cannot run git:"), "{error}");
    }

    #[test]
    fn git_reads_ignore_inherited_repo_and_config_overrides() {
        let repo = TestRepo::new();
        let other = TestRepo::new();
        git_ok(
            &repo.path,
            &[
                "remote",
                "add",
                "origin",
                "https://configured.example/owner/repo.git",
            ],
        );
        git_ok(
            &other.path,
            &[
                "remote",
                "add",
                "origin",
                "https://other.example/other/other.git",
            ],
        );
        let injected_env = [
            (
                OsString::from("GIT_DIR"),
                other.path.join(".git").into_os_string(),
            ),
            (
                OsString::from("GIT_WORK_TREE"),
                other.path.clone().into_os_string(),
            ),
            (OsString::from("GIT_CONFIG_COUNT"), OsString::from("1")),
            (
                OsString::from("GIT_CONFIG_KEY_0"),
                OsString::from("url.https://rewritten.example/x/.insteadOf"),
            ),
            (
                OsString::from("GIT_CONFIG_VALUE_0"),
                OsString::from("https://configured.example/owner/"),
            ),
        ];
        let root = git_at(
            &["rev-parse", "--show-toplevel"],
            &repo.path,
            None,
            &injected_env,
        )
        .unwrap();
        assert_eq!(PathBuf::from(root), repo.path.canonicalize().unwrap());
        let effective = git_at(
            &["remote", "get-url", "origin"],
            &repo.path,
            None,
            &injected_env,
        )
        .unwrap();
        assert_eq!(effective, "https://configured.example/owner/repo.git");
        assert_eq!(
            origin_repo_name_with(&repo.path, None, &injected_env).unwrap(),
            "repo"
        );
    }

    #[test]
    fn insteadof_rewrites_from_a_custom_global_config_apply() {
        let repo = TestRepo::new();
        git_ok(&repo.path, &["remote", "add", "origin", "work:short"]);
        let global_config = repo.path.join("custom-global.gitconfig");
        fs::write(
            &global_config,
            "[url \"https://rewritten.example/owner/real-\"]\n\tinsteadOf = work:\n",
        )
        .unwrap();
        let injected_env = [(
            OsString::from("GIT_CONFIG_GLOBAL"),
            global_config.into_os_string(),
        )];
        assert_eq!(
            origin_repo_name_with(&repo.path, None, &injected_env).unwrap(),
            "real-short"
        );
    }

    pub(crate) struct TestRepo {
        pub(crate) path: PathBuf,
    }

    impl TestRepo {
        pub(crate) fn new() -> Self {
            Self::with_git(true)
        }

        /// A scratch directory under the build's own output directory, never
        /// /tmp: Cargo supplies CARGO_TARGET_TMPDIR only to integration tests,
        /// so unit tests use the test binary's directory.
        pub(crate) fn with_git(init: bool) -> Self {
            static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
            let base = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .join("orchestrate-test-scratch");
            fs::create_dir_all(&base).unwrap();
            for _ in 0..100 {
                let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                let path = base.join(format!("repo-{}-{id}", std::process::id()));
                match fs::create_dir(&path) {
                    Ok(()) => {
                        if init {
                            git_ok(&path, &["init", "--quiet"]);
                        }
                        return Self { path };
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("cannot create test directory: {error}"),
                }
            }
            panic!("cannot allocate a unique test directory");
        }
    }

    impl Drop for TestRepo {
        fn drop(&mut self) {
            // Cleanup is best effort: a leftover folder under target/ is
            // harmless, and panicking in drop would mask the test's own result.
            if let Err(error) = fs::remove_dir_all(&self.path) {
                eprintln!("cannot remove {}: {error}", self.path.display());
            }
        }
    }

    pub(crate) fn git_ok(repo: &Path, args: &[&str]) {
        let mut command = Command::new("git");
        clear_ambient_git_env(&mut command, &[]);
        hermetic_git_env(&mut command, &[]);
        let output = command.args(args).current_dir(repo).output().unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
