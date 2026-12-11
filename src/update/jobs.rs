use super::*;
use std::os::unix::fs::OpenOptionsExt;
fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
fn code(status: &str) -> u8 {
    match status {
        "SUCCEEDED" | "UP_TO_DATE" => 0,
        "BUSY" => 2,
        "QUEUED" | "RUNNING" | "WAITING_CONFIRMATION" => 3,
        "DEFERRED" => 4,
        _ => 1,
    }
}
fn receipt(work: &Path, r: &Value) -> Result<()> {
    save(work, "receipt.json", r)
}
fn phase(work: &Path, r: &mut Value, s: &str) -> Result<()> {
    r["phase"] = json!(s);
    receipt(work, r)
}
fn summary(work: &Path, r: &Value, live: bool) -> String {
    let status = field(r, "status");
    let step = field(r, "phase");
    let mut rows = vec![format!("{} · {} · {}", status, field(r, "target"), step)];
    if let Some(text) = match step {
        "PRECHECK" => Some(t("precheck")),
        "RESOLVING" => Some(t("resolving")),
        "STAGING" => Some(t("staging")),
        "PROMOTING" | "RESTARTING" => Some(t("restarting")),
        "PROMOTING_CLI" | "VERIFYING_DAEMON" | "VERIFYING" => Some(t("verifying")),
        _ => None,
    } {
        if status == "RUNNING" {
            rows.push(text.into());
        }
    }
    if status == "WAITING_CONFIRMATION" && r["before"].is_object() {
        let before = &r["before"];
        rows.push(format!(
            "CLI {} · daemon {} · app-server {} → {}",
            field(before, "cliVersion"),
            field(before, "managedCodexVersion"),
            field(before, "appServerVersion"),
            field(r, "target")
        ));
    }
    let v = &r["verification"];
    if !v.is_null() {
        rows.push(format!(
            "CLI {} · daemon {} · app-server {} · PID {}",
            field(v, "cliVersion"),
            field(v, "managedCodexVersion"),
            field(v, "appServerVersion"),
            v["pid"]
                .as_u64()
                .map(|n| n.to_string())
                .unwrap_or_else(|| "—".into())
        ));
    }
    if let Some(e) = r["error"].as_str() {
        rows.push(e.into());
    }
    if let Some(s) = r["remoteControl"].as_str() {
        rows.push(format!("Remote Control   {s}"));
    }
    if r["remoteBefore"] == "connected" && r["remoteControl"] != "connected" && code(status) == 0 {
        rows.push(t("verify_remote").into());
    }
    if r["pathPending"] == true {
        rows.push(t("fix_path").into());
    }
    if r["pairPending"] == true {
        rows.push(t("pair_needed").into());
    }
    if r["restartPending"] == true && status == "DEFERRED" {
        rows.push(t("need_restart").into());
    }
    let id = work.file_name().unwrap().to_string_lossy();
    match status {
        "WAITING_CONFIRMATION" => rows.push(format!("codexp update confirm {id}")),
        "QUEUED" | "RUNNING" => rows.push(format!(
            "{}  codexp update status {id} --watch",
            t("background")
        )),
        "DEFERRED" => rows.push(t("deferred").into()),
        "BUSY" => rows.push(t("busy").into()),
        "SUCCEEDED" if live && v["pid"].is_number() && v["pid"] != r["before"]["pid"] => {
            rows.push(t("reconnect").into())
        }
        "FAILED" | "INTERRUPTED" | "ENQUEUE_FAILED" => rows.push(t("recovery").into()),
        _ => (),
    }
    rows.push(work.display().to_string());
    crate::book::clean(&rows.join("\n"))
}
fn request_path(state: &Path, id: Option<&str>) -> Result<PathBuf> {
    if let Some(id) = id {
        ensure!(valid_id(id), t("bad_id"));
        return Ok(state.join(id));
    }
    let mut newest = None;
    let mut latest = f64::NEG_INFINITY;
    for entry in fs::read_dir(state).context(t("no_request"))? {
        let entry = entry?;
        if !valid_id(&entry.file_name().to_string_lossy()) || !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        if !path.join("request.json").is_file() {
            continue;
        }
        let req = load(&path.join("request.json"))?;
        let when = req["requested"].as_f64().context(t("bad_id"))?;
        if when > latest {
            latest = when;
            newest = Some(path)
        }
    }
    newest.context(t("no_request"))
}
fn waiting(work: &Path, r: &mut Value, limit: Duration) -> Result<bool> {
    let start = Instant::now();
    r["status"] = json!("WAITING_CONFIRMATION");
    r["confirmationExpires"] = json!(now() + limit.as_secs_f64());
    phase(work, r, "WAITING_CONFIRMATION")?;
    while start.elapsed() < limit {
        if work.join("no-open-chats").is_file() {
            r["status"] = json!("RUNNING");
            r["confirmationReceived"] = json!(now());
            return Ok(true);
        }
        thread::sleep(Duration::from_millis(250));
    }
    Ok(false)
}
fn unit(id: &str) -> String {
    format!("codexp-update-{id}.service")
}
impl Host {
    fn read_status(&self, work: &Path, req: &Value) -> Result<Value> {
        let id = field(req, "id");
        ensure!(
            valid_id(id) && work == self.state.join(id) && !work.is_symlink(),
            t("bad_id")
        );
        let path = work.join("receipt.json");
        let read = || -> Result<Value> {
            if path.exists() {
                load(&path)
            } else {
                Ok(json!({"status":"QUEUED","target":req["target"]}))
            }
        };
        let mut r = read()?;
        if code(field(&r, "status")) == 3 {
            let alive = match req["engine"].as_str() {
                Some("foreground") => {
                    let f = File::open(work.join("worker.claim"))?;
                    match f.try_lock() {
                        Ok(()) => false,
                        Err(fs::TryLockError::WouldBlock) => true,
                        Err(e) => return Err(e.into()),
                    }
                }
                Some("codexp") => {
                    let out = self.run(
                        None,
                        Path::new("/usr/bin/systemctl"),
                        &["--user", "show", &unit(id), "--property=ActiveState,Job"],
                        5,
                    )?;
                    ensure!(
                        out.contains("ActiveState=") && out.contains("Job="),
                        t("unverified")
                    );
                    out.lines().any(|s| {
                        matches!(
                            s,
                            "ActiveState=activating"
                                | "ActiveState=active"
                                | "ActiveState=deactivating"
                        ) || s.strip_prefix("Job=").is_some_and(|j| !j.is_empty())
                    })
                }
                _ => {
                    let out = self.run(
                        None,
                        Path::new("/usr/bin/systemctl"),
                        &[
                            "--user",
                            "list-units",
                            "--no-legend",
                            "--plain",
                            &format!("*codex-update@{id}.service"),
                        ],
                        5,
                    )?;
                    out.split_whitespace()
                        .any(|s| matches!(s, "active" | "activating" | "deactivating"))
                }
            };
            r = read()?;
            if !alive && code(field(&r, "status")) == 3 {
                r["status"] = json!(if work.join("enqueue-error.json").exists() {
                    "ENQUEUE_FAILED"
                } else {
                    "INTERRUPTED"
                });
            }
        }
        Ok(r)
    }
    pub fn status(
        &self,
        id: Option<&str>,
        watch: bool,
        mut ask: bool,
        json_output: bool,
    ) -> Result<(u8, String)> {
        let work = request_path(&self.state, id)?;
        let req = load(&work.join("request.json")).context(t("no_request"))?;
        let mut prior = Value::Null;
        loop {
            let r = self.read_status(&work, &req)?;
            let exit = code(field(&r, "status"));
            let text = if json_output {
                serde_json::to_string_pretty(&r)?
            } else {
                summary(&work, &r, watch)
            };
            if !watch || exit != 3 {
                return Ok((exit, text));
            }
            if r != prior {
                println!("{text}");
                prior = r.clone();
            }
            if ask && r["status"] == "WAITING_CONFIRMATION" {
                let flag = work.join("no-open-chats");
                if !flag.exists() {
                    println!("{}", t("ten_minutes"));
                    if !no_chats()? {
                        return Ok((4, format!("codexp update confirm {}", field(&req, "id"))));
                    }
                    if r["confirmationExpires"].as_f64().is_some_and(|n| n > now())
                        && self.read_status(&work, &req)?["status"] == "WAITING_CONFIRMATION"
                        && !flag.exists()
                    {
                        create(&flag)?;
                        File::open(&work)?.sync_all()?;
                    }
                }
                ask = false;
            }
            thread::sleep(Duration::from_millis(500));
        }
    }
    pub fn start(&self, target: Option<&str>, restart: bool) -> Result<(u8, String)> {
        let Some(active) = selected() else {
            return Ok((0, t("absent").into()));
        };
        if self.method(&active) == "system"
            && !self.home.join(".codex").is_dir()
            && !exists(&self.cli)
        {
            return Ok((0, t("no_profile").into()));
        }
        self.guard(&active)?;
        let managed = self.managed();
        ensure!(managed || tty(), t("tty"));
        let before = self.snapshot(&active)?;
        if tty() {
            println!(
                "CLI {} · daemon {} · app-server {}",
                field(&before, "cliVersion"),
                field(&before, "managedCodexVersion"),
                field(&before, "appServerVersion")
            );
            println!(
                "{}",
                t(if restart {
                    "Restart_hint"
                } else if managed {
                    "plan_pair"
                } else if active != self.cli {
                    "plan_copy"
                } else if before["status"] == "running" {
                    "plan_direct"
                } else {
                    "plan_cli"
                })
            );
        }
        ensure!(
            !restart || (before["status"] == "running" && active == self.cli),
            t("restart_need")
        );
        if !managed && active != self.cli && !yes(t("copy_prompt"))? {
            return Ok((4, t("deferred").into()));
        }
        let action = if restart {
            "restart-check"
        } else if target.is_some() {
            "paired-update"
        } else {
            "latest-update"
        };
        let target = if restart {
            Some(field(
                &before,
                if managed {
                    "managedCodexVersion"
                } else {
                    "cliVersion"
                },
            ))
        } else {
            target
        };
        let id = fresh()?;
        mkdir(&self.state)?;
        self.guard(&active)?;
        let work = self.state.join(&id);
        fs::create_dir(&work)?;
        File::open(&self.state)?.sync_all()?;
        let req = json!({"id":id,"action":action,"executor":self.user,"requested":now(),"target":target,
            "engine":if managed{"codexp"}else{"foreground"},"launcher":active});
        if !managed {
            println!("{}", work.display());
            return self.execute(&work, &req, &active, false);
        }
        save(&work, "request.json", &req)?;
        let exe = env::current_exe()?;
        let result = self.run(
            None,
            Path::new("/usr/bin/systemd-run"),
            &[
                "--user",
                "--no-block",
                "--quiet",
                "--unit",
                &unit(&id),
                "--property=Type=oneshot",
                "--property=KillMode=process",
                "--property=TimeoutStartSec=infinity",
                "--property=UMask=0077",
                "--setenv=PATH=/usr/bin:/bin",
                &format!("--setenv=CODEXP_LANG={}", crate::i18n::lang()),
                "--",
                exe.to_str().context("path")?,
                "update",
                "--worker",
                &id,
            ],
            15,
        );
        if let Err(e) = result {
            save(&work, "enqueue-error.json", &json!({"error":e.to_string()}))?;
            bail!("{e}\ncodexp update status {id}")
        }
        println!("codexp update confirm {id}");
        if tty() {
            self.status(Some(&id), true, true, false)
        } else {
            Ok((0, String::new()))
        }
    }
    pub fn worker(&self, id: &str) -> Result<(u8, String)> {
        ensure!(valid_id(id), t("bad_id"));
        let work = self.state.join(id);
        self.guard(&self.cli)?;
        ensure!(self.managed() && !work.is_symlink(), t("changed"));
        let req = load(&work.join("request.json"))?;
        ensure!(
            req["id"] == id
                && req["executor"] == self.user
                && (req["engine"].is_null() || req["engine"] == "codexp"),
            t("bad_id")
        );
        match field(&req, "action") {
            "latest-update" => ensure!(req["target"].is_null(), t("bad_version")),
            "paired-update" | "restart-check" => {
                stable(field(&req, "target"))?;
            }
            _ => bail!(t("bad_id")),
        }
        self.execute(&work, &req, &self.cli, true)
    }
    fn execute(
        &self,
        work: &Path,
        req: &Value,
        active: &Path,
        managed: bool,
    ) -> Result<(u8, String)> {
        ensure!(!exists(&work.join("receipt.json")), t("busy"));
        let claim = create(&work.join("worker.claim"))?;
        claim.try_lock()?;
        if !managed {
            save(work, "request.json", req)?;
        }
        let lock = File::options()
            .mode(0o600)
            .append(true)
            .create(true)
            .open(self.state.join("update.lock"))?;
        let mut r = json!({"request":req,"target":req["target"],"phase":"PRECHECK","status":"RUNNING","started":now(),"recovery":t("recovery")});
        let status = match lock.try_lock() {
            Err(fs::TryLockError::WouldBlock) => "BUSY",
            Err(e) => return Err(e.into()),
            Ok(()) => match self.perform(work, &mut r, active, managed) {
                Ok(status) => status,
                Err(e) => {
                    r["error"] = json!(format!("{e:#}"));
                    r["rollback"] = json!("NOT_ATTEMPTED_STATE_COMPATIBILITY_UNKNOWN");
                    "FAILED"
                }
            },
        };
        r["status"] = json!(status);
        r["finished"] = json!(now());
        if code(status) == 0 {
            r["phase"] = json!("COMPLETE");
        }
        receipt(work, &r)?;
        Ok((code(status), summary(work, &r, true)))
    }

