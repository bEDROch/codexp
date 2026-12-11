use std::{env, fs, path::PathBuf};
fn main() {
    let mut code = String::from(
        "fn resources(kind:&str,lang:&str)->Option<&'static str>{match (kind,lang){\n",
    );
    for kind in ["locales", "recipes"] {
        println!("cargo:rerun-if-changed={kind}");
        let mut names: Vec<_> = fs::read_dir(kind)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        names.sort();
        for p in names {
            if p.extension().is_none_or(|v| v != "json") {
                continue;
            }
            let lang = p.file_stem().unwrap().to_str().unwrap();
            assert!(lang.bytes().all(|c| c.is_ascii_lowercase()));
            code.push_str(&format!("(\"{kind}\",\"{lang}\")=>Some(include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/{kind}/{lang}.json\"))),\n"));
        }
    }
    code.push_str("_=>None}}");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("resources.rs"),
        code,
    )
    .unwrap();
}
