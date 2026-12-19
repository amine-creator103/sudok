//! Integration tests run only informational commands, dry runs and rejected input.
//! No sudo credentials, package changes, systemd operations or file removals.

use std::fs;
use std::os::unix::fs::symlink;
use std::process::Command;

fn invoke(args: &[&str], success: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_sudok"))
        .args(args)
        .env("NO_COLOR", "1")
        .env("PATH", "/nonexistent")
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.success(), success, "{args:?}: {stderr}");
    if success {
        assert!(stderr.is_empty());
        String::from_utf8(out.stdout).unwrap()
    } else {
        assert!(out.stdout.is_empty());
        assert!(stderr.starts_with("sudok:"));
        stderr
    }
}

fn preview(args: &[&str]) -> String {
    let out = invoke(&[&["--dry-run"][..], args].concat(), true);
    assert!(out.starts_with("[dry-run]"));
    assert!(!out.contains('\x1b'));
    out
}

#[test]
fn help_and_version() {
    assert_eq!(invoke(&[], true), invoke(&["help"], true));
    assert!(invoke(&["--help"], true).contains("--dry-run"));
    assert!(invoke(&["--version"], true).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn upgrade_is_sequential_and_conservative() {
    let plan = preview(&["up"]);
    let lines: Vec<_> = plan.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("Error-Mode=any") && lines[0].contains("update"));
    assert!(lines[1].contains("upgrade") && lines[1].contains("--no-remove"));
    assert!(lines[1].contains("DPkg::Lock::Timeout="));
    assert!(!plan.contains("autoremove") && !plan.contains("-y"));
}

#[test]
fn package_names_are_separate_operands() {
    for (command, verb) in [("i", "install"), ("r", "remove")] {
        let plan = preview(&[command, "libc6:amd64", "g++", "python3.12-dev"]);
        assert!(plan.contains("/usr/bin/sudo") && plan.contains("/usr/bin/apt-get"));
        assert!(plan.contains(&format!(
            r#""{verb}" "--" "libc6:amd64" "g++" "python3.12-dev""#
        )));
    }
    assert!(preview(&["clean"]).contains(r#""clean""#));
}

#[test]
fn reject_package_options_modifiers_and_patterns() {
    for pkg in [
        "",
        "--allow-unauthenticated",
        "-o",
        "a b",
        "*.deb",
        "bad;id",
        "curl-",
        "vim+",
        "foo/unstable",
        "foo:amd64:arm64",
        "libc6:",
        "../local.deb",
    ] {
        assert!(invoke(&["--dry-run", "i", pkg], false).contains("package"));
    }
}

#[test]
fn aliases_fail_closed_on_wrong_arity() {
    for args in [
        "i",
        "r",
        "up x",
        "rm",
        "rf a b",
        "rm -f file",
        "clean x",
        "auto",
        "auto enable",
        "auto off x",
        "status x",
        "logs x",
        "--dry-run",
        "--",
    ] {
        let args: Vec<_> = std::iter::once("--dry-run")
            .chain(args.split_ascii_whitespace())
            .collect();
        invoke(&args, false);
    }
    invoke(&["--dry-run"], false);
}

#[test]
fn timer_changes_use_only_the_timer() {
    let enable = preview(&["auto", "on"]);
    assert!(enable.contains("/usr/bin/systemctl") && enable.contains("enable"));
    assert!(!enable.contains("--now") && enable.contains("sudok.timer"));
    let disable = preview(&["auto", "off"]);
    assert!(disable.contains("disable") && disable.contains("--now"));
    assert!(!disable.contains("sudok.service"));
}

#[test]
fn inspection_is_unprivileged() {
    let status = preview(&["status"]);
    assert!(status.contains("--simulate") && status.contains("sudok.timer"));
    let logs = preview(&["logs"]);
    assert!(logs.contains("/usr/bin/journalctl") && logs.contains("--identifier=sudok"));
    assert!(!status.contains("/usr/bin/sudo") && !logs.contains("/usr/bin/sudo"));
}

#[test]
fn native_argv_preserves_boundaries_without_shell_evaluation() {
    let plan = preview(&["-u", "nobody", "printf", "a b", "$(id);*"]);
    assert!(plan.contains(r#""/usr/bin/sudo" "-u" "nobody" "printf" "a b" "$(id);*""#));
    assert!(preview(&["--", "up"]).contains(r#""/usr/bin/sudo" "--" "up""#));
}

#[test]
fn protected_paths_are_blocked_even_in_preview() {
    for path in [
        "/",
        "/etc",
        "/etc/hosts",
        "/usr/bin",
        "/var/lib",
        "/proc/self",
        "/home",
        "..",
        ".",
    ] {
        invoke(&["--dry-run", "rf", path], false);
    }
}

#[test]
fn deletion_requires_a_tty_and_an_explicit_target() {
    let root = std::env::temp_dir().join(format!("sudok-check-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join("example file");
    fs::write(&path, "fixture").unwrap();
    let link = root.join("alias");
    symlink(&path, &link).unwrap();
    let file = path.to_str().unwrap();
    let dir = root.to_str().unwrap();
    assert!(preview(&["rm", file]).contains("example file"));
    let recursive = preview(&["rf", dir]);
    assert!(recursive.contains("--one-file-system") && recursive.contains("--preserve-root=all"));
    assert!(!recursive.contains("--force"));
    invoke(&["--dry-run", "rf", link.to_str().unwrap()], false);
    invoke(&["--dry-run", "rm", dir], false);
    assert!(invoke(&["rf", dir], false).contains("interactive terminal"));
    assert!(invoke(&["rm", file], false).contains("interactive terminal"));
    assert_eq!(fs::read_to_string(&path).unwrap(), "fixture");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn untrusted_parent_is_rejected() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("sudok-shared-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join("fixture");
    fs::write(&path, b"").unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o777)).unwrap();
    let message = invoke(&["--dry-run", "rm", path.to_str().unwrap()], false);
    assert!(message.contains("untrusted"));
    fs::remove_dir_all(&root).unwrap();
}
