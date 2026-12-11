use std::{collections::HashMap, env, sync::OnceLock};
include!(concat!(env!("OUT_DIR"), "/resources.rs"));
type Strings = HashMap<String, String>;
static LANGUAGE: OnceLock<String> = OnceLock::new();
static UI: OnceLock<Strings> = OnceLock::new();

fn normalize(raw: &str) -> String {
    raw.split(['_', '-', '.', '@'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}
pub fn init(args: &mut Vec<String>) -> Result<(), String> {
    let mut requested = None;
    if let Some(pos) = args
        .iter()
        .position(|s| s == "--lang" || s.starts_with("--lang="))
    {
        let flag = args.remove(pos);
        requested = Some(if flag == "--lang" {
            if pos >= args.len() {
                return Err("--lang en | --lang it".into());
            }
            args.remove(pos)
        } else {
            flag[7..].to_owned()
        });
    }
    // Portable deployments can ship a language preference beside the executable.
    let raw = requested
        .or_else(|| env::var("CODEXP_LANG").ok().filter(|v| !v.is_empty()))
        .or_else(|| {
            let path = env::current_exe().ok()?.with_file_name("codexp.lang");
            std::fs::read_to_string(path)
                .ok()
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        })
        .or_else(|| {
            ["LC_ALL", "LC_MESSAGES", "LANG"]
                .iter()
                .filter_map(|k| env::var(k).ok())
                .find(|v| !v.is_empty())
        })
        .unwrap_or_default();
    let code = normalize(&raw);
    let lang = if resources("locales", &code).is_some() || resources("recipes", &code).is_some() {
        code
    } else {
        "en".into()
    };
    let _ = LANGUAGE.set(lang);
    Ok(())
}
pub fn lang() -> &'static str {
    LANGUAGE.get().map(String::as_str).unwrap_or("en")
}
pub fn recipes(code: &str) -> Option<&'static str> {
    resources("recipes", code)
}
pub fn t(key: &'static str) -> &'static str {
    let data = UI.get_or_init(|| {
        let mut entries: Strings =
            serde_json::from_str(resources("locales", "en").unwrap()).unwrap();
        if lang() != "en" {
            if let Some(local) = resources("locales", lang()) {
                let extra: Strings = serde_json::from_str(local).unwrap();
                entries.extend(extra.into_iter().filter(|(_, v)| !v.trim().is_empty()));
            }
        }
        entries
    });
    data.get(key).map(String::as_str).unwrap_or(key)
}
