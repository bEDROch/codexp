use crate::i18n::t;
use crate::{
    book::Book,
    tools::{self, Action, Report, COMMANDS, DOCTOR, EXT, UPDATES},
};
use crossterm::event::{self, Event, KeyCode as K, KeyEventKind, KeyModifiers};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};
use std::{
    io,
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};
const AQUA: Color = Color::Rgb(91, 225, 204);
const DIM: Color = Color::Rgb(146, 164, 188);
const GOLD: Color = Color::Rgb(255, 199, 110);
const INK: Color = Color::Rgb(17, 23, 35);
const PANEL: Color = Color::Rgb(27, 36, 53);
const TEXT: Color = Color::Rgb(229, 235, 246);
const PAGES: [&str; 6] = [
    "state",
    "book",
    "extensions",
    "Doctor",
    "Update",
    "commands",
];
type Entry = (Action, &'static str, &'static str);
struct App<'a> {
    book: &'a Book,
    updater: bool,
    user: String,
    page: usize,
    index: usize,
    scroll: usize,
    limit: usize,
    rows: Vec<usize>,
    query: String,
    search: bool,
    confirm: bool,
    zoom: bool,
    result: Option<(Action, Report)>,
    home: Option<Report>,
    pending: Option<(Action, Receiver<Report>)>,
}
impl<'a> App<'a> {
    fn new(book: &'a Book, user: String) -> Self {
        Self {
            book,
            updater: tools::updater_available(),
            user,
            page: 0,
            index: 0,
            scroll: 0,
            limit: 0,
            rows: book.search(""),
            query: String::new(),
            search: false,
            confirm: false,
            zoom: false,
            result: None,
            home: None,
            pending: None,
        }
    }
    fn entry(&self) -> Option<Entry> {
        match self.page {
            0 => Some((Action::State, "Overview", "")),
            2 => EXT.get(self.index).copied(),
            3 => DOCTOR.get(self.index).copied(),
            4 if !self.updater => Some((Action::Help("update"), "Update", "optional")),
            4 => UPDATES.get(self.index).copied(),
            5 => COMMANDS
                .get(self.index)
                .map(|s| (Action::Help(s), *s, "help_hint")),
            _ => None,
        }
    }
    fn titles(&self) -> Vec<String> {
        match self.page {
            1 => self
                .rows
                .iter()
                .map(|&i| {
                    let c = &self.book.recipes[i];
                    format!("{:11} {}", c.id, c.title)
                })
                .collect(),
            4 if !self.updater => vec!["codex update --help".into()],
            5 => COMMANDS.iter().map(|s| format!("codex {s}")).collect(),
            p => match p {
                2 => EXT,
                3 => DOCTOR,
                4 => UPDATES,
                _ => &[],
            }
            .iter()
            .map(|e| t(e.1).into())
            .collect(),
        }
    }
    fn go(&mut self, page: usize) {
        self.page = page;
        self.index = 0;
        self.scroll = 0;
        self.zoom = false;
        self.search = false;
    }
    fn filter(&mut self) {
        self.rows = self.book.search(&self.query);
        self.index = 0;
        self.scroll = 0;
    }
    fn start(&mut self, action: Action) {
        if self.pending.is_some() {
            return;
        }
        self.scroll = 0;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(action.run());
        });
        self.pending = Some((action, rx));
    }
    fn poll(&mut self) -> bool {
        let Some((a, rx)) = &self.pending else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return false,
            _ => Err(t("interrupted").into()),
        };
        if *a == Action::State {
            self.home = Some(result)
        } else {
            self.result = Some((*a, result))
        }
        self.pending = None;
        true
    }
    fn key(&mut self, k: K) -> Step {
        if self.confirm {
            self.confirm = false;
            if matches!(k, K::Char(c) if c.eq_ignore_ascii_case(&t("yes").chars().next().unwrap()))
            {
                return Step::Launch(self.entry().unwrap().0);
            }
            return Step::Stay;
        }
        if self.search {
            match k {
                K::Esc => {
                    self.query.clear();
                    self.search = false
                }
                K::Enter => {
                    self.search = false;
                    self.zoom = !self.rows.is_empty();
                    return Step::Stay;
                }
                K::Down | K::Up => {
                    self.search = false;
                    return self.key(k);
                }
                K::Char(c) => self.query.push(c),
                K::Backspace => {
                    self.query.pop();
                }
                _ => return Step::Stay,
            }
            self.filter();
            return Step::Stay;
        }
        match k {
            K::Char('q') => return Step::Quit,
            K::Char('1'..='6') => {
                if let K::Char(n) = k {
                    self.go(n as usize - '1' as usize)
                }
            }
            K::Tab | K::Right => self.go((self.page + 1) % 6),
            K::BackTab | K::Left => self.go((self.page + 5) % 6),
            K::Char('/') => {
                self.go(1);
                self.query.clear();
                self.filter();
                self.search = true
            }
            K::Esc if self.zoom => {
                self.zoom = false;
                self.scroll = 0
            }
            K::Esc if self.page == 1 && !self.query.is_empty() => {
                self.query.clear();
                self.filter()
            }
            K::Esc => self.go(0),
            K::PageDown => self.scroll = (self.scroll + 6).min(self.limit),
            K::PageUp => self.scroll = self.scroll.saturating_sub(6),
            K::Home => self.scroll = 0,
            K::End => self.scroll = self.limit,
            K::Up | K::Down | K::Char('j' | 'k') => {
                let up = matches!(k, K::Up | K::Char('k'));
                if self.zoom || self.page == 0 {
                    self.scroll = if up {
                        self.scroll.saturating_sub(1)
                    } else {
                        (self.scroll + 1).min(self.limit)
                    }
                } else {
                    self.index = if up {
                        self.index.saturating_sub(1)
                    } else {
                        (self.index + 1).min(self.titles().len().saturating_sub(1))
                    };
                    self.scroll = 0;
                }
            }
            K::Enter if self.page == 1 => {
                if !self.rows.is_empty() {
                    self.zoom = !self.zoom;
                    self.scroll = 0
                }
            }
            K::Enter if self.pending.is_none() => {
                if let Some((a, _, _)) = self.entry() {
                    if a.interactive() {
                        self.confirm = true
                    } else {
                        self.start(a);
                        self.zoom = self.page != 0;
                    }
                }
            }
            _ => {}
        }
        Step::Stay
    }
    fn content(&self, width: usize) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        let mut add = |text: &str, color: Color| {
            for raw in text.split('\n') {
                for part in textwrap::wrap(raw, width.max(1)) {
                    lines.push(Line::styled(part.into_owned(), Style::default().fg(color)))
                }
            }
        };
        if self.page == 1 {
            if let Some(&i) = self.rows.get(self.index) {
                let c = &self.book.recipes[i];
                add(
                    &format!("{}  /  {}   ·   {}", c.area, c.id, c.context),
                    AQUA,
                );
                add(&c.title, GOLD);
                add("", DIM);
                add(&c.usage, TEXT);
                add("", DIM);
                add(&c.example, AQUA);
                add("", DIM);
                add(&c.note, DIM);
            } else {
                add(t("empty"), GOLD)
            }
        } else if let Some((a, _, hint)) = self.entry() {
            let home = a == Action::State;
            if home {
                add(t("local"), AQUA)
            } else {
                add(&a.command(), AQUA);
                add(t(hint), DIM)
            }
            add("", TEXT);
            let result = if home {
                self.home.as_ref()
            } else {
                self.result.as_ref().filter(|r| r.0 == a).map(|r| &r.1)
            };
            if self.pending.as_ref().is_some_and(|p| p.0 == a) {
                add(t("loading"), GOLD)
            } else if let Some(r) = result {
                match r {
                    Ok(s) => add(s, TEXT),
                    Err(e) => add(e, GOLD),
                }
            } else if a.interactive() {
                add(t("inspect"), GOLD)
            } else {
                add(t("open"), GOLD)
            }
            if home {
                add("", DIM);
                add(
                    &format!(
                        "{}   /   {} {}  ·  Codex {}",
                        t("explore"),
                        self.book.recipes.len(),
                        t("book"),
                        self.book.version
                    ),
                    AQUA,
                );
                add(t("home_recipes"), TEXT);
                add(t("home_addons"), TEXT);
                add(t("home_doctor"), TEXT);
                add(t("home_update"), TEXT);
                add(t("home_commands"), TEXT);
                add("", DIM);
                add(t("suggest"), GOLD);
            }
        }
        lines
    }
    fn render(&mut self, f: &mut Frame) {
        let r = f.area();
        f.render_widget(Block::default().style(Style::default().bg(INK).fg(TEXT)), r);
        if r.width < 45 || r.height < 14 {
            f.render_widget(Paragraph::new(t("resize")).wrap(Default::default()), r);
            return;
        }
        let [head, tabs, mut main, foot] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .areas(r);
        let label = self
            .pending
            .as_ref()
            .map(|p| format!("   ◌ {}", p.0.command()))
            .unwrap_or_default();
        f.render_widget(
            Paragraph::new(Line::from(vec![
                "  XP  ".bg(AQUA).fg(INK).bold(),
                "  Codex Experience   ".fg(TEXT).bold(),
                self.user.as_str().fg(AQUA),
                label.fg(GOLD),
            ]))
            .bg(PANEL),
            head,
        );
        let names = if r.width >= 68 {
            PAGES.map(t)
        } else {
            ["Home", "Lib", "Ext", "Doc", "Upd", "CLI"]
        };
        let nav = names
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let t = format!(" {} {} ", i + 1, n);
                if i == self.page {
                    t.bg(AQUA).fg(INK).bold()
                } else {
                    t.fg(DIM)
                }
            })
            .collect::<Vec<_>>();
        f.render_widget(Paragraph::new(Line::from(nav)), tabs);
        let titles = self.titles();
        if self.page == 1 {
            let [search, rest] =
                Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(main);
            main = rest;
            f.render_widget(
                Paragraph::new(format!(
                    "  / {}{}   ·   {} {}",
                    self.query,
                    if self.search { "▏" } else { "" },
                    titles.len(),
                    t("book")
                ))
                .fg(if self.search { GOLD } else { AQUA }),
                search,
            )
        }
        if !titles.is_empty() && !self.zoom {
            let wide = r.width >= 104;
            let [list, detail] = if wide {
                Layout::horizontal([Constraint::Percentage(39), Constraint::Min(1)]).areas(main)
            } else {
                Layout::vertical([
                    Constraint::Length((main.height / 3).min(titles.len() as u16 + 2)),
                    Constraint::Min(1),
                ])
                .areas(main)
            };
            let count = list.height.saturating_sub(2) as usize;
            let offset = self
                .index
                .saturating_sub(count / 2)
                .min(titles.len().saturating_sub(count));
            let items = titles
                .iter()
                .enumerate()
                .skip(offset)
                .take(count)
                .map(|(i, s)| {
                    if i == self.index {
                        Line::styled(
                            format!(" ▸ {s}"),
                            Style::default().bg(PANEL).fg(AQUA).bold(),
                        )
                    } else {
                        Line::styled(format!("   {s}"), Style::default().fg(TEXT))
                    }
                })
                .collect::<Vec<_>>();
            f.render_widget(
                Paragraph::new(items).block(frame(&format!(
                    " {}   {}/{} ",
                    t(PAGES[self.page]),
                    self.index + 1,
                    titles.len()
                ))),
                list,
            );
            main = detail
        }
        let lines = self.content(main.width.saturating_sub(4) as usize);
        self.limit = lines
            .len()
            .saturating_sub(main.height.saturating_sub(2) as usize);
        self.scroll = self.scroll.min(self.limit);
        let title = if self.limit > 0 {
            format!(
                " {}   {}/{} ",
                t(PAGES[self.page]),
                self.scroll + 1,
                self.limit + 1
            )
        } else {
            format!(" {} ", t(PAGES[self.page]))
        };
        f.render_widget(
            Paragraph::new(lines)
                .block(frame(&title).padding(ratatui::widgets::Padding::horizontal(1)))
                .scroll((self.scroll as u16, 0)),
            main,
        );
        let keys = if self.search {
            t("filter")
        } else if self.zoom {
            t("detail_keys")
        } else if self.page == 0 {
            t("home_keys")
        } else {
            t("list_keys")
        };
        f.render_widget(Paragraph::new(keys).fg(DIM).bg(PANEL), foot);
        if self.confirm {
            let a = self.entry().unwrap().0;
            let w = r.width.min(62) - 2;
            let area = Rect::new((r.width - w) / 2, (r.height - 9) / 2, w, 9);
            f.render_widget(Clear, area);
            f.render_widget(
                Paragraph::new(format!(
                    " {}\n\n {}\n\n [{}] {}",
                    a.command(),
                    t("warning"),
                    t("yes"),
                    t("continue")
                ))
                .fg(GOLD)
                .bg(PANEL)
                .block(frame(t("confirm")))
                .wrap(Default::default()),
                area,
            )
        }
    }
}
fn frame(s: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Rgb(76, 100, 129)))
        .title(Line::styled(s.to_string(), Style::default().fg(DIM)))
}
enum Step {
    Stay,
    Quit,
    Launch(Action),
}
fn session(app: &mut App) -> io::Result<Option<Action>> {
    let mut term = ratatui::init();
    let _guard = Restore;
    let mut draw = true;
    loop {
        if app.poll() || draw {
            term.draw(|f| app.render(f))?;
            draw = false
        }
        if app.pending.is_some() && !event::poll(Duration::from_millis(150))? {
            continue;
        }
        match event::read()? {
            Event::Resize(..) => draw = true,
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == K::Char('c') {
                    return Ok(None);
                }
                draw = true;
                match app.key(key.code) {
                    Step::Stay => {}
                    Step::Quit => return Ok(None),
                    Step::Launch(a) => return Ok(Some(a)),
                }
            }
            _ => {}
        }
    }
}
struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        ratatui::restore()
    }
}
pub fn run(book: &Book) -> Report {
    let mut app = App::new(book, tools::user());
    app.start(Action::State);
    while let Some(a) = session(&mut app).map_err(|e| e.to_string())? {
        let res = a.launch().and_then(|s| {
            if s.success() {
                Ok(t("finished").into())
            } else {
                Err(format!("{s} · {}", t("result")))
            }
        });
        println!("{}\n{}", res.as_ref().unwrap_or_else(|s| s), t("back"));
        app.result = Some((a, res));
        let mut input = String::new();
        if io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
            break;
        }
        app.start(Action::State);
    }
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn book() -> Book {
        Book::read(std::path::Path::new("recipes/en.json")).unwrap()
    }
    fn screen(a: &mut App, w: u16, h: u16) -> String {
        let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| a.render(f)).unwrap();
        let buf = terminal.backend().buffer();
        (0..h)
            .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }
    #[test]
    fn all_sizes() {
        let b = book();
        let mut app = App::new(&b, "demo".into());
        for (w, h) in [(30, 8), (45, 14), (75, 29), (120, 36)] {
            for i in 0..6 {
                app.go(i);
                let s = screen(&mut app, w, h);
                if w >= 75 {
                    assert!(s.contains("Codex Experience"));
                    assert!(s.contains("Commands"))
                }
            }
        }
    }
    #[test]
    fn confirm_only_explicit() {
        let b = book();
        let mut a = App::new(&b, "demo".into());
        a.updater = true;
        a.go(4);
        for i in 2..=4 {
            a.index = i;
            assert!(matches!(a.key(K::Enter), Step::Stay));
            assert!(screen(&mut a, 75, 29).contains("Confirm"));
            assert!(matches!(a.key(K::Enter), Step::Stay));
            assert!(!a.confirm);
            a.key(K::Enter);
            assert!(matches!(a.key(K::Esc), Step::Stay));
            assert!(!a.confirm);
            a.key(K::Enter);
            assert!(matches!(a.key(K::Char('y')), Step::Launch(_)));
        }
    }
    #[test]
    fn search_text_never_executes() {
        let b = book();
        let mut a = App::new(&b, "demo".into());
        for c in "/schema".chars() {
            a.key(K::Char(c));
        }
        a.key(K::Enter);
        assert!(a.zoom);
        assert!(a.pending.is_none());
        assert!(screen(&mut a, 75, 29).contains("--output-schema"));
        assert_eq!(b.recipes[b.search("history")[0]].id, "history");
        assert_eq!(crate::book::fold("novità"), "novita");
    }
}
