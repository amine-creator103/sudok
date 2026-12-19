#![forbid(unsafe_code)]

mod guard;
mod plan;
mod ui;

use plan::{Action, Step};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixDatagram;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::ExitCode;

// Only fixed action labels and exit codes go to the journal. Never log argv or stdin.
fn record(label: &'static str, result: &str) {
    let entry = format!("SYSLOG_IDENTIFIER=sudok\nMESSAGE={label} · {result}");
    if let Ok(socket) = UnixDatagram::unbound() {
        let _ = socket.set_nonblocking(true);
        let _ = socket.send_to(entry.as_bytes(), "/run/systemd/journal/socket");
    }
}

fn run_steps(steps: &mut [Step], log: bool) -> Result<u8, String> {
    let total = steps.len();
    for (i, step) in steps.iter_mut().enumerate() {
        ui::progress(step.label, i, total);
        let status = step.command.status().map_err(|err| {
            if log {
                record(step.label, "failed to start");
            }
            format!("{}: {err}", step.label)
        })?;
        let code = status
            .code()
            .unwrap_or_else(|| 128 + status.signal().unwrap_or(1)) as u8;
        if log {
            record(step.label, &format!("exit {code}"));
        }
        if !status.success() {
            ui::error(&format!("{} failed (exit {code})", step.label));
            return Ok(code);
        }
    }
    ui::progress("Done", total, total);
    Ok(0)
}

fn identity(path: &Path) -> Result<(u64, u64), String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("cannot inspect path: {e}"))?;
    Ok((meta.dev(), meta.ino()))
}

fn run(args: &[OsString]) -> Result<u8, String> {
    let dry = args.first().is_some_and(|a| a == "--dry-run");
    if dry && args.len() == 1 {
        return Err("expected a command after --dry-run".into());
    }
    let action = plan::parse(&args[usize::from(dry)..])?;
    match action {
        Action::Help => ui::help(),
        Action::Version => println!("sudok {}", env!("CARGO_PKG_VERSION")),
        Action::Native(mut command) => {
            if dry {
                ui::preview(&command);
            } else {
                record("Native sudo", "delegated");
                // Replace this process so sudo owns the TTY, signals, policy and exit status.
                return Err(format!("cannot execute /usr/bin/sudo: {}", command.exec()));
            }
        }
        Action::Change(steps) | Action::Inspect(steps) if dry => {
            for step in steps {
                ui::preview(&step.command);
            }
        }
        Action::Inspect(mut steps) => return run_steps(&mut steps, false),
        Action::Change(mut steps) => return run_steps(&mut steps, true),
        Action::Remove {
            target,
            recursive,
            step,
        } => {
            if dry {
                ui::preview(&step.command);
            } else {
                let before = identity(&target)?;
                ui::confirm(&target, recursive)?;
                let checked = guard::check(&target, recursive)?;
                if checked != target || identity(&checked)? != before {
                    return Err("target changed during confirmation".into());
                }
                return run_steps(&mut [step], true);
            }
        }
    }
    Ok(0)
}

fn main() -> ExitCode {
    match run(&env::args_os().skip(1).collect::<Vec<_>>()) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            ui::error(&message);
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn stop_at_first_failed_step_and_return_status() {
        let mut steps = [
            Step {
                label: "expected failure",
                command: Command::new("/usr/bin/false"),
            },
            Step {
                label: "must not run",
                command: Command::new("/nonexistent/sentinel"),
            },
        ];
        assert_eq!(run_steps(&mut steps, false).unwrap(), 1);
    }
}
