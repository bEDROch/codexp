use super::*;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::process::{Command, Stdio};

pub const LAUNCH: &str = "node_modules/@openai/codex/bin/codex.js";
pub const SYSTEM: &str = "/usr/bin/codex";
pub const NPM: &str = "/usr/bin/npm";
pub const REGISTRY: &str = "https://registry.npmjs.org/";

pub fn stable(s: &str) -> Result<[u64; 3]> {
    let mut v = [0; 3];
    let mut parts = s.split('.');
    for item in &mut v {
        let p = parts.next().context(t("bad_version"))?;
        *item = p.parse().context(t("bad_version"))?;
        ensure!(item.to_string() == p, t("bad_version"));
    }
    ensure!(parts.next().is_none() && v != [0; 3], t("bad_version"));
    Ok(v)
}
pub fn valid_id(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}
pub fn fresh() -> Result<String> {
    let id = fs::read_to_string("/proc/sys/kernel/random/uuid")?
        .trim()
        .replace('-', "");
    ensure!(valid_id(&id), "UUID");
    Ok(id)
}
pub fn mkdir(p: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(p)?;
    Ok(())
}
pub fn create(p: &Path) -> Result<File> {
    Ok(File::options()
        .mode(0o600)
        .create_new(true)
        .write(true)
        .open(p)?)
}
pub fn save(dir: &Path, name: &str, v: &Value) -> Result<()> {
    let tmp = dir.join(format!(".{}.tmp", fresh()?));
    let mut f = create(&tmp)?;
    serde_json::to_writer_pretty(&mut f, v)?;
    writeln!(f)?;
    f.sync_all()?;
    fs::rename(tmp, dir.join(name))?;
    File::open(dir)?.sync_all()?;
    Ok(())
}
pub fn load(p: &Path) -> Result<Value> {
    serde_json::from_reader(File::open(p).with_context(|| p.display().to_string())?)
        .context(t("bad_json"))
}
pub fn exists(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}
pub fn account() -> Result<(PathBuf, String, u32)> {
    use std::ffi::CStr;
    // getpwuid_r writes into caller-owned storage. Copy both strings before dropping it.
    unsafe {
        let uid = libc::getuid();
        ensure!(uid == libc::geteuid() && uid != 0, t("no_root"));
        let mut buf = [0 as libc::c_char; 16384];
        let mut pw = std::mem::zeroed();
        let mut found = std::ptr::null_mut();
        ensure!(
            libc::getpwuid_r(uid, &mut pw, buf.as_mut_ptr(), buf.len(), &mut found) == 0
                && !found.is_null(),
            t("no_home")
        );
        Ok((
            CStr::from_ptr(pw.pw_dir).to_str()?.into(),
            CStr::from_ptr(pw.pw_name).to_str()?.into(),
            uid,
        ))
    }
}
pub fn selected() -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .filter_map(|d| std::path::absolute(d.join("codex")).ok())
        .find(|p| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0)
        })
}
fn private_dir(p: &Path, uid: u32) -> bool {
    p.metadata()
        .is_ok_and(|m| m.is_dir() && m.uid() == uid && m.mode() & 0o077 == 0)
        && p.canonicalize().is_ok_and(|d| d == p)
}
fn staged_state(path: &Path, uid: u32) -> Option<PathBuf> {
    let work = path
        .ancestors()
        .find(|d| d.join("stage").join(LAUNCH) == path)?;
    let root = work.parent()?;
    (valid_id(work.file_name()?.to_str()?)
        && private_dir(root, uid)
        && private_dir(work, uid)
        && work.join("staged.json").is_file())
    .then(|| root.to_owned())
}
pub struct Host {
    pub home: PathBuf,
    pub user: String,
    pub uid: u32,
    pub cli: PathBuf,
    pub state: PathBuf,
    pub socket: PathBuf,
    pub daemon: PathBuf,
    pub settings: PathBuf,
    pub pidfile: PathBuf,
    pub system: PathBuf,
    pub npm: PathBuf,
}
impl Host {
    pub fn new() -> Result<Self> {
        let (home, user, uid) = account()?;
        ensure!(
            env::var_os("HOME").as_deref() == Some(home.as_os_str())
                && env::var_os("CODEX_HOME").is_none_or(|d| d == home.join(".codex")),
            t("bad_home")
        );
        Ok(Self::at(home, user, uid))
    }
    pub fn at(home: PathBuf, user: String, uid: u32) -> Self {
        let cli = home.join(".local/bin/codex");
        // An existing staged launcher identifies its private store, including the old lock and receipts.
        let state = cli
            .canonicalize()
            .ok()
            .and_then(|p| staged_state(&p, uid))
            .unwrap_or_else(|| home.join(".local/state/codex-update"));
        Self {
            cli,
            state,
            uid,
            user,
            daemon: home.join(".codex/packages/app-server-daemon/current/bin/codex"),
            settings: home.join(".codex/app-server-daemon/settings.json"),
            pidfile: home.join(".codex/app-server-daemon/daemon.pid"),
            socket: home.join(".codex/app-server-control/app-server-control.sock"),
            home,
            system: SYSTEM.into(),
            npm: NPM.into(),
        }
    }
    pub fn managed(&self) -> bool {
        exists(&self.daemon) || exists(&self.settings)
    }
    pub fn present(&self) -> bool {
        exists(&self.socket)
            || exists(&self.pidfile)
            || exists(self.daemon.ancestors().nth(2).unwrap())
    }
    pub fn method(&self, active: &Path) -> &'static str {
        let Ok(dest) = active.canonicalize() else {
            return "unknown";
        };
        if active == self.cli
            && active.is_symlink()
            && (dest == self.home.join(".local/lib").join(LAUNCH)
                || staged_state(&dest, self.uid).as_ref() == Some(&self.state))
        {
            return "personal-npm";
        }
        if self.system.canonicalize().as_ref().ok() == Some(&dest) {
            return "system";
        }
        if dest.ends_with(LAUNCH) {
            return "npm";
        }
        if dest.to_string_lossy().contains("/Cellar/")
            || dest.to_string_lossy().contains("/Caskroom/")
        {
            return "homebrew";
        }
        "unknown"
    }
    pub fn guard(&self, active: &Path) -> Result<()> {
        for p in [
            self.cli.parent().unwrap(),
            &self.state,
            &self.home.join(".codex"),
        ] {
            for a in p.ancestors() {
                ensure!(!a.is_symlink(), t("redirected"))
            }
        }
        if exists(&self.state) {
            ensure!(private_dir(&self.state, self.uid), t("redirected"))
        }
        if self.cli.is_symlink() && active != self.cli {
            bail!(t("fix_path"))
        }
        match self.method(active) {
            "personal-npm" => (),
            "system"
                if !exists(&self.cli) && self.home.join(".codex").is_dir() && !self.managed() => {}
            _ => bail!(t("unsupported")),
        }
        ensure!(
            cfg!(all(target_os = "linux", target_arch = "x86_64")),
            t("unsupported")
        );
        Ok(())
    }
    pub fn run(&self, work: Option<&Path>, exe: &Path, args: &[&str], secs: u32) -> Result<String> {
        let mut cmd = Command::new("/usr/bin/timeout");
        cmd.args(["--foreground", "-k", "3", &secs.to_string()])
            .arg(exe)
            .args(args)
            .stdin(Stdio::null())
            .current_dir(work.unwrap_or(&self.home))
            .env("HOME", &self.home)
            .env("CODEX_HOME", self.home.join(".codex"))
            .env("PATH", "/usr/bin:/bin")
            .env("NO_COLOR", "1");
        for (k, _) in env::vars_os() {
            if k.to_string_lossy()
                .to_ascii_lowercase()
                .starts_with("npm_config_")
                || k == "NODE_OPTIONS"
            {
                cmd.env_remove(k);
            }
        }
        if exe == self.npm {
            ensure!(self.npm.is_file(), t("npm_missing"));
            let work = work.context("npm")?;
            cmd.env("npm_config_userconfig", "/dev/null")
                .env("npm_config_globalconfig", work.join("npm-global.npmrc"))
                .env(
                    "npm_config_cache",
                    work.parent().context("cache")?.join("npm-cache"),
                );
        }
        let mut log = if let Some(dir) = work {
            let mut log = File::options()
                .append(true)
                .create(true)
                .mode(0o600)
                .open(dir.join("commands.log"))?;
            writeln!(log, "{}", json!([exe, args]))?;
            cmd.stderr(log.try_clone()?);
            Some(log)
        } else {
            None
        };
        let out = cmd.output().with_context(|| exe.display().to_string())?;
        if let Some(l) = log.as_mut() {
            l.write_all(&out.stdout)?;
        }
        ensure!(
            out.status.success(),
            "{} {} · {} ({})",
            exe.display(),
            args.join(" "),
            t("failed"),
            out.status
        );
        Ok(String::from_utf8(out.stdout)?.trim().into())
    }
    pub fn cli_version(&self, exe: &Path) -> Result<String> {
        let v = self.run(None, exe, &["--version"], 15)?;
        Ok(v.strip_prefix("codex-cli ")
            .context(t("bad_version"))?
            .into())
    }
    pub fn current(&self, exe: &Path) -> Result<Value> {
        let v: Value = serde_json::from_str(&self.run(
            None,
            exe,
            &["app-server", "daemon", "version"],
            20,
        )?)?;
        ensure!(v["status"].is_string(), t("bad_json"));
        Ok(v)
    }
    pub fn snapshot(&self, exe: &Path) -> Result<Value> {
        let version = self.cli_version(exe)?;
        stable(&version)?;
        let mut v = if self.present() || self.managed() {
            self.current(exe)?
        } else {
            json!({})
        };
        ensure!(
            v["cliVersion"].is_null() || v["cliVersion"] == version,
            t("changed")
        );
        v["cliVersion"] = json!(version);
        if self.managed() {
            ensure!(
                v["status"] == "running"
                    && v["managedCodexVersion"].is_string()
                    && v["managedCodexVersion"] == v["appServerVersion"],
                t("misaligned")
            );
            stable(field(&v, "managedCodexVersion"))?;
            ensure!(
                load(&self.settings)?["updater"]["autoUpdateEnabled"] == false,
                t("auto_on")
            );
            self.verify_pid(&mut v)?;
        } else if self.present() {
            ensure!(
                v["managedCodexVersion"].is_null()
                    && v["socketPath"] == json!(self.socket)
                    && matches!(v["status"].as_str(), Some("running" | "stopped")),
                t("unverified")
            );
            if v["status"] == "running" {
                stable(field(&v, "appServerVersion"))?;
            }
        }
        Ok(v)
    }
    pub fn verify_pid(&self, v: &mut Value) -> Result<()> {
        ensure!(
            v["backend"] == "pid"
                && v["socketPath"] == json!(self.socket)
                && v["managedCodexPath"] == json!(self.daemon),
            t("unverified")
        );
        let record = load(&self.pidfile)?;
        let pid = record["pid"].as_u64().filter(|n| *n > 1).context("PID")?;
        let proc = PathBuf::from(format!("/proc/{pid}"));
        let status = fs::read_to_string(proc.join("status"))?;
        let uid = status
            .lines()
            .find(|s| s.starts_with("Uid:"))
            .and_then(|s| s.split_whitespace().nth(2))
            .context("UID")?
            .parse::<u32>()?;
        let path = proc.join("exe");
        let proc_meta = path.metadata()?;
        let selected = self.daemon.metadata()?;
        ensure!(
            uid == self.uid
                && proc_meta.dev() == selected.dev()
                && proc_meta.ino() == selected.ino()
                && record == load(&self.pidfile)?,
            t("changed")
        );
        v["pid"] = json!(pid);
        v["processEffectiveUid"] = json!(uid);
        v["processExecutable"] = json!(path.read_link()?);
        Ok(())
    }
}
