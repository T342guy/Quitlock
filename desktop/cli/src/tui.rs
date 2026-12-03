//! `quitlock dash`: an interactive view of the phone. Read-only: it shows
//! state, any countdown, the change history and the config, and never signs
//! or sends anything.
//!
//! A background thread holds the connection and fetches; the screen thread
//! only draws and reads keys. When the connection ends (the phone locked,
//! Disconnect, the cable) the last data stays on screen and the thread
//! connects again by itself, every few seconds.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{
    Block, BorderType, Borders, Gauge, List, ListItem, ListState, Padding, Paragraph, Tabs, Wrap,
};
use ratatui::Frame;

use quitlock_core::cjson::Value;
use quitlock_core::config::Config;
use quitlock_core::eventlog::{self, Chain, Described, Tone};
use quitlock_core::inspect;
use quitlock_core::link::{self, Waiting};
use quitlock_core::session::Hello;

/// Everything read from the phone in one go.
struct Snapshot {
    hello: Hello,
    status: Value,
    config: Option<Config>,
    lines: Vec<String>,
    history: Vec<Described>,
    chain: Chain,
    at: Instant,
}

enum Update {
    Waiting(Waiting),
    Connected(link::Via),
    Data(Box<Snapshot>),
    /// The connection ended or failed; the text says why.
    Lost(String),
}

enum Ask {
    Refresh,
    Disconnect,
}

const REFRESH: Duration = Duration::from_secs(5);
/// After a failed connection, how long before trying again.
const RETRY: Duration = Duration::from_secs(3);

/// The log as read so far on this connection: entries are numbered and only
/// ever added, so each refresh asks only for those after the last one.
#[derive(Default)]
struct LogCache {
    lines: Vec<String>,
    next: u64,
}

fn fetch(link: &mut link::Link, log: &mut LogCache) -> Result<Snapshot, String> {
    let status = link.session.request("status").map_err(|e| e.to_string())?;
    let config = link.session.request("config").map_err(|e| e.to_string())?;
    let new = link
        .session
        .fetch_log_from(log.next)
        .map_err(|e| e.to_string())?;
    if let Some(last) = new.iter().rev().find_map(|l| eventlog::parse(l).ok()) {
        log.next = last.index + 1;
    }
    log.lines.extend(new);
    let lines = log.lines.clone();
    let entries: Vec<_> = lines
        .iter()
        .filter_map(|l| eventlog::parse(l).ok())
        .collect();
    Ok(Snapshot {
        hello: link.session.hello.clone(),
        status,
        config: config
            .get("config")
            .and_then(|c| Config::from_value(c).ok()),
        chain: eventlog::verify(&lines),
        history: eventlog::describe_all(&entries),
        lines,
        at: Instant::now(),
    })
}

/// Sleep for `how_long`, or less if the user quits or asks to refresh. Returns false on quit.
fn pause(how_long: Duration, asks: &Receiver<Ask>, quit: &AtomicBool) -> bool {
    let until = Instant::now() + how_long;
    while Instant::now() < until {
        if quit.load(Ordering::Relaxed) {
            return false;
        }
        if let Ok(Ask::Refresh) = asks.recv_timeout(Duration::from_millis(200)) {
            break;
        }
    }
    !quit.load(Ordering::Relaxed)
}

