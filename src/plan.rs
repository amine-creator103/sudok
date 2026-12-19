//! Construct commands from argv without invoking a shell or running a subprocess.

use crate::guard;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::Command;

const SUDO: &str = "/usr/bin/sudo";
const APT: &str = "/usr/bin/apt-get";
const SYSTEMCTL: &str = "/usr/bin/systemctl";
const LOCK: &str = "DPkg::Lock::Timeout=120";
const KEEP: &str = "APT::Get::AutomaticRemove=false";

pub struct Step {
    pub label: &'static str,
    pub command: Command,
}

impl Step {
    fn new(label: &'static str, program: &str, args: &[&str]) -> Self {
        let mut command = Command::new(program);
        command.args(args);
        Self { label, command }
    }

    fn privileged(label: &'static str, program: &str, args: &[&str]) -> Self {
        let mut step = Self::new(label, SUDO, &["--", program]);
        step.command.args(args);
        step
    }
}

pub enum Action {
    Help,
    Version,
    Native(Command),
    Inspect(Vec<Step>),
    Change(Vec<Step>),
    Remove {
        target: PathBuf,
        recursive: bool,
        step: Step,
    },
}

fn valid_package(value: &OsStr) -> bool {
    let Some(text) = value.to_str() else {
        return false;
    };
    let (name, arch) = text
        .split_once(':')
        .map_or((text, None), |(n, a)| (n, Some(a)));
    let alnum = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    name.len() >= 2
        && alnum(name.as_bytes()[0])
        && name.bytes().all(|c| alnum(c) || b"+.-".contains(&c))
        && !name.ends_with('-')
        && (!name.ends_with('+') || name.ends_with("++"))
        && arch.is_none_or(|a| {
            !a.is_empty()
                && alnum(a.as_bytes()[0])
                && a.bytes().all(|c| alnum(c) || c == b'-')
                && !a.ends_with('-')
        })
}

pub fn parse(args: &[OsString]) -> Result<Action, String> {
    use Action::*;
    let Some((first, rest)) = args.split_first() else {
        return Ok(Help);
    };
    let cmd = first.to_str().unwrap_or_default();
    let action = match cmd {
        "help" | "--help" | "-h" if rest.is_empty() => Help,
        "--version" if rest.is_empty() => Version,
        "up" if rest.is_empty() => Change(vec![
            Step::privileged(
                "Refresh package indexes",
                APT,
                &[
                    "-o",
                    "Acquire::Retries=2",
                    "-o",
                    "APT::Update::Error-Mode=any",
                    "update",
                ],
            ),
            Step::privileged(
                "Upgrade packages",
                APT,
                &["-o", LOCK, "-o", KEEP, "--no-remove", "upgrade"],
            ),
        ]),
        "i" | "r" => {
            if rest.is_empty() || !rest.iter().all(|pkg| valid_package(pkg)) {
                return Err(
                    "expected package names such as curl or libc6:amd64, without flags".into(),
                );
            }
            let mut step = if cmd == "i" {
                Step::privileged(
                    "Install packages",
                    APT,
                    &["-o", LOCK, "--no-remove", "install", "--"],
                )
            } else {
                Step::privileged(
                    "Remove packages",
                    APT,
                    &["-o", LOCK, "-o", KEEP, "remove", "--"],
                )
            };
            step.command.args(rest);
            Change(vec![step])
        }
        "rm" | "rf" => {
            let [path] = rest else {
                return Err(format!("usage: sudok {cmd} <path>"));
            };
            let recursive = cmd == "rf";
            let target = guard::check(path.as_ref(), recursive)?;
            let mut step = Step::privileged("Remove file", "/usr/bin/rm", &[]);
            if recursive {
                step.label = "Remove recursively";
                step.command
                    .args(["--recursive", "--one-file-system", "--preserve-root=all"]);
            }
            step.command.arg("--").arg(&target);
            Remove {
                target,
                recursive,
                step,
            }
        }
        "clean" if rest.is_empty() => Change(vec![Step::privileged(
            "Clear APT cache",
            APT,
            &["-o", LOCK, "clean"],
        )]),
        "auto" => {
            let (label, options): (_, &[&str]) = match rest {
                [arg] if arg == "on" => (
                    "Enable maintenance from next boot",
                    &["enable", "sudok.timer"],
                ),
                [arg] if arg == "off" => (
                    "Disable boot maintenance",
                    &["disable", "--now", "sudok.timer"],
                ),
                _ => return Err("usage: sudok auto on|off".into()),
            };
            Change(vec![Step::privileged(label, SYSTEMCTL, options)])
        }
        "status" if rest.is_empty() => Inspect(vec![
            Step::new(
                "Available upgrades (cached indexes)",
                APT,
                &["--simulate", "--no-remove", "upgrade"],
            ),
            Step::new(
                "Boot timer",
                SYSTEMCTL,
                &[
                    "show",
                    "sudok.timer",
                    "--no-pager",
                    "--property=UnitFileState,ActiveState,LastTriggerUSec",
                ],
            ),
            Step::new(
                "Last maintenance",
                SYSTEMCTL,
                &[
                    "show",
                    "sudok.service",
                    "--no-pager",
                    "--property=ActiveState,Result,ExecMainStatus",
                ],
            ),
        ]),
        "logs" if rest.is_empty() => Inspect(vec![Step::new(
            "Operation history",
            "/usr/bin/journalctl",
            &[
                "--no-pager",
                "--identifier=sudok",
                "--lines=100",
                "--output=short-iso",
            ],
        )]),
        "help" | "--help" | "-h" | "--version" | "up" | "clean" | "status" | "logs" => {
            return Err(format!("unexpected arguments for {cmd}"))
        }
        "--" | "--dry-run" if rest.is_empty() => return Err("expected a command".into()),
        "--dry-run" => return Err("specify --dry-run only once".into()),
        _ => {
            let mut command = Command::new(SUDO);
            command.args(args);
            Native(command)
        }
    };
    Ok(action)
}
