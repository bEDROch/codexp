use super::*;
use std::os::unix::fs::symlink;
const PKG: &str = "node_modules/@openai/codex";
const PLATFORM: &str = "node_modules/@openai/codex-linux-x64";
pub const BINARY: &str = "vendor/x86_64-unknown-linux-musl/bin/codex";
fn single(mut v: Value) -> Result<Value> {
    if let Some(items) = v.as_array_mut() {
        ensure!(items.len() == 1, t("npm_error"));
        return Ok(items.pop().unwrap());
    }
    Ok(v)
}
fn validate(v: &Value, version: &str) -> Result<()> {
    let integrity = v["dist"]["integrity"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha512-"))
        .and_then(|s| s.strip_suffix("=="))
        .context(t("npm_error"))?;
    ensure!(
        v["version"] == version
            && v["dist"]["tarball"] == format!("{REGISTRY}@openai/codex/-/codex-{version}.tgz")
            && integrity.len() == 86
            && integrity
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"+/".contains(&c)),
        t("npm_error")
    );
    Ok(())
}
fn verify_lock(entry: &Value, meta: &Value) -> Result<()> {
    ensure!(
        entry["version"] == meta["version"]
            && entry["integrity"] == meta["dist"]["integrity"]
            && entry["resolved"] == meta["dist"]["tarball"],
        t("npm_error")
    );
    Ok(())
}
impl Host {
    pub fn latest(&self, work: &Path) -> Result<String> {
        let out = self.run(
            Some(work),
            &self.npm,
            &[
                "view",
                "@openai/codex@latest",
                "version",
                "--json",
                "--prefer-online",
                "--registry",
                REGISTRY,
            ],
            60,
        )?;
        let v = single(serde_json::from_str(&out)?)?;
        let version = v.as_str().context(t("npm_error"))?;
        stable(version)?;
        Ok(version.to_owned())
    }
    pub fn preview(&self) -> Result<String> {
        // Keep even npm's cache and debug logs outside the user's installation.
        let tmp = Path::new("/tmp").join(format!("codexp-{}", fresh()?));
        std::os::unix::fs::DirBuilderExt::mode(&mut fs::DirBuilder::new(), 0o700).create(&tmp)?;
        let work = tmp.join("preview");
        let result = mkdir(&work).and_then(|_| self.latest(&work));
        fs::remove_dir_all(tmp)?;
        result
    }
    fn metadata(&self, work: &Path, version: &str) -> Result<Value> {
        let out = self.run(
            Some(work),
            &self.npm,
            &[
                "view",
                &format!("@openai/codex@{version}"),
                "version",
                "dist",
                "--json",
                "--registry",
                REGISTRY,
            ],
            60,
        )?;
        let v = single(serde_json::from_str(&out)?)?;
        validate(&v, version)?;
        Ok(v)
    }
    pub fn stage(&self, work: &Path, version: &str) -> Result<PathBuf> {
        stable(version)?;
        let launcher = self.metadata(work, version)?;
        let platform = self.metadata(work, &format!("{version}-linux-x64"))?;
        save(
            work,
            "source.json",
            &json!({"launcher":launcher,"platform":platform}),
        )?;
        let stage = work.join("stage");
        fs::create_dir(&stage)?;
        self.run(
            Some(work),
            &self.npm,
            &[
                "install",
                "--prefix",
                stage.to_str().context("path")?,
                "--ignore-scripts",
                "--no-audit",
                "--no-fund",
                "--package-lock",
                "--registry",
                REGISTRY,
                &format!("@openai/codex@{version}"),
            ],
            300,
        )?;
        let lock = load(&stage.join("package-lock.json"))?;
        let packages = &lock["packages"];
        verify_lock(&packages[PKG], &launcher)?;
        let nested = format!("{PKG}/{PLATFORM}");
        let key = if packages.get(&nested).is_some() {
            nested.as_str()
        } else {
            PLATFORM
        };
        verify_lock(&packages[key], &platform)?;
        let binary = stage.join(key).join(BINARY);
        if !binary.is_file() {
            let log = fs::read_to_string(work.join("commands.log")).unwrap_or_default();
            if log.contains("error -122") || log.contains("EDQUOT") || log.contains("ENOSPC") {
                bail!(t("disk_quota"));
            }
            bail!(t("missing_binary"))
        }
        let script = stage.join(LAUNCH);
        for exe in [&binary, &script] {
            ensure!(
                exe.canonicalize()
                    .with_context(|| exe.display().to_string())?
                    == *exe
                    && self.cli_version(exe)? == version,
                t("npm_error")
            );
        }
        let hash = self.run(
            Some(work),
            Path::new("/usr/bin/sha256sum"),
            &[binary.to_str().context("path")?],
            60,
        )?;
        save(
            work,
            "staged.json",
            &json!({"version":version,"binary":binary,"launcher":script,"sha256":hash.split_whitespace().next()}),
        )?;
        Ok(binary)
    }
    pub fn promote_cli(&self, work: &Path, previous: Option<&Path>) -> Result<()> {
        let dir = self.cli.parent().unwrap();
        mkdir(dir)?;
        let script = work.join("stage").join(LAUNCH);
        if let Some(old) = previous {
            let tmp = dir.join(format!(".codex-update-{}", fresh()?));
            symlink(script, &tmp)?;
            let result = (|| -> Result<()> {
                ensure!(self.cli.read_link()? == old, t("changed"));
                fs::rename(&tmp, &self.cli)?;
                Ok(())
            })();
            if result.is_err() {
                let _ = fs::remove_file(&tmp);
            }
            result?;
        } else {
            symlink(script, &self.cli)?;
        }
        File::open(dir)?.sync_all()?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_bad_registry_data() {
        assert!(single(json!(["1.0.0", "2.0.0"])).is_err());
        let mut meta = json!({"version":"1.0.0","dist":{"integrity":format!("sha512-{}==","a".repeat(86)),"tarball":format!("{REGISTRY}@openai/codex/-/codex-1.0.0.tgz")}});
        validate(&meta, "1.0.0").unwrap();
        let mut entry = json!({"version":"1.0.0","integrity":meta["dist"]["integrity"],"resolved":meta["dist"]["tarball"]});
        verify_lock(&entry, &meta).unwrap();
        entry["integrity"] = json!("bad");
        assert!(verify_lock(&entry, &meta).is_err());
        meta["dist"]["tarball"] = json!("https://example.org/pkg");
        assert!(validate(&meta, "1.0.0").is_err());
    }

    /// Optional real-registry smoke test. No promotion, no use of the active Codex profile.
    #[test]
    #[ignore = "downloads npm artifacts to a disposable directory"]
    fn registry_smoke() -> Result<()> {
        let (_, user, uid) = account()?;
        let root = env::current_dir()?
            .join("target")
            .join(format!("codexp-{}", fresh()?));
        std::os::unix::fs::DirBuilderExt::mode(&mut fs::DirBuilder::new(), 0o700).create(&root)?;
        let h = Host::at(root.clone(), user, uid);
        let work = h.state.join(fresh()?);
        mkdir(&work)?;
        let result = h.stage(&work, "0.177.1");
        fs::remove_dir_all(&root)?;
        result.map(|_| ())
    }
}
