use super::*;
pub fn boot(h: &Host) -> Value {
    let ctl = |args: &[&str]| h.run(None, Path::new("/usr/bin/systemctl"), args, 5);
    let linger = h
        .run(
            None,
            Path::new("/usr/bin/loginctl"),
            &["show-user", &h.uid.to_string(), "-p", "Linger", "--value"],
            5,
        )
        .ok();
    let list = ctl(&[
        "--user",
        "list-unit-files",
        "*codex*.service",
        "--no-legend",
        "--no-pager",
    ]);
    let mut result = json!({"state":if list.is_ok(){"undetected"}else{"unknown"},"linger":linger});
    if let Ok(list) = list {
        for unit in list
            .lines()
            .filter_map(|s| s.split_whitespace().next())
            .filter(|s| !s.contains('@') && s.ends_with(".service"))
            .take(24)
        {
            let Ok(details) = ctl(&[
                "--user",
                "show",
                unit,
                "-p",
                "ExecStart,ActiveState,ConditionResult,UnitFileState",
            ]) else {
                continue;
            };
            if !details.contains(&format!(
                "argv[]={} app-server daemon start ;",
                h.cli.display()
            )) {
                continue;
            }
            let prop = |key: &str| {
                details
                    .lines()
                    .find_map(|s| s.strip_prefix(key))
                    .unwrap_or("unknown")
            };
            let state = match (
                prop("UnitFileState="),
                prop("ConditionResult="),
                linger.as_deref(),
            ) {
                ("enabled", "no", _) => "condition-failed",
                ("enabled", _, Some("yes")) => "boot",
                ("enabled", _, Some("no")) => "login",
                ("disabled", _, _) => "disabled",
                _ => "unknown",
            };
            result =
                json!({"state":state,"unit":unit,"service":prop("ActiveState="),"linger":linger});
            if state == "boot" {
                break;
            }
        }
    }
    result
}
pub fn boot_guide(v: &Value) -> String {
    let mut rows = vec![format!(
        "systemd  ·  {}   ·   linger {}",
        field(v, "state"),
        field(v, "linger")
    )];
    if let Some(unit) = v["unit"].as_str() {
        rows.push(format!("{unit}  ·  {}", field(v, "service")));
        rows.push(format!("systemctl --user status {unit}"));
        if v["state"] == "disabled" {
            rows.push(format!(
                "{}  systemctl --user enable {unit}",
                t("boot_enable")
            ));
        }
        if v["linger"] == "no" {
            rows.push(t("linger_tip").into());
        }
    } else {
        rows.push(t("boot_unknown").into());
    }
    rows.push(t("boot_note").into());
    rows.join("\n")
}
fn next(v: &Value) -> &'static str {
    let running = v["status"] == "running";
    let managed = v["mode"] == "managed";
    if v["mode"] == "absent" {
        return "absent";
    }
    if v["method"] == "system" && v["profile"] == false {
        return "no_profile";
    }
    if v["shadowed"] == true {
        return "fix_path";
    }
    if v["supported"] != true {
        return "unsupported";
    }
    if v["status"] == "unknown" {
        return "unverified";
    }
    if managed
        && (!running
            || v["managedCodexVersion"].is_null()
            || v["managedCodexVersion"] != v["appServerVersion"])
    {
        return "misaligned";
    }
    if managed && v["autoUpdateEnabled"] != false {
        return "auto_on";
    }
    if v["verified"] != true {
        return "unverified";
    }
    if running && !managed && v["restartSupported"] == false {
        return "bad_peer";
    }
    if v["latest"].is_string() {
        let Ok(target) = stable(field(v, "latest")) else {
            return "bad_version";
        };
        for key in ["cliVersion", "managedCodexVersion", "appServerVersion"] {
            if v[key]
                .as_str()
                .and_then(|s| stable(s).ok())
                .is_some_and(|x| x > target)
            {
                return "downgrade";
            }
        }
        if v["latest"] != v["cliVersion"] || (managed && v["latest"] != v["managedCodexVersion"]) {
            return if managed {
                "plan_pair"
            } else if v["method"] == "system" {
                "plan_copy"
            } else if running {
                "plan_direct"
            } else {
                "plan_cli"
            };
        }
    }
    if running && v["cliVersion"] != v["appServerVersion"] {
        if managed {
            return "pair_needed";
        }
        if v["method"] == "system" {
            return "plan_copy";
        }
        if stable(field(v, "appServerVersion")).ok() > stable(field(v, "cliVersion")).ok() {
            return "downgrade";
        }
        return "need_restart";
    }
    if v["latest"].is_string() {
        return "current";
    }
    if managed {
        "aligned"
    } else if running {
        "direct"
    } else {
        "only_cli"
    }
}
pub fn render(v: &Value) -> String {
    if v["mode"] == "absent" {
        return t("absent").into();
    }
    if v["next"] == "no_profile" {
        return t("no_profile").into();
    }
    let mut lines = vec![
        format!(
            "CLI           {}  ·  {}",
            field(v, "cliVersion"),
            match field(v, "method") {
                "personal-npm" => t("personal_npm"),
                "system" => t("system_cli"),
                other => other,
            }
        ),
        format!("{:<13} {}", t("path"), field(v, "launcher")),
    ];
    if let Some(pkg) = v["pacman"].as_str() {
        lines.push(format!(
            "Pacman        {pkg}  ·  {}",
            if v["method"] == "system" {
                t("active")
            } else {
                t("separate")
            }
        ));
    } else if let Some(version) = v["systemVersion"].as_str() {
        lines.push(format!("/usr/bin      {version}"));
    }
    lines.push(format!(
        "Daemon        {}  ·  {}",
        field(v, "managedCodexVersion"),
        match field(v, "mode") {
            "managed" => t("managed_mode"),
            "direct" => t("direct_mode"),
            _ => t("cli_mode"),
        }
    ));
    lines.push(format!(
        "App-server    {}  ·  {}",
        field(v, "appServerVersion"),
        match field(v, "status") {
            "running" => t("running"),
            "stopped" => t("stopped"),
            other => other,
        }
    ));
    lines.push(format!(
        "Remote Control   {}",
        match field(v, "remoteControl") {
            "connected" => t("connected"),
            "disabled" => t("disabled"),
            "unknown" => t("unknown"),
            other => other,
        }
    ));
    let boot = &v["boot"];
    lines.push(format!(
        "Boot          {}  ·  linger {}",
        match field(boot, "state") {
            "boot" => t("at_boot"),
            "login" => t("at_login"),
            "disabled" => t("disabled"),
            "condition-failed" => t("condition_fail"),
            "undetected" => t("no_service"),
            _ => t("unknown"),
        },
        field(boot, "linger")
    ));
    if boot["unit"].is_string() {
        lines.push(format!(
            "              {}  ·  {}",
            field(boot, "unit"),
            field(boot, "service")
        ))
    }
    if v["latest"].is_string() {
        lines.push(format!("npm latest    {}", field(v, "latest")))
    }
    lines.push(format!("→ {}", t(next(v))));
    if v["pacman"].is_string() {
        lines.push(t("pacman_note").into())
    }
    if !v["latest"].is_string() && v["supported"] == true {
        lines.push(t("plan_tip").into())
    }
    crate::book::clean(&lines.join("\n"))
}
impl Host {
    pub fn inspect(&self, plan: bool) -> Result<Value> {
        let Some(active) = selected() else {
            return Ok(json!({"mode":"absent"}));
        };
        let method = self.method(&active);
        let profile = self.home.join(".codex").is_dir();
        if method == "system" && !profile && !exists(&self.cli) {
            return Ok(
                json!({"mode":"cli-only","method":method,"profile":false,"launcher":active,"destination":self.cli,"next":"no_profile"}),
            );
        }
        let probe = self.present() || self.managed();
        let mut v = if probe && profile {
            self.current(&active)
                .unwrap_or_else(|_| json!({"status":"unknown"}))
        } else {
            json!({"status":"stopped"})
        };
        let version = self.cli_version(&active)?;
        let managed = self.managed() || v["managedCodexVersion"].is_string();
        v["mode"] = json!(if managed {
            "managed"
        } else if v["status"] == "running" {
            "direct"
        } else {
            "cli-only"
        });
        v["launcher"] = json!(active);
        v["destination"] = json!(self.cli);
        v["method"] = json!(method);
        v["profile"] = json!(profile);
        v["shadowed"] = json!(active != self.cli && self.cli.is_symlink());
        v["supported"] = json!(self.guard(&active).is_ok());
        if managed {
            v["autoUpdateEnabled"] =
                load(&self.settings).unwrap_or_default()["updater"]["autoUpdateEnabled"].clone();
        }
        v["verified"] = json!(
            stable(&version).is_ok()
                && (!probe
                    || (v["cliVersion"] == version
                        && v["socketPath"] == json!(self.socket)
                        && (!managed || self.verify_pid(&mut v).is_ok())
                        && (v["status"] != "running"
                            || stable(field(&v, "appServerVersion")).is_ok())))
        );
        if !managed && v["status"] == "running" && v["verified"] == true {
            v["restartSupported"] = json!(self.direct_verified(field(&v, "appServerVersion")));
        }
        v["cliVersion"] = json!(version);
        if self.system.exists() {
            v["systemVersion"] = json!(if method == "system" {
                Some(version)
            } else {
                self.cli_version(&self.system).ok()
            });
            if let Ok(pkg) = self.run(
                None,
                Path::new("/usr/bin/pacman"),
                &["-Q", "openai-codex"],
                5,
            ) {
                v["pacman"] = json!(pkg);
            }
        }
        v["boot"] = boot(self);
        v["remoteControl"] = json!(if v["status"] == "running"
            && v["socketPath"] == json!(self.socket)
        {
            self.remote().unwrap_or_else(|_| "unknown".into())
        } else if v["status"] == "stopped" {
            "—".into()
        } else {
            "unknown".into()
        });
        if plan && (profile || method != "system") {
            v["latest"] = json!(self.preview()?);
        }
        v["next"] = json!(next(&v));
        Ok(v)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actionable() {
        let mut v = json!({"mode":"direct","status":"running","verified":true,"method":"personal-npm","supported":true,
            "cliVersion":"1.1.0","appServerVersion":"1.0.0","pacman":"openai-codex 0.1.0-1"});
        assert_eq!(next(&v), "need_restart");
        v["mode"] = json!("managed");
        assert_eq!(next(&v), "misaligned");
        v["managedCodexVersion"] = json!("1.0.0");
        v["autoUpdateEnabled"] = json!(false);
        assert_eq!(next(&v), "pair_needed");
        v["managedCodexVersion"] = json!("1.1.0");
        v["appServerVersion"] = json!("1.1.0");
        assert_eq!(next(&v), "aligned");
        v["latest"] = json!("1.2.0");
        assert_eq!(next(&v), "plan_pair");
        v["latest"] = json!("1.1.0");
        assert_eq!(next(&v), "current");
    }
}