/// The connection side: connect, fetch, refresh every few seconds, reconnect.
fn worker(reach: link::Reach, updates: Sender<Update>, asks: Receiver<Ask>, quit: Arc<AtomicBool>) {
    while !quit.load(Ordering::Relaxed) {
        let mut told = |w: Waiting| {
            let _ = updates.send(Update::Waiting(w));
        };
        let stop = || quit.load(Ordering::Relaxed);
        let mut link = match link::connect(&reach, &mut told, &stop) {
            Ok(link) => link,
            Err(e) => {
                if !quit.load(Ordering::Relaxed) {
                    let _ = updates.send(Update::Lost(e));
                    pause(RETRY, &asks, &quit);
                }
                continue;
            }
        };
        let _ = updates.send(Update::Connected(link.via));
        let mut log = LogCache::default();
        loop {
            match fetch(&mut link, &mut log) {
                Ok(snapshot) => {
                    let _ = updates.send(Update::Data(Box::new(snapshot)));
                }
                Err(e) => {
                    let _ = updates.send(Update::Lost(e));
                    pause(RETRY, &asks, &quit);
                    break;
                }
            }
            match asks.recv_timeout(REFRESH) {
                Ok(Ask::Refresh) | Err(RecvTimeoutError::Timeout) => {}
                Ok(Ask::Disconnect) | Err(RecvTimeoutError::Disconnected) => {
                    link.finish();
                    let _ = updates.send(Update::Lost(
                        "you disconnected; press r to connect again".into(),
                    ));
                    // Wait for a key before connecting again.
                    while !quit.load(Ordering::Relaxed) {
                        if let Ok(Ask::Refresh) = asks.recv_timeout(Duration::from_millis(300)) {
                            break;
                        }
                    }
                    break;
                }
            }
            if quit.load(Ordering::Relaxed) {
                link.finish();
                return;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    History,
    Config,
}

const TABS: [Tab; 3] = [Tab::Overview, Tab::History, Tab::Config];

struct App {
    tab: Tab,
    link: String,
    linked: bool,
    data: Option<Box<Snapshot>>,
    history: ListState,
    config_scroll: u16,
}

/// Run the dashboard until the user quits.
pub fn run(reach: link::Reach) -> Result<(), String> {
    let (updates_tx, updates) = mpsc::channel();
    let (asks, asks_rx) = mpsc::channel();
    let quit = Arc::new(AtomicBool::new(false));
    let thread_quit = quit.clone();
    let handle = std::thread::spawn(move || worker(reach, updates_tx, asks_rx, thread_quit));

    let mut terminal =
        ratatui::try_init().map_err(|e| format!("could not open the terminal: {e}"))?;
    let mut app = App {
        tab: Tab::Overview,
        link: "Looking for the phone...".into(),
        linked: false,
        data: None,
        history: ListState::default(),
        config_scroll: 0,
    };
    let result = (|| -> Result<(), String> {
        loop {
            while let Ok(update) = updates.try_recv() {
                match update {
                    Update::Waiting(w) => {
                        app.linked = false;
                        app.link = format!("Waiting: {}", w.short());
                    }
                    Update::Connected(via) => {
                        app.linked = true;
                        app.link = format!("Connected over {via}");
                    }
                    Update::Data(snapshot) => {
                        if app.history.selected().is_none() && !snapshot.history.is_empty() {
                            app.history.select(Some(0));
                        }
                        app.data = Some(snapshot);
                    }
                    Update::Lost(why) => {
                        app.linked = false;
                        app.link = format!("Not connected: {why}");
                    }
                }
            }
            terminal
                .draw(|frame| draw(frame, &mut app))
                .map_err(|e| e.to_string())?;
            if !event::poll(Duration::from_millis(250)).map_err(|e| e.to_string())? {
                continue;
            }
            let Event::Key(key) = event::read().map_err(|e| e.to_string())? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            let entries = app.data.as_ref().map_or(0, |d| d.history.len());
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Ok(())
                }
                KeyCode::Char('r') => {
                    let _ = asks.send(Ask::Refresh);
                }
                KeyCode::Char('d') => {
                    let _ = asks.send(Ask::Disconnect);
                }
                KeyCode::Char('1') => app.tab = Tab::Overview,
                KeyCode::Char('2') => app.tab = Tab::History,
                KeyCode::Char('3') => app.tab = Tab::Config,
                KeyCode::Tab | KeyCode::Right => app.tab = TABS[(index(app.tab) + 1) % TABS.len()],
                KeyCode::BackTab | KeyCode::Left => {
                    app.tab = TABS[(index(app.tab) + TABS.len() - 1) % TABS.len()]
                }
                KeyCode::Down | KeyCode::Char('j') => match app.tab {
                    Tab::History if entries > 0 => app.history.select(Some(
                        (app.history.selected().unwrap_or(0) + 1).min(entries - 1),
                    )),
                    Tab::Config => app.config_scroll = app.config_scroll.saturating_add(1),
                    _ => {}
                },
                KeyCode::Up | KeyCode::Char('k') => match app.tab {
                    Tab::History => app
                        .history
                        .select(Some(app.history.selected().unwrap_or(0).saturating_sub(1))),
                    Tab::Config => app.config_scroll = app.config_scroll.saturating_sub(1),
                    _ => {}
                },
                KeyCode::Home | KeyCode::Char('g') => app.history.select(Some(0)),
                KeyCode::End | KeyCode::Char('G') if entries > 0 => {
                    app.history.select(Some(entries - 1))
                }
                _ => {}
            }
        }
    })();
    ratatui::restore();
    quit.store(true, Ordering::Relaxed);
    drop(asks);
    let _ = handle.join();
    result
}

fn index(tab: Tab) -> usize {
    TABS.iter().position(|t| *t == tab).unwrap_or(0)
}

// --- Drawing ---------------------------------------------------------------

const GREEN: Color = Color::Rgb(61, 214, 140);
const AMBER: Color = Color::Rgb(245, 184, 65);
const RED: Color = Color::Rgb(255, 107, 107);
const VIOLET: Color = Color::Rgb(183, 156, 255);
const BLUE: Color = Color::Rgb(124, 156, 255);
const MUTED: Color = Color::Rgb(140, 148, 163);

fn panel(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(MUTED))
        .title(Span::styled(format!(" {title} "), Style::new().bold()))
        .padding(Padding::horizontal(1))
}

