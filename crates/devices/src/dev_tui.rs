use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::{DefaultTerminal, Frame};
use serde_json::{Value, json};

use crate::dev::DevClient;

const LOG_CAPACITY: usize = 2000;
const STATUS_EVERY: Duration = Duration::from_secs(5);
const LOGS_EVERY: Duration = Duration::from_secs(1);
const INPUT_POLL: Duration = Duration::from_millis(100);
const HELP: &str = "↑↓ select · space toggle · e eval · r restart · q quit";

#[derive(Clone, Debug, PartialEq)]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Browse,
    Eval,
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Nothing,
    Toggle { id: String, enabled: bool },
    Eval { plugin: String, code: String },
    Restart,
    Quit,
}

pub enum Message {
    Status(Value),
    Logs(Vec<String>),
    Note(String),
}

pub struct App {
    pub plugins: Vec<Plugin>,
    pub selected: usize,
    pub status: Vec<String>,
    pub logs: VecDeque<String>,
    pub input: String,
    pub mode: Mode,
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

pub fn plugins_from(status: &Value) -> Vec<Plugin> {
    status["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|plugin| {
            let id = text(plugin, "id");
            (!id.is_empty()).then(|| Plugin {
                name: Some(text(plugin, "name"))
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| id.clone()),
                version: text(plugin, "version"),
                enabled: plugin["enabled"].as_bool().unwrap_or(false),
                id,
            })
        })
        .collect()
}

pub fn status_lines(status: &Value) -> Vec<String> {
    status
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| key.as_str() != "plugins")
        .filter_map(|(key, value)| match value {
            Value::String(text) => Some(format!("{key}: {text}")),
            Value::Number(number) => Some(format!("{key}: {number}")),
            Value::Bool(flag) => Some(format!("{key}: {flag}")),
            _ => None,
        })
        .collect()
}

impl Default for App {
    fn default() -> Self {
        App {
            plugins: Vec::new(),
            selected: 0,
            status: Vec::new(),
            logs: VecDeque::new(),
            input: String::new(),
            mode: Mode::Browse,
        }
    }
}

impl App {
    pub fn apply_status(&mut self, status: &Value) {
        let current = self
            .plugins
            .get(self.selected)
            .map(|plugin| plugin.id.clone());
        self.plugins = plugins_from(status);
        self.status = status_lines(status);
        self.selected = current
            .and_then(|id| self.plugins.iter().position(|plugin| plugin.id == id))
            .unwrap_or(0)
            .min(self.plugins.len().saturating_sub(1));
    }

    pub fn push_log(&mut self, line: String) {
        self.logs.push_back(line);

        while self.logs.len() > LOG_CAPACITY {
            self.logs.pop_front();
        }
    }

    fn selected_plugin(&self) -> Option<&Plugin> {
        self.plugins.get(self.selected)
    }

    pub fn key(&mut self, code: KeyCode, modifiers: KeyModifiers) -> Action {
        if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
            return Action::Quit;
        }

        match self.mode {
            Mode::Browse => self.browse_key(code),
            Mode::Eval => self.eval_key(code),
        }
    }

    fn browse_key(&mut self, code: KeyCode) -> Action {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => Action::Quit,
            KeyCode::Up | KeyCode::Char('k') => {
                self.selected = self.selected.saturating_sub(1);
                Action::Nothing
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.selected = (self.selected + 1).min(self.plugins.len().saturating_sub(1));
                Action::Nothing
            }
            KeyCode::Char(' ') | KeyCode::Enter => match self.plugins.get_mut(self.selected) {
                Some(plugin) => {
                    plugin.enabled = !plugin.enabled;

                    Action::Toggle {
                        id: plugin.id.clone(),
                        enabled: plugin.enabled,
                    }
                }
                None => Action::Nothing,
            },
            KeyCode::Char('e' | ':') if self.selected_plugin().is_some() => {
                self.mode = Mode::Eval;
                Action::Nothing
            }
            KeyCode::Char('r') => Action::Restart,
            _ => Action::Nothing,
        }
    }

    fn eval_key(&mut self, code: KeyCode) -> Action {
        match code {
            KeyCode::Esc => {
                self.mode = Mode::Browse;
                Action::Nothing
            }
            KeyCode::Enter => {
                let code = std::mem::take(&mut self.input);

                match self.selected_plugin() {
                    Some(plugin) if !code.trim().is_empty() => Action::Eval {
                        plugin: plugin.id.clone(),
                        code,
                    },
                    _ => Action::Nothing,
                }
            }
            KeyCode::Backspace => {
                self.input.pop();
                Action::Nothing
            }
            KeyCode::Char(character) => {
                self.input.push(character);
                Action::Nothing
            }
            _ => Action::Nothing,
        }
    }
}

fn plugin_item(plugin: &Plugin) -> ListItem<'static> {
    let (mark, color) = if plugin.enabled {
        ("●", Color::Green)
    } else {
        ("○", Color::DarkGray)
    };

    ListItem::new(Line::from(vec![
        Span::styled(format!("{mark} "), Style::default().fg(color)),
        Span::raw(plugin.name.clone()),
        Span::styled(
            format!(" {}", plugin.version),
            Style::default().fg(Color::DarkGray),
        ),
    ]))
}