    fn perform(
        &self,
        work: &Path,
        r: &mut Value,
        active: &Path,
        managed: bool,
    ) -> Result<&'static str> {
        receipt(work, r)?;
        self.guard(active)?;
        ensure!(managed == self.managed(), t("changed"));
        let before = self.snapshot(active)?;
        let previous = if active == self.cli {
            Some(self.cli.read_link()?)
        } else {
            None
        };
        let release = if managed {
            Some(self.daemon.canonicalize()?)
        } else {
            None
        };
        r["current"] = before.clone();
        r["before"] = before.clone();
        r["previousCliLink"] = json!(previous);
        if let Some(p) = &release {
            r["previousRelease"] = json!(p.ancestors().nth(2));
        }
        let restart = r["request"]["action"] == "restart-check";
        if r["request"]["action"] == "latest-update" {
            phase(work, r, "RESOLVING")?;
            r["target"] = json!(self.latest(work)?);
            r["targetSource"] = json!("npm:@openai/codex@latest");
        }
        let target = field(r, "target").to_owned();
        let wanted = stable(&target)?;
        let cli = field(&before, "cliVersion");
        let running = before["status"] == "running";
        let server = field(&before, "appServerVersion");
        if restart {
            ensure!(
                running && target == if managed { server } else { cli },
                t("changed")
            );
        } else {
            ensure!(
                wanted >= stable(cli)? && (!running || wanted >= stable(server)?),
                t("downgrade")
            );
            if cli == target && (!running || server == target) {
                r["verification"] = before;
                return Ok("UP_TO_DATE");
            }
        }
        if running {
            r["remoteBefore"] = json!(self.remote().unwrap_or_else(|_| "unknown".into()));
        }
        let install = !restart && (cli != target || managed);
        let binary = if install {
            if !managed {
                println!("{} · CLI {cli} → {target}", t("staging"));
            }
            phase(work, r, "STAGING")?;
            Some(self.stage(work, &target)?)
        } else {
            None
        };
        if managed {
            if !waiting(work, r, Duration::from_secs(600))? {
                return Ok("DEFERRED");
            }
        } else if install && !no_chats()? {
            return Ok("DEFERRED");
        }
        self.guard(active)?;
        ensure!(
            self.managed() == managed
                && (managed || selected().as_deref() == Some(active))
                && self.cli.read_link().ok() == previous
                && self.snapshot(active)? == before
                && (!managed || Some(self.daemon.canonicalize()?) == release),
            t("changed")
        );
        if install {
            let staged = load(&work.join("staged.json"))?;
            ensure!(
                staged["version"] == target
                    && self.cli_version(&work.join("stage").join(LAUNCH))? == target,
                t("changed")
            );
        }
        let mut expected_pid = before["pid"].clone();
        if managed && (restart || server != target) {
            if restart {
                phase(work, r, "RESTARTING")?;
                self.run(
                    Some(work),
                    active,
                    &["app-server", "daemon", "restart"],
                    180,
                )?;
            } else {
                let exe = binary.as_ref().context(t("bad_version"))?;
                phase(work, r, "PROMOTING")?;
                self.run(
                    Some(work),
                    exe,
                    &["app-server", "daemon", "update", "--from-cli", "--yes"],
                    180,
                )?;
                self.run(Some(work), exe, &["app-server", "daemon", "start"], 120)?;
            }
            phase(work, r, "VERIFYING_DAEMON")?;
            let daemon = self.snapshot(binary.as_deref().unwrap_or(active))?;
            ensure!(
                daemon["pid"] != before["pid"] && daemon["managedCodexVersion"] == target,
                t("restart_error")
            );
            expected_pid = daemon["pid"].clone();
            r["daemonAfterRestart"] = daemon;
        }
        if install {
            phase(work, r, "PROMOTING_CLI")?;
            self.promote_cli(work, previous.as_deref())?;
            ensure!(self.cli_version(&self.cli)? == target, t("bad_version"));
            if !managed {
                r["pathPending"] = json!(selected().as_ref() != Some(&self.cli));
                println!("CLI {target} · {}\n{}", self.cli.display(), t("hash_tip"));
                if r["pathPending"] == true {
                    println!("{}", t("fix_path"));
                }
            }
        }
        phase(work, r, "VERIFYING")?;
        ensure!(self.managed() == managed, t("changed"));
        let mut check = self.snapshot(&self.cli)?;
        if managed {
            ensure!(
                check["pid"] == expected_pid
                    && check["managedCodexVersion"] == target
                    && check["cliVersion"] == if restart { cli } else { &target },
                t("restart_error")
            );
            if check["cliVersion"] != check["appServerVersion"] {
                r["pairPending"] = json!(true);
            }
        } else if running && (restart || server != target) {
            r["restartPending"] = json!(true);
            r["verification"] = check.clone();
            phase(work, r, "RESTARTING")?;
            let Some(after) = self.restart_direct(work, &before, &target)? else {
                return Ok("DEFERRED");
            };
            check = after;
            r["restartPending"] = json!(false);
        } else {
            ensure!(
                check["cliVersion"] == target && (!running || check["appServerVersion"] == target),
                t("changed")
            );
        }
        r["verification"] = check;
        if running {
            r["remoteControl"] = json!(self.remote().unwrap_or_else(|_| "unknown".into()));
        }
        Ok("SUCCEEDED")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confirmation_expires_without_switching() {
        let d = env::temp_dir().join(fresh().unwrap());
        mkdir(&d).unwrap();
        let mut r = json!({});
        assert!(!waiting(&d, &mut r, Duration::ZERO).unwrap());
        assert_eq!(
            load(&d.join("receipt.json")).unwrap()["status"],
            "WAITING_CONFIRMATION"
        );
        create(&d.join("no-open-chats")).unwrap();
        assert!(waiting(&d, &mut r, Duration::from_secs(1)).unwrap());
        fs::remove_dir_all(d).unwrap()
    }
    #[test]
    fn exit_codes() {
        for (state, c) in [
            ("SUCCEEDED", 0),
            ("UP_TO_DATE", 0),
            ("FAILED", 1),
            ("BUSY", 2),
            ("QUEUED", 3),
            ("RUNNING", 3),
            ("WAITING_CONFIRMATION", 3),
            ("DEFERRED", 4),
            ("INTERRUPTED", 1),
        ] {
            assert_eq!(code(state), c);
        }
    }
}