fn draw(frame: &mut Frame, app: &mut App) {
    let [top, body, bottom] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let titles: Vec<Line> = ["1 Overview", "2 History", "3 Config"]
        .into_iter()
        .map(Line::from)
        .collect();
    let brand = Span::styled(" QuitLock ", Style::new().fg(Color::Black).bg(GREEN).bold());
    let tabs = Tabs::new(titles)
        .select(index(app.tab))
        .highlight_style(
            Style::new()
                .fg(BLUE)
                .bold()
                .add_modifier(Modifier::UNDERLINED),
        )
        .divider(Span::styled("·", Style::new().fg(MUTED)))
        .block(
            Block::default()
                .borders(Borders::BOTTOM)
                .border_style(Style::new().fg(MUTED))
                .title(Line::from(vec![brand, Span::raw(" ")])),
        );
    frame.render_widget(tabs, top);

    match app.tab {
        Tab::Overview => overview(frame, body, app),
        Tab::History => history(frame, body, app),
        Tab::Config => config(frame, body, app),
    }

    let link = Span::styled(
        format!(" {} {} ", if app.linked { "●" } else { "○" }, app.link),
        Style::new().fg(if app.linked { GREEN } else { AMBER }),
    );
    let keys = Span::styled(
        " ←/→ tabs  ↑/↓ move  r refresh  d disconnect  q quit ",
        Style::new().fg(MUTED),
    );
    let [left, right] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(56)]).areas(bottom);
    frame.render_widget(Paragraph::new(Line::from(link)), left);
    frame.render_widget(Paragraph::new(Line::from(keys)).right_aligned(), right);
}

fn text_of<'a>(value: &'a Value, key: &str) -> &'a str {
    match value.get(key) {
        Some(Value::String(s)) => s,
        _ => "",
    }
}

fn waiting_text(app: &App) -> Paragraph<'static> {
    Paragraph::new(Text::from(vec![
        Line::from(""),
        Line::from(Span::styled(
            "Nothing read from the phone yet.",
            Style::new().bold(),
        )),
        Line::from(""),
        Line::from("1. Plug the phone into this computer with a USB cable."),
        Line::from("2. Unlock it. On an armed phone with --transport adb, tap Allow USB debugging in QuitLock."),
        Line::from(""),
        Line::from(Span::styled(app.link.clone(), Style::new().fg(AMBER))),
    ]))
    .wrap(Wrap { trim: false })
}