fn draw(frame: &mut Frame, app: &App) {
    let [body, input, help] = Layout::vertical([
        Constraint::Min(5),
        Constraint::Length(3),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(32), Constraint::Percentage(68)]).areas(body);
    let [status, logs] = Layout::vertical([
        Constraint::Length(app.status.len().clamp(1, 8) as u16 + 2),
        Constraint::Min(3),
    ])
    .areas(right);
    let list = List::new(app.plugins.iter().map(plugin_item))
        .block(Block::bordered().title(format!(" Plugins ({}) ", app.plugins.len())))
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    let mut state = ListState::default().with_selected(Some(app.selected));
    frame.render_stateful_widget(list, left, &mut state);
    frame.render_widget(
        Paragraph::new(app.status.join("\n")).block(Block::bordered().title(" Device ")),
        status,
    );
    let visible = usize::from(logs.height.saturating_sub(2));
    let tail: Vec<Line> = app
        .logs
        .iter()
        .skip(app.logs.len().saturating_sub(visible))
        .map(|line| Line::raw(line.clone()))
        .collect();
    frame.render_widget(
        Paragraph::new(tail)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Log ")),
        logs,
    );
    let target = app
        .selected_plugin()
        .map(|plugin| plugin.id.as_str())
        .unwrap_or_default();

    let (title, style) = match app.mode {
        Mode::Eval => (
            format!(" Lua in {target} "),
            Style::default().fg(Color::Yellow),
        ),
        Mode::Browse => (
            " Lua (press e) ".to_owned(),
            Style::default().fg(Color::DarkGray),
        ),
    };

    frame.render_widget(
        Paragraph::new(app.input.as_str())
            .block(Block::bordered().title(title).border_style(style)),
        input,
    );
    frame.render_widget(
        Paragraph::new(HELP).style(Style::default().fg(Color::DarkGray)),
        help,
    );
}

fn log_lines(reply: &str, since: &mut i64) -> Vec<String> {
    let entries: Vec<Value> = serde_json::from_str(reply).unwrap_or_default();

    entries
        .into_iter()
        .map(|entry| {
            *since = entry["id"].as_i64().unwrap_or(*since);
            text(&entry, "line")
        })
        .collect()
}

fn poll(client: &DevClient, sender: &Sender<Message>) {
    let mut since = 0;
    let mut last_status: Option<Instant> = None;

    loop {
        if last_status.is_none_or(|at| at.elapsed() >= STATUS_EVERY) {
            last_status = Some(Instant::now());

            let message = match client.request("GET", "/status", None) {
                Ok(reply) => serde_json::from_str(&reply)
                    .map(Message::Status)
                    .unwrap_or_else(|error| {
                        Message::Note(format!("Failed to read the status: {error}"))
                    }),
                Err(error) => Message::Note(format!("Failed to reach the device: {error}")),
            };

            if sender.send(message).is_err() {
                return;
            }
        }

        if let Ok(reply) = client.request("GET", &format!("/logs?since={since}"), None) {
            let lines = log_lines(&reply, &mut since);

            if !lines.is_empty() && sender.send(Message::Logs(lines)).is_err() {
                return;
            }
        }

        std::thread::sleep(LOGS_EVERY);
    }
}

fn eval_reply(reply: &str) -> String {
    serde_json::from_str::<Value>(reply)
        .ok()
        .and_then(|parsed| parsed["result"].as_str().map(str::to_owned))
        .unwrap_or_else(|| reply.trim().to_owned())
}

fn perform(client: &DevClient, action: Action, sender: &Sender<Message>) {
    let client = client.clone();
    let sender = sender.clone();
    std::thread::spawn(move || {
        let note = match action {
            Action::Toggle { id, enabled } => client
                .json(
                    "POST",
                    "/plugin/enabled",
                    &json!({"id": id, "enabled": enabled}),
                )
                .map(|_| format!("{} {id}", if enabled { "enabled" } else { "disabled" })),
            Action::Eval { plugin, code } => client
                .json("POST", "/eval", &json!({"plugin": plugin, "code": code}))
                .map(|reply| format!("> {code}\n= {}", eval_reply(&reply))),
            Action::Restart => client
                .json("POST", "/reload", &json!({}))
                .map(|_| "restarted plugins in place".to_owned()),
            Action::Nothing | Action::Quit => return,
        };

        let _ = sender.send(Message::Note(
            note.unwrap_or_else(|error| format!("Failed: {error}")),
        ));

        if let Ok(reply) = client.request("GET", "/status", None)
            && let Ok(status) = serde_json::from_str(&reply)
        {
            let _ = sender.send(Message::Status(status));
        }
    });
}

fn receive(app: &mut App, receiver: &Receiver<Message>) {
    while let Ok(message) = receiver.try_recv() {
        match message {
            Message::Status(status) => app.apply_status(&status),
            Message::Logs(lines) => lines.into_iter().for_each(|line| app.push_log(line)),
            Message::Note(note) => note.lines().for_each(|line| app.push_log(line.to_owned())),
        }
    }
}

fn event_loop(terminal: &mut DefaultTerminal, client: &DevClient) -> Result<(), String> {
    let (sender, receiver) = mpsc::channel();
    let poller = client.clone();
    let polling = sender.clone();
    std::thread::spawn(move || poll(&poller, &polling));
    let mut app = App::default();

    loop {
        receive(&mut app, &receiver);
        terminal
            .draw(|frame| draw(frame, &app))
            .map_err(|error| error.to_string())?;

        if !event::poll(INPUT_POLL).map_err(|error| error.to_string())? {
            continue;
        }

        if let Event::Key(key) = event::read().map_err(|error| error.to_string())?
            && key.kind == KeyEventKind::Press
        {
            match app.key(key.code, key.modifiers) {
                Action::Quit => return Ok(()),
                Action::Nothing => {}
                action => perform(client, action, &sender),
            }
        }
    }
}

pub fn run(client: &DevClient) -> Result<(), String> {
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, client);
    ratatui::restore();

    result
}
