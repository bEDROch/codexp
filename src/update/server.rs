use super::*;
use std::{
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{net::UnixStream, process::CommandExt},
    },
    process::{Command, Stdio},
};
use tungstenite::{client::client_with_config, protocol::WebSocketConfig, Message};

fn peer(stream: &UnixStream, uid: u32) -> Result<i32> {
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of_val(&cred) as libc::socklen_t;
    // Linux writes SO_PEERCRED into a correctly sized ucred on this live socket.
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    ensure!(rc == 0 && cred.uid == uid && cred.pid > 1, t("bad_peer"));
    Ok(cred.pid)
}
#[derive(Debug, PartialEq)]
struct Server {
    pid: i32,
    exe: PathBuf,
    args: Vec<String>,
}
fn allowed(args: &[String]) -> bool {
    args == ["app-server", "--listen", "unix://"]
        || args
            == [
                "-c",
                "features.code_mode_host=true",
                "app-server",
                "--listen",
                "unix://",
            ]
}
impl Host {
    pub fn remote(&self) -> Result<String> {
        let socket = UnixStream::connect(&self.socket)?;
        peer(&socket, self.uid)?;
        socket.set_read_timeout(Some(Duration::from_secs(2)))?;
        socket.set_write_timeout(Some(Duration::from_secs(2)))?;
        let config = WebSocketConfig::default()
            .max_frame_size(Some(65536))
            .max_message_size(Some(65536));
        let (mut ws, _) = client_with_config("ws://localhost/", socket, Some(config))
            .map_err(|_| anyhow::anyhow!("WebSocket"))?;
        let start = Instant::now();
        for (i, method, params) in [
            (
                1,
                "initialize",
                json!({"clientInfo":{"name":"codexp","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}}),
            ),
            (2, "remoteControl/status/read", Value::Null),
        ] {
            ws.send(Message::text(
                json!({"id":i,"method":method,"params":params}).to_string(),
            ))?;
            loop {
                ensure!(start.elapsed() < Duration::from_secs(4), t("timeout"));
                let Message::Text(data) = ws.read()? else {
                    continue;
                };
                let v: Value = serde_json::from_str(&data)?;
                if v["id"] != i {
                    continue;
                }
                ensure!(v["result"].is_object(), t("unverified"));
                if i == 2 {
                    let state = v["result"]["status"].as_str().context(t("unverified"))?;
                    ensure!(
                        state.len() <= 32
                            && state
                                .bytes()
                                .all(|b| b.is_ascii_alphabetic() || b"-_".contains(&b)),
                        t("bad_json")
                    );
                    let _ = ws.close(None);
                    return Ok(state.to_owned());
                }
                ws.send(Message::text(r#"{"method":"initialized"}"#))?;
                break;
            }
        }
        bail!(t("unverified"))
    }
    pub fn direct_verified(&self, version: &str) -> bool {
        self.direct()
            .and_then(|p| self.cli_version(&p.exe))
            .is_ok_and(|s| s == version)
    }
    fn direct(&self) -> Result<Server> {
        let pid = peer(&UnixStream::connect(&self.socket)?, self.uid)?;
        let proc = PathBuf::from(format!("/proc/{pid}"));
        let argv = fs::read_to_string(proc.join("cmdline"))?;
        let args: Vec<_> = argv
            .split_terminator('\0')
            .skip(1)
            .map(String::from)
            .collect();
        let exe = proc.join("exe").canonicalize()?;
        let staged = exe.starts_with(&self.state) && exe.ends_with(stage::BINARY);
        ensure!(
            allowed(&args) && (staged || self.system.canonicalize().is_ok_and(|p| p == exe)),
            t("bad_peer")
        );
        Ok(Server { pid, exe, args })
    }
    pub fn restart_direct(
        &self,
        work: &Path,
        before: &Value,
        target: &str,
    ) -> Result<Option<Value>> {
        let old = field(before, "appServerVersion");
        ensure!(stable(old)? <= stable(target)?, t("downgrade"));
        let server = self.direct()?;
        ensure!(
            self.cli_version(&server.exe)? == old && self.cli_version(&self.cli)? == target,
            t("changed")
        );
        println!("Server {old} → {target}");
        if !yes(t("restart_prompt"))? {
            return Ok(None);
        }
        // A pidfd keeps the signal bound to this particular process across PID reuse.
        let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, server.pid, 0u32) };
        ensure!(raw >= 0, "pidfd_open · {}", io::Error::last_os_error());
        // Successful pidfd_open returns a new, owned descriptor.
        let fd = unsafe { OwnedFd::from_raw_fd(raw as i32) };
        self.guard(&self.cli)?;
        ensure!(
            !self.managed()
                && self.snapshot(&self.cli)?["appServerVersion"] == old
                && self.cli_version(&self.cli)? == target
                && self.direct()? == server,
            t("changed")
        );
        let mut poll = libc::pollfd {
            fd: fd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // No numeric PID fallback. Poll one live descriptor for process exit.
        unsafe {
            ensure!(
                libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    fd.as_raw_fd(),
                    libc::SIGTERM,
                    std::ptr::null::<libc::siginfo_t>(),
                    0u32
                ) == 0,
                t("bad_peer")
            );
            ensure!(
                libc::poll(&mut poll, 1, 30000) > 0 && poll.revents & libc::POLLIN != 0,
                t("timeout")
            );
        }
        let log = create(&work.join("server.log"))?;
        println!("{}", work.join("server.log").display());
        let mut command = Command::new(&self.cli);
        command
            .args(&server.args)
            .current_dir(&self.home)
            .env("CODEX_HOME", self.home.join(".codex"))
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log);
        // Only the async-signal-safe setsid runs in the forked child.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        let mut child = command.spawn()?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            thread::sleep(Duration::from_millis(200));
            if child.try_wait()?.is_some() {
                break;
            }
            if let Ok(new) = self.direct() {
                if new.pid != server.pid
                    && new.args == server.args
                    && self.cli_version(&new.exe)? == target
                {
                    let mut v = self.snapshot(&self.cli)?;
                    ensure!(
                        v["status"] == "running"
                            && v["appServerVersion"] == target
                            && v["cliVersion"] == target
                            && self.direct()? == new,
                        t("changed")
                    );
                    v["pid"] = json!(new.pid);
                    return Ok(Some(v));
                }
            }
        }
        bail!(t("restart_error"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_direct_invocations() {
        for prefix in ["", "-c features.code_mode_host=true "] {
            let mut argv: Vec<_> = format!("{prefix}app-server --listen unix://")
                .split_whitespace()
                .map(str::to_owned)
                .collect();
            assert!(allowed(&argv));
            argv.push("--extra".into());
            assert!(!allowed(&argv));
        }
    }
}
