//! Fail closed for the built-in removal shortcuts. No filesystem mutations here.

use std::env;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const SYSTEM: &[&str] = &[
    "/bin",
    "/boot",
    "/dev",
    "/etc",
    "/lib",
    "/lib32",
    "/lib64",
    "/libx32",
    "/lost+found",
    "/opt",
    "/proc",
    "/root",
    "/run",
    "/sbin",
    "/snap",
    "/sys",
    "/usr",
];

fn protected(path: &Path, cwd: &Path, home: Option<&Path>) -> bool {
    let depth = path.components().count(); // Includes the root.
    depth <= 2
        || (depth == 3 && (path.starts_with("/home") || path.starts_with("/media")))
        || (path.starts_with("/var") && (!path.starts_with("/var/tmp") || depth == 3))
        || SYSTEM.iter().any(|dir| path.starts_with(dir))
        || path.iter().any(|part| part == ".ssh" || part == ".gnupg")
        || cwd.starts_with(path)
        || home.is_some_and(|dir| dir.starts_with(path))
}

fn contains_mount(path: &str, mounts: &str) -> bool {
    // mountinfo escapes spaces and backslashes. Control characters are already rejected.
    let escaped = path.replace('\\', "\\134").replace(' ', "\\040");
    mounts
        .lines()
        .filter_map(|line| line.split_ascii_whitespace().nth(4))
        .any(|mount| Path::new(mount).starts_with(&escaped))
}

pub fn check(path: &Path, recursive: bool) -> Result<PathBuf, String> {
    let cwd = env::current_dir().map_err(|e| format!("cannot resolve working directory: {e}"))?;
    let target = cwd.join(path.strip_prefix(".").unwrap_or(path));
    let text = target.to_str().ok_or("expected a UTF-8 path")?;
    if path.as_os_str().is_empty()
        || path == Path::new(".")
        || path.to_string_lossy().starts_with('-')
        || text.split('/').any(|part| matches!(part, "." | ".."))
        || text.chars().any(char::is_control)
    {
        return Err(
            "use an explicit path without options, dot components or control characters".into(),
        );
    }
    if protected(&target, &cwd, env::var_os("HOME").as_deref().map(Path::new)) {
        return Err("refusing to remove a protected path".into());
    }
    let canonical = fs::canonicalize(&target).map_err(|e| format!("cannot resolve path: {e}"))?;
    if canonical != target {
        return Err("symbolic links are not allowed in removal paths".into());
    }
    // Reject parents another user controls or can rename beneath us while sudo prompts.
    let uid = fs::metadata("/proc/self").map_err(|e| e.to_string())?.uid();
    for parent in canonical.ancestors().skip(1) {
        let dir = fs::symlink_metadata(parent).map_err(|e| e.to_string())?;
        if !dir.is_dir()
            || (dir.uid() != 0 && dir.uid() != uid)
            || (dir.mode() & 0o002 != 0 && dir.mode() & 0o1000 == 0)
        {
            return Err("refusing a path under an untrusted directory".into());
        }
    }
    let meta = fs::symlink_metadata(&canonical).map_err(|e| format!("cannot inspect path: {e}"))?;
    if meta.is_dir() && !recursive {
        return Err("directories require 'sudok rf' and confirmation".into());
    }
    if !meta.is_file() && !meta.is_dir() {
        return Err("only regular files and directories can be removed".into());
    }
    let mounts = fs::read_to_string("/proc/self/mountinfo")
        .map_err(|e| format!("cannot verify mount points: {e}"))?;
    if contains_mount(text, &mounts) {
        return Err("refusing to remove a mount point or its parent".into());
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protect_system_home_and_working_trees() {
        let cwd = Path::new("/data/projects/app");
        let home = Some(Path::new("/data/people/me"));
        for path in [
            "/",
            "/data",
            "/usr/bin/id",
            "/etc/sudoers",
            "/var/lib/apt",
            "/var/tmp",
            "/home/other",
            "/home/other/.ssh/id",
            "/data/projects",
            "/data/projects/app",
            "/data/people",
            "/data/people/me",
        ] {
            assert!(protected(Path::new(path), cwd, home), "{path}");
        }
        for path in [
            "/tmp/ok",
            "/var/tmp/file",
            "/mnt/disk/work",
            "/data/projects/app/src",
            "/home/other/docs",
            "/usr-data/file",
        ] {
            assert!(!protected(Path::new(path), cwd, home), "{path}");
        }
    }

    #[test]
    fn mount_checks_use_component_boundaries_and_escaped_names() {
        let mounts = r"12 3 8:1 / /mnt/a\040b/disk rw - ext4 /dev/example rw";
        assert!(contains_mount("/mnt/a b/disk", mounts));
        assert!(contains_mount("/mnt/a b", mounts));
        assert!(!contains_mount("/mnt/a b/dis", mounts));
        assert!(!contains_mount("/mnt/a b/disk/work", mounts));
    }

    #[test]
    fn reject_ambiguous_inputs_before_lookup() {
        for name in ["", "-r", ".", "../file", "/tmp/./file", "/tmp/a\nb"] {
            assert!(check(Path::new(name), true)
                .unwrap_err()
                .contains("explicit path"));
        }
    }
}
