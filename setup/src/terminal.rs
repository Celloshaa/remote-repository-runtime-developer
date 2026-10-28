//! The setup executable's terminal surface: the exact prompts of LIFECYCLE.md §9–§12 and
//! the green result block of §16.
//!
//! Pressing Enter always means the displayed default. The Cloudflare API token is read
//! with terminal echo disabled and is never written back to the terminal.

use std::io::{BufRead, Write};
#[cfg(unix)]
use std::os::fd::AsRawFd;

use anyhow::{Context, Result, bail};

pub fn line(text: &str) {
    println!("{text}");
}

pub fn heading(text: &str) {
    println!();
    println!("{text}");
}

fn read_line() -> Result<String> {
    let mut input = String::new();
    let read = std::io::stdin()
        .lock()
        .read_line(&mut input)
        .context("cannot read from the terminal")?;
    if read == 0 {
        bail!("setup needs an interactive terminal; standard input ended");
    }
    Ok(input.trim().to_string())
}

fn ask(question: &str) -> Result<String> {
    print!("{question}");
    std::io::stdout().flush().ok();
    read_line()
}

/// One free-text prompt. An empty answer selects `default` when there is one.
pub fn prompt(question: &str, default: Option<&str>) -> Result<String> {
    loop {
        let asked = match default {
            Some(default) => ask(&format!("{question} [{default}]: "))?,
            None => ask(&format!("{question}: "))?,
        };
        if !asked.is_empty() {
            return Ok(asked);
        }
        if let Some(default) = default {
            return Ok(default.to_string());
        }
    }
}

#[cfg(unix)]
struct EchoGuard {
    fd: libc::c_int,
    original: libc::termios,
}

#[cfg(unix)]
impl EchoGuard {
    fn disable() -> Result<Self> {
        let fd = std::io::stdin().as_raw_fd();
        let mut original = unsafe { std::mem::zeroed::<libc::termios>() };
        if unsafe { libc::tcgetattr(fd, &mut original) } != 0 {
            return Err(std::io::Error::last_os_error())
                .context("cannot read terminal settings for secret input");
        }
        let mut hidden = original;
        hidden.c_lflag &= !libc::ECHO;
        if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &hidden) } != 0 {
            return Err(std::io::Error::last_os_error())
                .context("cannot disable terminal echo for secret input");
        }
        Ok(Self { fd, original })
    }
}

#[cfg(unix)]
impl Drop for EchoGuard {
    fn drop(&mut self) {
        unsafe {
            libc::tcsetattr(self.fd, libc::TCSANOW, &self.original);
        }
    }
}

/// `Cloudflare API token: <hidden input>`. Echo control is compiled into setup rather than
/// delegated to an external `stty` command. If the terminal cannot disable echo the secret is
/// not read at all.
#[cfg(unix)]
pub fn prompt_secret(question: &str) -> Result<String> {
    let guard = EchoGuard::disable()?;
    let answer = ask(&format!("{question}: "));
    drop(guard);
    println!();
    let answer = answer?;
    if answer.is_empty() {
        bail!("the Cloudflare API token is required");
    }
    Ok(answer)
}

#[cfg(windows)]
pub fn prompt_secret(_question: &str) -> Result<String> {
    bail!("interactive terminal setup is not supported on Windows; use Developer onboarding")
}

/// `Proceed? [Y/n]` semantics: Enter means the default, anything else must be yes or no.
pub fn confirm(question: &str, default_yes: bool) -> Result<bool> {
    let hint = if default_yes { "Y/n" } else { "y/N" };
    loop {
        let answer = ask(&format!("{question} [{hint}] "))?.to_lowercase();
        match answer.as_str() {
            "" => return Ok(default_yes),
            "y" | "yes" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => line("Answer yes or no."),
        }
    }
}

/// The numbered chooser of LIFECYCLE.md §11. No name or identifier is ever typed by hand.
/// `default_index` is the offered Enter answer, so a rerun can offer the stored zone.
pub fn choose(title: &str, label: &str, options: &[String], default_index: usize) -> Result<usize> {
    if options.is_empty() {
        bail!("{title}: nothing to choose from");
    }
    line(title);
    for (index, option) in options.iter().enumerate() {
        line(&format!("  {}) {option}", index + 1));
    }
    let default = (default_index.min(options.len() - 1) + 1).to_string();
    loop {
        let answer = prompt(label, Some(&default))?;
        match answer.parse::<usize>() {
            Ok(number) if number >= 1 && number <= options.len() => return Ok(number - 1),
            _ => line(&format!("Enter a number between 1 and {}.", options.len())),
        }
    }
}

/// The frozen green result block. It is only reachable after every Phase 7 check passed.
pub fn done(rows: &[(&str, String)]) {
    println!("\x1b[32m✓ DONE\x1b[0m");
    for (label, value) in rows {
        println!("{label:<12}{value}");
    }
}
