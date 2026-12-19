use std::env;
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::Command;

fn paint(text: &str, color: &str, terminal: bool) -> String {
    if terminal
        && env::var_os("NO_COLOR").is_none()
        && env::var_os("TERM").is_none_or(|t| t != "dumb")
    {
        format!("\x1b[1;{color}m{text}\x1b[0m")
    } else {
        text.to_owned()
    }
}

pub fn help() {
    let name = paint("sudok", "36", io::stdout().is_terminal());
    println!(
        "{name} {}  ·  sudo shortcuts for Debian and Ubuntu

Usage: sudok [--dry-run] <command> [arguments...]

  up             Refresh package indexes, then upgrade
  i <pkg>...     Install packages
  r <pkg>...     Remove packages without purging configuration
  clean          Clear the APT package cache
  rm <path>      Remove one file after confirmation
  rf <path>      Remove recursively after confirmation
  auto on|off    Enable maintenance from next boot or disable it
  status         Show cached upgrades and systemd state
  logs           Show the last 100 journal entries
  help           Show this help
  --version      Show the version
  <command>      Pass arguments directly to native sudo
  -- <command>   Force native delegation, bypassing shortcut guards

--dry-run validates and previews commands without executing them.",
        env!("CARGO_PKG_VERSION")
    );
}

pub fn preview(command: &Command) {
    println!("[dry-run] {command:?}");
}

pub fn progress(label: &str, done: usize, total: usize) {
    if io::stderr().is_terminal() {
        let fill = 16 * done / total;
        let bar = format!(
            "[{}{}] {done}/{total}",
            "━".repeat(fill),
            "·".repeat(16 - fill)
        );
        eprintln!("{} {label}", paint(&bar, "36", true));
    } else if done < total {
        eprintln!("sudok: {label}");
    }
}

pub fn error(message: &str) {
    eprintln!(
        "{} {message}",
        paint("sudok:", "31", io::stderr().is_terminal())
    );
}

pub fn confirm(target: &Path, recursive: bool) -> Result<(), String> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err("removal requires an interactive terminal".into());
    }
    let action = if recursive {
        "Remove recursively"
    } else {
        "Remove file"
    };
    eprintln!("{} {target:?}", paint(action, "31", true));
    eprint!("Type REMOVE to confirm: ");
    io::stderr().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    if line != "REMOVE\n" {
        return Err("cancelled, no files removed".into());
    }
    Ok(())
}
