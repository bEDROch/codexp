use std::process::Command;
#[test]
fn book_roundtrip() {
    let xp = env!("CARGO_BIN_EXE_codexp");
    let o = Command::new(xp).arg("--json").output().unwrap();
    let val: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let cards = val["recipes"].as_array().unwrap();
    assert!(cards.len() >= 34);
    for c in cards {
        let o = Command::new(xp)
            .args(["esempio", c["id"].as_str().unwrap()])
            .output()
            .unwrap();
        assert!(o.status.success());
        assert_eq!(
            String::from_utf8(o.stdout).unwrap().trim_end(),
            c["example"].as_str().unwrap().trim_end()
        );
    }
}
#[test]
fn broken_book_fails_without_fallback() {
    let o = Command::new(env!("CARGO_BIN_EXE_codexp"))
        .env("CODEXP_BOOK", "/dev/null")
        .arg("elenco")
        .output()
        .unwrap();
    assert!(!o.status.success());
}

fn run(locale: &str, args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_codexp"))
        .env_remove("CODEXP_LANG")
        .env_remove("CODEXP_BOOK")
        .env("LC_ALL", locale)
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}
#[test]
fn languages() {
    assert!(run("it_CH.UTF-8", &["--help"]).contains("Apri la TUI"));
    assert!(run("it_CH.UTF-8", &["--lang", "en", "--help"]).contains("Open the terminal UI"));
    assert!(run("xx", &["--help"]).contains("Open the terminal UI"));
    assert!(run("C", &["--lang=it", "ricetta", "bivio"]).contains("seconda soluzione"));
    assert!(run("en_US", &["recipe", "fork"]).contains("second solution"));
}
#[test]
fn translated_catalogs_match() {
    let parse = |l| serde_json::from_str::<serde_json::Value>(&run(l, &["--json"])).unwrap();
    let en = parse("en");
    let it = parse("it");
    for (a, b) in en["recipes"]
        .as_array()
        .unwrap()
        .iter()
        .zip(it["recipes"].as_array().unwrap())
    {
        assert_eq!(a["id"], b["id"]);
        assert_ne!(a["title"], b["title"]);
    }
}

#[test]
fn compatibility_entry_point() {
    use std::os::unix::fs::symlink;
    let dir = std::env::temp_dir().join(format!("xp-alias-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let link = dir.join("codex-update");
    symlink(env!("CARGO_BIN_EXE_codexp"), &link).unwrap();
    let o = Command::new(&link)
        .args(["--lang", "en", "--help"])
        .output()
        .unwrap();
    assert!(o.status.success());
    assert_eq!(
        String::from_utf8(o.stdout).unwrap(),
        run("en", &["update", "--help"])
    );
    for args in [
        &["1.0.0-rc1"][..],
        &["status", "../abc"],
        &["restart", "--watch"],
        &["--json"],
        &["confirm", "--json"],
    ] {
        let out = Command::new(&link)
            .args(args)
            .env("PATH", &dir)
            .output()
            .unwrap();
        assert!(!out.status.success());
    }
    std::fs::remove_dir_all(dir).unwrap();
}
