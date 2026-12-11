use crate::book::clean;
use crate::i18n::t;
use serde_json::Value;
use std::{
    env, fs,
    path::PathBuf,
    process::{Command, Stdio},
};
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
    if args.first() == Some(&"doctor") {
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
    Boot,
    Plan,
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
    (Plan, "Plan_title", "Plan_hint"),
    (Update, "Update_title", "Update_hint"),
    (Restart, "Restart_title", "Restart_hint"),
    (Confirm, "Confirm_title", "Confirm_hint"),
    (Status, "Status_title", "Status_hint"),
    (Boot, "Boot_title", "Boot_hint"),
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
            Check => "codexp update check",
            Boot => "codexp update boot",
            Plan => "codexp update plan",
            Status => "codexp update status",
            Update => "codexp update",
            Restart => "codexp update restart",
            Confirm => "codexp update confirm",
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
            State | Check => crate::update::read("check"),
            Boot => crate::update::read("boot"),
            Plan => crate::update::read("plan"),
            Status => crate::update::read("status"),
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
        Command::new(env::current_exe().map_err(|e| e.to_string())?)
            .env("CODEXP_LANG", crate::i18n::lang())
            .arg("update")
            .args(args)
            .status()
            .map_err(|e| format!("codexp update · {e}"))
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