fn overview(frame: &mut Frame, area: Rect, app: &App) {
    let Some(data) = app.data.as_ref() else {
        frame.render_widget(waiting_text(app).block(panel("Phone")), area);
        return;
    };
    let pending = data.status.get("pending");
    let problems: Vec<String> = match data.status.get("self_check") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|p| match p {
                Value::String(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let check_height = if text_of(&data.status, "state") == "armed" {
        problems.len().max(1) as u16 + 2
    } else {
        0
    };
    let [phone, countdown, check, recent] = Layout::vertical([
        Constraint::Length(9),
        Constraint::Length(if pending.is_some() { 5 } else { 0 }),
        Constraint::Length(check_height),
        Constraint::Min(0),
    ])
    .areas(area);

    let state = text_of(&data.status, "state");
    let (badge, color) = match state {
        "armed" => ("● ARMED", GREEN),
        "unarmed" => ("● NOT ARMED", AMBER),
        _ => ("● NOT SET UP", MUTED),
    };
    let label = |s: &str| Span::styled(format!("{s:<12}"), Style::new().fg(MUTED));
    let mut lines = vec![
        Line::from(Span::styled(badge, Style::new().fg(color).bold())),
        Line::from(""),
        Line::from(vec![
            label("Mode"),
            Span::raw(text_of(&data.status, "mode").to_string()),
        ]),
        Line::from(vec![
            label("Delay"),
            Span::raw(
                data.config
                    .as_ref()
                    .map_or(text_of(&data.status, "delay_tier").to_string(), |c| {
                        c.delay_text()
                    }),
            ),
        ]),
        Line::from(vec![
            label("DNS filter"),
            Span::raw(text_of(&data.status, "dns_host").to_string()),
        ]),
        Line::from(vec![
            label("App"),
            Span::raw(format!(
                "{} ({} build)",
                data.hello.app_version, data.hello.build
            )),
            if data.hello.build != "release" {
                Span::styled("  not for real use", Style::new().fg(RED))
            } else {
                Span::raw("")
            },
        ]),
    ];
    if data.hello.pairing {
        lines.push(Line::from(Span::styled(
            "Waiting to pair a new key: run `quitlock enrol`",
            Style::new().fg(BLUE).bold(),
        )));
    }
    frame.render_widget(Paragraph::new(lines).block(panel("Phone")), phone);

    if let Some(pending) = pending {
        let remaining = match pending.get("remaining_ms") {
            Some(Value::Int(ms)) => *ms,
            _ => 0,
        };
        // The total comes from when the countdown started, which the log has.
        let total = data
            .history
            .iter()
            .rev()
            .find(|d| d.entry.kind == "pending_start")
            .and_then(|d| match d.entry.data.get("delay_ms") {
                Some(Value::Int(ms)) => Some(*ms),
                _ => None,
            })
            .unwrap_or(remaining)
            .max(remaining)
            .max(1);
        // Count down between refreshes too.
        let remaining = remaining.saturating_sub(data.at.elapsed().as_millis() as u64);
        let deadline = match pending.get("deadline") {
            Some(Value::Int(at)) => format!(" · at about {}", inspect::format_time(*at)),
            _ => String::new(),
        };
        let gauge = Gauge::default()
            .block(panel("Counting down"))
            .gauge_style(Style::new().fg(VIOLET).bg(Color::Rgb(38, 29, 63)))
            .ratio((1.0 - remaining as f64 / total as f64).clamp(0.0, 1.0))
            .label(Span::styled(
                format!(
                    "{}: {} left{deadline}",
                    eventlog::pending_kind(text_of(pending, "kind")),
                    eventlog::duration(remaining)
                ),
                Style::new().fg(Color::White).bold(),
            ));
        frame.render_widget(gauge, countdown);
    }

    if check_height > 0 {
        let lines: Vec<Line> = if problems.is_empty() {
            vec![Line::from(Span::styled(
                "✓ All policies in place",
                Style::new().fg(GREEN),
            ))]
        } else {
            problems
                .iter()
                .map(|p| Line::from(Span::styled(format!("⚠ {p}"), Style::new().fg(RED))))
                .collect()
        };
        frame.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: true })
                .block(panel("Self-check")),
            check,
        );
    }

    let items: Vec<ListItem> = data
        .history
        .iter()
        .rev()
        .take(recent.height.saturating_sub(2) as usize)
        .map(row)
        .collect();
    frame.render_widget(List::new(items).block(panel("Recent changes")), recent);
}

fn tone_color(tone: Tone) -> Color {
    match tone {
        Tone::Plain => Color::Reset,
        Tone::Good => GREEN,
        Tone::Notice => AMBER,
        Tone::Alert => RED,
    }
}

fn when(time_ms: u64) -> String {
    let full = inspect::format_time(time_ms);
    // "YYYY-MM-DD HH:MM UTC" -> "MM-DD HH:MM", shorter in a list.
    full.get(5..16).unwrap_or(&full).to_string()
}

fn row(described: &Described) -> ListItem<'static> {
    ListItem::new(Line::from(vec![
        Span::styled(
            format!("{}  ", when(described.entry.time_ms)),
            Style::new().fg(MUTED),
        ),
        Span::styled(
            described.text.clone(),
            Style::new().fg(tone_color(described.tone)),
        ),
        if described.details.is_empty() {
            Span::raw("")
        } else {
            Span::styled(
                format!("  +{}", described.details.len()),
                Style::new().fg(MUTED),
            )
        },
    ]))
}

