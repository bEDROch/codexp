use crate::book::clean;
use crate::i18n::t;
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
pub fn updater_available() -> bool {
    use std::os::unix::fs::PermissionsExt;
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|dir| {
        dir.join("codex-update")
            .metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })
}
pub type Report = Result<String, String>;
fn read(program: &str, args: &[&str]) -> Report {
    let out = Command::new("/usr/bin/timeout")
        .args(["-k", "2", "45", program])
        .args(args)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    let text = clean(&String::from_utf8_lossy(&out.stdout))
        .trim()
        .to_string();
    if out.status.success() {
        return Ok(text);
    }
    let code = out.status.code().unwrap_or(1);
    let cause = match code {
        124 | 137 => t("timeout"),
        127 => t("missing"),
        _ => t("failed"),
    };
    let mut info = format!("{} {} · {cause} ({code})", program, args.join(" "));
    if program == "codex-update" || args.first() == Some(&"doctor") {
        info.push_str(&format!(
            "\n{text}\n{}",
            clean(&String::from_utf8_lossy(&out.stderr))
        ));
    }
    Err(info)
}
fn json(program: &str, args: &[&str]) -> Result<Value, String> {
    serde_json::from_str(&read(program, args)?)
        .map_err(|_| format!("{program} · {}", t("bad_json")))
}
pub fn user() -> String {
    read("id", &["-un"]).unwrap_or_else(|_| t("account").into())
}
pub fn status() -> Report {
    let version = read("codex", &["--version"])?;
    let mut rows = vec![format!("CLI        {version}")];
    if let Ok(p) = read("which", &["codex"]) {
        rows.push(format!("{:10} {p}", t("path")));
    }
    match json("codex", &["app-server", "daemon", "version"]) {
        Ok(v) => {
            let field = |k: &str| v[k].as_str().unwrap_or("—");
            rows.extend([
                format!(
                    "Server     {}   {}",
                    field("appServerVersion"),
                    field("status")
                ),
                format!(
                    "Daemon     {}   {}",
                    field("managedCodexVersion"),
                    field("backend")
                ),
            ]);
            if let Some(app) = v["appServerVersion"].as_str() {
                if version.split_whitespace().last() != Some(app) {
                    rows.push(t("version_mismatch").into())
                } else if v["managedCodexVersion"].is_null() {
                    rows.push(t("direct").into())
                } else if field("managedCodexVersion") != app {
                    rows.push(t("daemon_mismatch").into())
                } else {
                    rows.push(t("aligned").into())
                }
            }
        }
        Err(e) => rows.push(format!("{} · {e}", t("unverified"))),
    }
    if Path::new("/usr/bin/pacman").exists() {
        for p in ["openai-codex", "codex-update"] {
            if let Ok(v) = read("pacman", &["-Q", p]) {
                rows.push(format!("Pacman     {v}"))
            }
        }
    }
    Ok(rows.join("\n"))
}
fn inventory(v: Value, plugin: bool) -> Report {
    let list = if plugin { &v["installed"] } else { &v };
    let arr = list.as_array().ok_or(t("bad_list"))?;
    let mut rows = Vec::new();
    for item in arr {
        let name = item["name"].as_str().ok_or(t("no_name"))?;
        let state = match item["enabled"].as_bool() {
            Some(true) => t("enabled"),
            Some(false) => t("disabled"),
            None => t("unknown"),
        };
        rows.push(format!("{}   ·   {state}", clean(name)));
    }
    rows.sort();
    Ok(if rows.is_empty() {
        t("no_items").into()
    } else {
        rows.join("\n")
    })
}
fn skills() -> Report {
    let home = PathBuf::from(env::var_os("HOME").ok_or(t("no_home"))?);
    let cwd = env::current_dir().map_err(|e| e.to_string())?;
    let mut roots = vec![
        home.join(".agents/skills"),
        env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".codex"))
            .join("skills"),
        PathBuf::from("/etc/codex/skills"),
    ];
    for dir in cwd.ancestors() {
        let dir_skills = dir.join(".agents/skills");
        if !roots.contains(&dir_skills) {
            roots.push(dir_skills)
        }
        if dir.join(".git").exists() || dir == home {
            break;
        }
    }
    let mut rows = vec![t("skill_hint").into()];
    for root in roots {
        let mut dirs = vec![(root, 0)];
        while let Some((dir, depth)) = dirs.pop() {
            if dir.join("SKILL.md").is_file() {
                rows.push(clean(&dir.display().to_string()));
                continue;
            }
            if depth >= 4 {
                continue;
            }
            if let Ok(files) = fs::read_dir(dir) {
                for f in files.flatten() {
                    if f.file_type().is_ok_and(|t| t.is_dir()) {
                        dirs.push((f.path(), depth + 1))
                    }
                }
            }
        }
    }
    rows[1..].sort();
    if rows.len() == 1 {
        rows.push(t("no_files").into())
    }
    Ok(rows.join("\n"))
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    State,
    Mcp,
    Plugin,
    Skills,
    Features,
    Doctor,
    Network,
    Check,
    Status,
    Update,
    Restart,
    Confirm,
    Help(&'static str),
}
use Action::*;
pub const EXT: &[(Action, &str, &str)] = &[
    (Mcp, "Mcp_title", "Mcp_hint"),
    (Plugin, "Plugin_title", "Plugin_hint"),
    (Skills, "Skills_title", "Skills_hint"),
    (Features, "Features_title", "Features_hint"),
];
pub const DOCTOR: &[(Action, &str, &str)] = &[
    (Doctor, "Doctor_title", "Doctor_hint"),
    (Network, "Network_title", "Network_hint"),
];
pub const UPDATES: &[(Action, &str, &str)] = &[
    (Check, "Check_title", "Check_hint"),
    (Status, "Status_title", "Status_hint"),
    (Update, "Update_title", "Update_hint"),
    (Restart, "Restart_title", "Restart_hint"),
    (Confirm, "Confirm_title", "Confirm_hint"),
];
pub const COMMANDS: &[&str] = &[
    "",
    "agents",
    "exec",
    "exec resume",
    "exec fork",
    "review",
    "login",
    "logout",
    "mcp",
    "plugin",
    "app-server",
    "remote-control",
    "completion",
    "update",
    "doctor",
    "sandbox",
    "debug",
    "resume",
    "queue",
    "archive",
    "delete",
    "migrate-rollouts",
    "migrate-nfs-db",
    "unarchive",
    "fork",
    "exec-server",
    "features",
    "help",
];
impl Action {
    pub fn interactive(self) -> bool {
        matches!(self, Update | Restart | Confirm)
    }
    pub fn command(self) -> String {
        match self {
            State => "codexp status",
            Mcp => "codex mcp list --json",
            Plugin => "codex plugin list --json",
            Skills => "codexp skill",
            Features => "codex features list",
            Doctor => "codex doctor --summary --no-color",
            Network => "codex doctor --network-only --no-color",
            Check => "codex-update check",
            Status => "codex-update status",
            Update => "codex-update",
            Restart => "codex-update restart",
            Confirm => "codex-update confirm",
            Help(sub) => {
                return if sub == "help" {
                    "codex help".into()
                } else if sub.is_empty() {
                    "codex --help".into()
                } else {
                    format!("codex {sub} --help")
                }
            }
        }
        .into()
    }
    pub fn run(self) -> Report {
        match self {
            Check | Status if !updater_available() => Err(t("optional").into()),
            State => status(),
            Skills => skills(),
            Mcp => inventory(json("codex", &["mcp", "list", "--json"])?, false),
            Plugin => inventory(json("codex", &["plugin", "list", "--json"])?, true),
            _ if self.interactive() => Err(t("tty").into()),
            _ => {
                let cmd = self.command();
                let mut parts = cmd.split_ascii_whitespace();
                read(parts.next().unwrap(), &parts.collect::<Vec<_>>())
            }
        }
    }
    pub fn launch(self) -> Result<std::process::ExitStatus, String> {
        let args: &[&str] = match self {
            Update => &[],
            Restart => &["restart"],
            Confirm => &["confirm"],
            _ => return Err(t("not_tty").into()),
        };
        Command::new("codex-update")
            .args(args)
            .status()
            .map_err(|e| format!("codex-update · {e}"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_public_labels() {
        let s = inventory(
            serde_json::json!([{"name":"docs","enabled":true,"env":{"demo":"PRIVATE"}}]),
            false,
        )
        .unwrap();
        assert_eq!(s, "docs   ·   enabled");
        assert!(inventory(serde_json::json!({}), true).is_err())
    }
    #[test]
    fn never_run_update_as_probe() {
        for a in [Update, Restart, Confirm] {
            assert!(a.run().is_err())
        }
    }
}
