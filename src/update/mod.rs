//! Linux maintenance engine. Only start/confirm/worker can change a running installation.
use crate::i18n::t;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    env,
    fs::{self, File},
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};
mod native;
use native::*;
mod jobs;
mod report;
mod server;
mod stage;
fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("—")
}
fn tty() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}
fn answer(prompt: &str) -> Result<String> {
    ensure!(tty(), t("tty"));
    print!("{prompt} ");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_lowercase())
}
fn yes(prompt: &str) -> Result<bool> {
    Ok(matches!(
        answer(prompt)?.as_str(),
        "s" | "si" | "sì" | "y" | "yes"
    ))
}
fn no_chats() -> Result<bool> {
    Ok(answer(t("chat_prompt"))? == "no")
}

pub fn run(args: &[&str], alias: bool) -> Result<(u8, String)> {
    if matches!(args, ["--help" | "-h" | "help"]) {
        return Ok((0, t("update_help").into()));
    }
    let h = Host::new()?;
    let mut args = args.to_vec();
    for opt in ["--json", "--watch"] {
        ensure!(
            args.iter().filter(|s| **s == opt).count() <= 1,
            t("bad_args")
        )
    }
    let json = args.contains(&"--json");
    let watch = args.contains(&"--watch");
    args.retain(|s| !matches!(*s, "--json" | "--watch"));
    ensure!(!watch || args.first() == Some(&"status"), t("bad_args"));
    ensure!(
        !json || (!watch && matches!(args.first(), Some(&"status" | &"check" | &"plan" | &"boot"))),
        t("bad_args")
    );
    match args.as_slice() {
        ["boot"] => {
            let v = report::boot(&h);
            Ok((
                0,
                if json {
                    serde_json::to_string_pretty(&v)?
                } else {
                    report::boot_guide(&v)
                },
            ))
        }
        ["check" | "plan"] => {
            let v = h.inspect(args[0] == "plan")?;
            let text = if json || (alias && args[0] == "check" && v["mode"] != "absent") {
                serde_json::to_string_pretty(&v)?
            } else {
                report::render(&v)
            };
            Ok((0, text))
        }
        ["status" | "confirm"] | ["status" | "confirm", _] => {
            let ask = args[0] == "confirm";
            ensure!(!ask || tty(), t("tty"));
            h.status(args.get(1).copied(), watch || ask, ask, json)
        }
        _ => {
            // This path is only used in the single-threaded CLI process, never on a TUI reader thread.
            unsafe {
                libc::umask(0o077);
            }
            match args.as_slice() {
                ["--worker", id] => h.worker(id),
                [] => h.start(None, false),
                ["restart"] => h.start(None, true),
                [s] => {
                    stable(s)?;
                    h.start(Some(s), false)
                }
                _ => bail!(t("bad_args")),
            }
        }
    }
}
pub fn read(action: &str) -> crate::tools::Report {
    match run(&[action], false) {
        Ok((0 | 3, text)) => Ok(text),
        Ok((_, text)) => Err(text),
        Err(e) => Err(format!("{e:#}")),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        for s in [
            "1",
            "1.02.3",
            "v1.2.3",
            "1.2.3-alpha",
            "1.2.3 ",
            "1.2.3.4",
            "0.0.0",
            "latest",
            "1.2.+3",
            "1.2.3;echo",
        ] {
            assert!(stable(s).is_err())
        }
        assert!(stable("0.9.0").unwrap() < stable("0.10.0").unwrap());
    }
    #[test]
    fn ids() {
        assert!(valid_id("0123456789abcdef0123456789abcdef"));
        for s in [
            "../abc",
            "",
            "0123456789abcdef0123456789abcdeF",
            "0123456789abcdef0123456789abcde/",
        ] {
            assert!(!valid_id(s))
        }
    }
}

/// Run the real state machine under a private, synthetic HOME. The fixture
/// entry point exists only inside the Rust unit-test harness.
#[test]
fn maintenance_lab() -> Result<()> {
    let Ok(dir) = env::var("CODEXP_TEST_LAB") else {
        let status = std::process::Command::new("python3")
            .args(["tests/maintenance.py"])
            .arg(env::current_exe()?)
            .status()?;
        ensure!(status.success(), "maintenance fixtures");
        return Ok(());
    };
    let home = PathBuf::from(dir);
    ensure!(
        home.starts_with("/tmp") && home.join("fixture-npm").is_file(),
        "test home"
    );
    let mut h = Host::at(home.clone(), "fixture".into(), unsafe { libc::getuid() });
    h.system = home.join("bin/codex");
    h.npm = home.join("fixture-npm");
    unsafe {
        libc::umask(0o077);
    }
    let action = env::var("LAB_ACTION")?;
    let out = match action.as_str() {
        "worker" => h.worker(&env::var("LAB_REQUEST")?),
        "status" => h.status(None, false, false, false),
        "confirm" => h.status(None, true, true, false),
        _ => {
            ensure!(!h.managed(), "foreground fixture");
            h.start(
                match action.as_str() {
                    "latest" | "restart" => None,
                    _ => Some(&action),
                },
                action == "restart",
            )
        }
    };
    match out {
        Ok((code, msg)) => println!("RESULT={code} {msg}"),
        Err(e) => println!("ERROR={e:#}"),
    }
    Ok(())
}