fn history(frame: &mut Frame, area: Rect, app: &mut App) {
    let Some(data) = app.data.as_ref() else {
        frame.render_widget(waiting_text(app).block(panel("History")), area);
        return;
    };
    let chain = match &data.chain {
        Chain::Intact { from_start: true } => {
            Span::styled(" chain intact ✓ ", Style::new().fg(GREEN))
        }
        Chain::Intact { from_start: false } => Span::styled(
            " chain intact ✓ (older entries trimmed by the phone) ",
            Style::new().fg(GREEN),
        ),
        Chain::Empty => Span::styled(" empty ", Style::new().fg(MUTED)),
        Chain::Broken { position, why } => Span::styled(
            format!(" CHAIN BROKEN at line {}: {why} ", position + 1),
            Style::new().fg(RED).bold(),
        ),
    };
    let [list_area, detail_area] =
        Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(area);
    // Newest first.
    let items: Vec<ListItem> = data.history.iter().rev().map(row).collect();
    let list = List::new(items)
        .block(
            panel(&format!("History · {} entries", data.history.len()))
                .title_bottom(Line::from(chain)),
        )
        .highlight_style(Style::new().bg(Color::Rgb(42, 47, 56)).bold())
        .highlight_symbol("▶ ");
    frame.render_stateful_widget(list, list_area, &mut app.history);

    let selected = app
        .history
        .selected()
        .and_then(|i| data.history.len().checked_sub(i + 1))
        .and_then(|i| data.history.get(i));
    let mut lines = Vec::new();
    if let Some(d) = selected {
        lines.push(Line::from(Span::styled(
            d.text.clone(),
            Style::new().fg(tone_color(d.tone)).bold(),
        )));
        lines.push(Line::from(Span::styled(
            format!(
                "#{} · {} · {}",
                d.entry.index,
                inspect::format_time(d.entry.time_ms),
                d.entry.kind
            ),
            Style::new().fg(MUTED),
        )));
        lines.push(Line::from(""));
        for detail in &d.details {
            let style = if detail.starts_with("LOOSENS") {
                Style::new().fg(AMBER)
            } else if detail.starts_with("tightens") {
                Style::new().fg(GREEN)
            } else {
                Style::new()
            };
            lines.push(Line::from(Span::styled(format!("• {detail}"), style)));
        }
        let raw = data
            .lines
            .iter()
            .find(|l| eventlog::parse(l).is_ok_and(|e| e.index == d.entry.index));
        if let Some(raw) = raw.filter(|_| d.entry.kind != "config") {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                raw.clone(),
                Style::new().fg(MUTED),
            )));
        }
    }
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(panel("Details")),
        detail_area,
    );
}

fn config(frame: &mut Frame, area: Rect, app: &App) {
    let Some(data) = app.data.as_ref() else {
        frame.render_widget(waiting_text(app).block(panel("Config")), area);
        return;
    };
    let Some(config) = data.config.as_ref() else {
        frame.render_widget(
            Paragraph::new("This phone has no config yet.").block(panel("Config")),
            area,
        );
        return;
    };
    let lines: Vec<Line> = config
        .to_toml()
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if trimmed.starts_with('#') {
                Line::from(Span::styled(line.to_string(), Style::new().fg(MUTED)))
            } else if trimmed.starts_with('[') {
                Line::from(Span::styled(line.to_string(), Style::new().fg(BLUE).bold()))
            } else if let Some((key, value)) = line.split_once('=') {
                Line::from(vec![
                    Span::styled(key.to_string(), Style::new().fg(VIOLET)),
                    Span::styled("=", Style::new().fg(MUTED)),
                    Span::styled(value.to_string(), Style::new().fg(GREEN)),
                ])
            } else {
                Line::from(line.to_string())
            }
        })
        .collect();
    frame.render_widget(
        Paragraph::new(lines).scroll((app.config_scroll, 0)).block(
            panel("Config in force").title_bottom(Line::from(Span::styled(
                " change it with: quitlock config pull <file>, edit, quitlock config push <file> ",
                Style::new().fg(MUTED),
            ))),
        ),
        area,
    );
}
