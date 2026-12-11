use crate::i18n::t;
mod book;
mod tools;
mod ui;
mod update;
use book::Book;
use std::{
    env,
    io::{self, IsTerminal, Write},
    process::ExitCode,
};
use tools::{Action, Report};
mod i18n;
fn main() -> ExitCode {
    let mut args = env::args().skip(1).collect();
    if let Err(err) = i18n::init(&mut args) {
        eprintln!("{err}");
        return ExitCode::FAILURE;
    }
    let alias = env::args_os().next().is_some_and(|s| {
        std::path::Path::new(&s)
            .file_name()
            .is_some_and(|n| n == "codex-update")
    });
    let mut code = 0;
    let result = if alias || args.first().is_some_and(|s| s == "update") {
        let terms: Vec<_> = args
            .iter()
            .skip(usize::from(!alias))
            .map(String::as_str)
            .collect();
        update::run(&terms, alias)
            .map(|(c, text)| {
                code = c;
                text
            })
            .map_err(|err| format!("{err:#}"))
    } else {
        dispatch(args)
    };
    match result {
        Ok(s) => {
            if !s.is_empty() {
                if let Err(e) = writeln!(io::stdout().lock(), "{s}") {
                    if e.kind() != io::ErrorKind::BrokenPipe {
                        return ExitCode::FAILURE;
                    }
                }
            }
            ExitCode::from(code)
        }
        Err(e) => {
            eprintln!("codexp · {e}");
            ExitCode::FAILURE
        }
    }
}
fn dispatch(args: Vec<String>) -> Report {
    let mut terms: Vec<&str> = args.iter().map(String::as_str).collect();
    let md = terms.contains(&"--md");
    let json = terms.contains(&"--json");
    if md && json {
        return Err(t("choose").into());
    }
    terms.retain(|t| !matches!(*t, "--md" | "--json"));
    if !md && !json {
        let action = match terms.as_slice() {
            ["--help" | "-h" | "help"] => return Ok(t("help").into()),
            ["--version" | "-V"] => {
                return Ok(format!("Codex Experience {}", env!("CARGO_PKG_VERSION")))
            }
            ["status" | "stato"] => Some(Action::State),
            ["mcp"] => Some(Action::Mcp),
            ["skill" | "skills"] => Some(Action::Skills),
            ["plugin"] => Some(Action::Plugin),
            ["doctor"] => Some(Action::Doctor),
            ["doctor", "network" | "rete"] => Some(Action::Network),
            _ => None,
        };
        if let Some(a) = action {
            return a.run();
        }
    }
    let mut b = Book::load()?;
    if args.is_empty()
        && io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && env::var("TERM").as_deref() != Ok("dumb")
    {
        return ui::run(&b);
    }
    let sources = b
        .sources
        .iter()
        .map(|(name, url)| format!("- [{name}]({url})"))
        .collect::<Vec<_>>()
        .join("\n");
    let single = match terms.as_slice() {
        ["sources" | "fonti"] => return Ok(sources),
        ["example" | "esempio", id] => {
            return b
                .recipes
                .iter()
                .find(|c| c.has_id(id))
                .map(|c| c.example.clone())
                .ok_or(t("no_recipe").into())
        }
        [] | ["list" | "elenco"] => false,
        ["search" | "cerca", words @ ..] if !words.is_empty() => {
            let q = words.join(" ");
            b.recipes.retain(|c| c.matches(&q));
            false
        }
        [id] | ["recipe" | "ricetta", id] => {
            b.recipes.retain(|c| c.has_id(id));
            true
        }
        _ => return Err(t("bad_args").into()),
    };
    if b.recipes.is_empty() {
        return Err(t("not_found").into());
    }
    if json {
        return serde_json::to_string_pretty(&b).map_err(|e| e.to_string());
    }
    if md || single {
        let mut text = format!("# Codex CLI {} · Codex Experience\n\n", b.version);
        for c in b.recipes {
            text.push_str(&c.md());
            text.push('\n')
        }
        if !single {
            text.push_str(&format!("## {}\n\n{sources}", t("sources")))
        }
        return Ok(text);
    }
    Ok(b.recipes
        .iter()
        .map(|c| format!("{:12} {:12} {}", c.id, c.area, c.title))
        .collect::<Vec<_>>()
        .join("\n"))
}
