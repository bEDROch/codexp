use crate::i18n::{self, t};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, env, fs, path::PathBuf};

#[derive(Deserialize, Serialize)]
pub struct Book {
    #[serde(alias = "versione")]
    pub version: String,
    #[serde(alias = "schede")]
    pub recipes: Vec<Card>,
    #[serde(default)]
    #[serde(alias = "fonti")]
    pub sources: Vec<(String, String)>,
}
#[derive(Deserialize, Serialize)]
pub struct Card {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub alias: String,
    pub area: String,
    #[serde(alias = "titolo")]
    pub title: String,
    #[serde(alias = "parole")]
    pub keywords: String,
    #[serde(alias = "uso")]
    pub usage: String,
    #[serde(alias = "esempio")]
    pub example: String,
    #[serde(alias = "nota")]
    pub note: String,
    #[serde(alias = "ambiente")]
    pub context: String,
}
pub fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' => 'a',
            'è' | 'é' => 'e',
            'ì' => 'i',
            'ò' => 'o',
            'ù' => 'u',
            x => x,
        })
        .collect()
}
pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect()
}
impl Card {
    pub fn has_id(&self, key: &str) -> bool {
        self.id == key || (!self.alias.is_empty() && self.alias == key)
    }
    pub fn matches(&self, q: &str) -> bool {
        let body = fold(
            &[
                &*self.id,
                &self.alias,
                &self.area,
                &self.title,
                &self.keywords,
                &self.usage,
                &self.example,
                &self.note,
                &self.context,
            ]
            .join(" "),
        );
        fold(q).split_whitespace().all(|t| body.contains(t))
    }
    pub fn md(&self) -> String {
        let lang = if self.context.contains("Bash") {
            "bash"
        } else {
            "text"
        };
        format!(
            "## {}\n\n{} · {} · {}\n\n{}\n\n```{}\n{}\n```\n\n{}\n",
            self.title, self.id, self.area, self.context, self.usage, lang, self.example, self.note
        )
    }
}
impl Book {
    pub fn read(path: &std::path::Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("{} · {e}", path.display()))?;
        Self::parse(&raw)
    }
    fn parse(raw: &str) -> Result<Self, String> {
        let b: Book = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut ids = HashSet::new();
        if b.recipes.is_empty()
            || b.recipes.iter().any(|c| {
                c.id.is_empty()
                    || !c
                        .id
                        .bytes()
                        .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'-')
                    || !ids.insert(&c.id)
                    || (!c.alias.is_empty() && !ids.insert(&c.alias))
            })
        {
            return Err(t("empty_book").into());
        }
        let decoded = serde_json::from_str::<serde_json::Value>(raw).unwrap();
        fn valid(v: &serde_json::Value) -> bool {
            match v {
                serde_json::Value::String(s) => clean(s) == *s,
                serde_json::Value::Object(m) => m.values().all(valid),
                serde_json::Value::Array(a) => a.iter().all(valid),
                _ => true,
            }
        }
        if !valid(&decoded) {
            return Err(t("controls").into());
        }
        Ok(b)
    }
    pub fn load() -> Result<Self, String> {
        if let Some(p) = env::var_os("CODEXP_BOOK") {
            return Self::read(&PathBuf::from(p));
        }
        let mut base = Self::parse(i18n::recipes("en").unwrap())?;
        if i18n::lang() != "en" {
            if let Some(raw) = i18n::recipes(i18n::lang()) {
                let local = Self::parse(raw)?;
                if !local.sources.is_empty() {
                    base.sources = local.sources;
                }
                for translated in local.recipes {
                    if let Some(item) = base
                        .recipes
                        .iter_mut()
                        .find(|item| item.id == translated.id)
                    {
                        *item = translated
                    }
                }
            }
        }
        Ok(base)
    }
    pub fn search(&self, q: &str) -> Vec<usize> {
        let mut rows: Vec<_> = self
            .recipes
            .iter()
            .enumerate()
            .filter(|(_, c)| c.matches(q))
            .map(|(i, _)| i)
            .collect();
        let lower = fold(q);
        rows.sort_by_key(|&i| {
            let c = &self.recipes[i];
            if c.has_id(&lower) {
                0
            } else if c.id.starts_with(&lower) {
                1
            } else if fold(&c.title).contains(&lower) {
                2
            } else {
                3
            }
        });
        rows
    }
}
