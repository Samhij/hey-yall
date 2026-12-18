use std::io::{self, Stdout};
use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Local};
use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use futures_util::StreamExt;
use ratatui::{backend::CrosstermBackend, Terminal};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::client::{self, Message, Role, StreamUpdate};
use crate::config::{self, Config};
use crate::files::{self, Attachment};
use crate::ui;

pub(crate) struct App {
    pub(crate) config: Config,
    pub(crate) screen: Screen,
    pub(crate) messages: Vec<Message>,
    pub(crate) input: Editor,
    pub(crate) setup: SetupForm,
    pub(crate) attachment: Option<Attachment>,
    pub(crate) status: String,
    pub(crate) busy: bool,
    pub(crate) help: bool,
    pub(crate) quit: bool,
    pub(crate) scroll: u16,
    pub(crate) stick_to_bottom: bool,
    pub(crate) transcript_page: u16,
    pub(crate) transcript_max_scroll: u16,
    pub(crate) now: DateTime<Local>,
    cwd: PathBuf,
    http: reqwest::Client,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Chat,
    Setup,
}

pub(crate) struct Editor {
    pub(crate) value: String,
    pub(crate) cursor: usize,
}

impl Editor {
    fn new() -> Self {
        Self {
            value: String::new(),
            cursor: 0,
        }
    }

    fn from_value(value: String) -> Self {
        let cursor = value.len();
        Self { value, cursor }
    }

    fn insert_char(&mut self, ch: char) {
        if ch.is_control() {
            return;
        }
        self.value.insert(self.cursor, ch);
        self.cursor += ch.len_utf8();
    }

    fn insert_str(&mut self, text: &str) {
        let clean: String = text
            .chars()
            .map(|ch| if ch == '\n' || ch == '\r' { ' ' } else { ch })
            .collect();
        self.value.insert_str(self.cursor, &clean);
        self.cursor += clean.len();
    }

    fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let prev = self.value[..self.cursor]
            .chars()
            .next_back()
            .expect("cursor sits on a char boundary");
        let start = self.cursor - prev.len_utf8();
        self.value.replace_range(start..self.cursor, "");
        self.cursor = start;
    }

    fn delete(&mut self) {
        if self.cursor >= self.value.len() {
            return;
        }
        let next = self.value[self.cursor..]
            .chars()
            .next()
            .expect("cursor sits on a char boundary");
        self.value
            .replace_range(self.cursor..self.cursor + next.len_utf8(), "");
    }

    fn left(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let prev = self.value[..self.cursor]
            .chars()
            .next_back()
            .expect("cursor sits on a char boundary");
        self.cursor -= prev.len_utf8();
    }

    fn right(&mut self) {
        if self.cursor >= self.value.len() {
            return;
        }
        let next = self.value[self.cursor..]
            .chars()
            .next()
            .expect("cursor sits on a char boundary");
        self.cursor += next.len_utf8();
    }

    fn home(&mut self) {
        self.cursor = 0;
    }

    fn end(&mut self) {
        self.cursor = self.value.len();
    }

    fn clear(&mut self) {
        self.value.clear();
        self.cursor = 0;
    }

    fn take_trimmed(&mut self) -> String {
        self.cursor = 0;
        std::mem::take(&mut self.value).trim().to_string()
    }
}

pub(crate) struct SetupForm {
    pub(crate) fields: [Editor; 3],
    pub(crate) active: usize,
}

impl SetupForm {
    fn from_config(config: &Config) -> Self {
        let base = if config.base_url.trim().is_empty() {
            config::DEFAULT_BASE_URL.to_string()
        } else {
            config.base_url.clone()
        };
        let active = if config.api_key.trim().is_empty() {
            1
        } else if config.model.trim().is_empty() {
            2
        } else {
            0
        };
        Self {
            fields: [
                Editor::from_value(base),
                Editor::from_value(config.api_key.clone()),
                Editor::from_value(config.model.clone()),
            ],
            active,
        }
    }

    fn active_mut(&mut self) -> &mut Editor {
        &mut self.fields[self.active]
    }

    fn to_config(&self) -> Config {
        Config {
            base_url: self.fields[0].value.clone(),
            api_key: self.fields[1].value.clone(),
            model: self.fields[2].value.clone(),
        }
        .trimmed()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    Help,
    Quit,
    Clear,
    Setup,
    Model(String),
    Read(String),
    Unknown(String),
}

fn parse_command(raw: &str) -> Command {
    let raw = raw.trim();
    let (cmd, arg) = match raw.split_once(char::is_whitespace) {
        Some((cmd, arg)) => (cmd, arg.trim()),
        None => (raw, ""),
    };
    match cmd.to_ascii_lowercase().as_str() {
        "/help" => Command::Help,
        "/quit" | "/exit" | "/q" => Command::Quit,
        "/clear" => Command::Clear,
        "/setup" => Command::Setup,
        "/model" => Command::Model(arg.to_string()),
        "/read" => Command::Read(arg.to_string()),
        other => Command::Unknown(other.to_string()),
    }
}

impl App {
    pub fn new() -> Self {
        let (config, status) = match config::load() {
            Ok(config) => {
                let status = if config.is_ready() {
                    "The desk is open. Read only.".to_string()
                } else {
                    "First day on the desk. File your key and a model.".to_string()
                };
                (config, status)
            }
            Err(err) => (
                Config::default(),
                format!("I couldn't read the clearance file: {err}"),
            ),
        };
        let screen = if config.is_ready() {
            Screen::Chat
        } else {
            Screen::Setup
        };
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self {
            setup: SetupForm::from_config(&config),
            config,
            screen,
            messages: Vec::new(),
            input: Editor::new(),
            attachment: None,
            status,
            busy: false,
            help: false,
            quit: false,
            scroll: 0,
            stick_to_bottom: true,
            transcript_page: 1,
            transcript_max_scroll: 0,
            now: Local::now(),
            cwd,
            http: client::http_client(),
        }
    }

    pub async fn run(
        mut self,
        terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    ) -> io::Result<()> {
        let mut events = EventStream::new();
        let mut ticker = tokio::time::interval(Duration::from_millis(200));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let (stream_tx, mut stream_rx) = unbounded_channel::<StreamUpdate>();

        while !self.quit {
            terminal.draw(|frame| ui::draw(frame, &mut self))?;
            tokio::select! {
                biased;
                update = stream_rx.recv() => {
                    if let Some(update) = update {
                        self.on_stream(update);
                    }
                }
                event = events.next() => {
                    match event {
                        Some(Ok(event)) => self.on_event(event, &stream_tx),
                        Some(Err(err)) => {
                            self.status = format!("The terminal hiccuped: {err}");
                        }
                        None => self.quit = true,
                    }
                }
                _ = ticker.tick() => {
                    self.now = Local::now();
                }
            }
        }
        Ok(())
    }

    fn on_event(&mut self, event: Event, stream_tx: &UnboundedSender<StreamUpdate>) {
        let Event::Key(key) = event else {
            if let Event::Paste(text) = event {
                self.paste(&text);
            }
            return;
        };
        if key.kind == KeyEventKind::Release {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        if self.help {
            self.help = false;
            return;
        }
        match self.screen {
            Screen::Setup => self.on_setup_key(key),
            Screen::Chat => self.on_chat_key(key, stream_tx),
        }
    }

    fn paste(&mut self, text: &str) {
        if self.help {
            self.help = false;
            return;
        }
        match self.screen {
            Screen::Setup => self.setup.active_mut().insert_str(text),
            Screen::Chat => self.input.insert_str(text),
        }
    }

    fn on_setup_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                if self.config.is_ready() {
                    self.screen = Screen::Chat;
                    self.status = "Clearance left as it was.".to_string();
                } else {
                    self.quit = true;
                }
            }
            KeyCode::Tab | KeyCode::Down => {
                self.setup.active = (self.setup.active + 1) % 3;
            }
            KeyCode::BackTab | KeyCode::Up => {
                self.setup.active = (self.setup.active + 2) % 3;
            }
            KeyCode::Enter => self.save_setup(),
            KeyCode::Backspace => self.setup.active_mut().backspace(),
            KeyCode::Delete => self.setup.active_mut().delete(),
            KeyCode::Left => self.setup.active_mut().left(),
            KeyCode::Right => self.setup.active_mut().right(),
            KeyCode::Home => self.setup.active_mut().home(),
            KeyCode::End => self.setup.active_mut().end(),
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.setup.active_mut().clear();
            }
            KeyCode::Char(ch) => self.setup.active_mut().insert_char(ch),
            _ => {}
        }
    }

    fn save_setup(&mut self) {
        let draft = self.setup.to_config();
        if let Err(err) = client::chat_completions_url(&draft.base_url) {
            self.status = err;
            return;
        }
        if draft.api_key.is_empty() {
            self.status = "I need a key before I can open the desk.".to_string();
            self.setup.active = 1;
            return;
        }
        if draft.model.is_empty() {
            self.status = "Tell me which model to ask.".to_string();
            self.setup.active = 2;
            return;
        }
        match config::save(&draft) {
            Ok(()) => {
                self.config = draft;
                self.screen = Screen::Chat;
                self.status = "Clearance filed. For all time. Always.".to_string();
            }
            Err(err) => self.status = format!("I couldn't file that: {err}"),
        }
    }

    fn on_chat_key(&mut self, key: KeyEvent, stream_tx: &UnboundedSender<StreamUpdate>) {
        match key.code {
            KeyCode::Enter => self.submit(stream_tx),
            KeyCode::Backspace => self.input.backspace(),
            KeyCode::Delete => self.input.delete(),
            KeyCode::Left => self.input.left(),
            KeyCode::Right => self.input.right(),
            KeyCode::Home => self.input.home(),
            KeyCode::End => self.input.end(),
            KeyCode::PageUp => self.page_up(),
            KeyCode::PageDown => self.page_down(),
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input.clear();
            }
            KeyCode::Char('d')
                if key.modifiers.contains(KeyModifiers::CONTROL) && self.input.value.is_empty() =>
            {
                self.quit = true;
            }
            KeyCode::Char(ch) => self.input.insert_char(ch),
            _ => {}
        }
    }

    fn page_up(&mut self) {
        self.stick_to_bottom = false;
        let page = self.transcript_page.max(1);
        self.scroll = self.scroll.saturating_sub(page);
    }

    fn page_down(&mut self) {
        let page = self.transcript_page.max(1);
        let next = self.scroll.saturating_add(page);
        if next >= self.transcript_max_scroll {
            self.scroll = self.transcript_max_scroll;
            self.stick_to_bottom = true;
        } else {
            self.scroll = next;
        }
    }

    fn submit(&mut self, stream_tx: &UnboundedSender<StreamUpdate>) {
        let text = self.input.take_trimmed();
        if text.is_empty() {
            return;
        }
        if self.busy {
            self.input.insert_str(&text);
            self.input.end();
            self.status = "One moment, sugar. I'm still readin'.".to_string();
            return;
        }
        if text.starts_with('/') {
            self.run_command(&text);
            return;
        }
        self.ask(text, stream_tx);
    }

    fn run_command(&mut self, text: &str) {
        match parse_command(text) {
            Command::Help => self.help = true,
            Command::Quit => self.quit = true,
            Command::Clear => {
                self.messages.clear();
                self.attachment = None;
                self.scroll = 0;
                self.stick_to_bottom = true;
                self.status = "Transcript filed away. Clean desk.".to_string();
            }
            Command::Setup => {
                self.setup = SetupForm::from_config(&self.config);
                self.screen = Screen::Setup;
                self.status = "Update the clearance. Esc leaves it as it was.".to_string();
            }
            Command::Model(model) => {
                if model.is_empty() {
                    self.status = format!(
                        "Current model is {}. Try /model <name>.",
                        if self.config.model.is_empty() {
                            "(none yet)"
                        } else {
                            self.config.model.as_str()
                        }
                    );
                    return;
                }
                self.config.model = model.clone();
                self.status = match config::save(&self.config) {
                    Ok(()) => format!("Model set to {model}. I'll remember."),
                    Err(err) => format!("I heard {model}, but I couldn't file it: {err}"),
                };
            }
            Command::Read(path) => {
                if path.is_empty() {
                    self.attachment = None;
                    self.status = "Attachment cleared.".to_string();
                    return;
                }
                match files::read_attachment(&self.cwd, &path) {
                    Ok(file) => {
                        self.status = format!("Filed {path}. I'll look. I won't touch.");
                        self.attachment = Some(file);
                    }
                    Err(err) => self.status = err.to_string(),
                }
            }
            Command::Unknown(cmd) => {
                self.status = format!("I don't have a form for {cmd}. Try /help.");
            }
        }
    }

    fn ask(&mut self, text: String, stream_tx: &UnboundedSender<StreamUpdate>) {
        let history = self.messages.clone();
        let attachment = self.attachment.take();
        let messages = client::build_messages(&history, &text, attachment.as_ref());
        self.messages.push(Message {
            role: Role::User,
            content: text,
        });
        self.messages.push(Message {
            role: Role::Assistant,
            content: String::new(),
        });
        self.busy = true;
        self.stick_to_bottom = true;
        self.status = "Checking the temporal files...".to_string();

        let http = self.http.clone();
        let config = self.config.clone();
        let tx = stream_tx.clone();
        tokio::spawn(async move {
            client::stream_chat(&http, &config, &messages, tx).await;
        });
    }

    fn on_stream(&mut self, update: StreamUpdate) {
        match update {
            StreamUpdate::Token(token) => {
                if let Some(last) = self.messages.last_mut() {
                    if last.role == Role::Assistant {
                        last.content.push_str(&token);
                    }
                }
            }
            StreamUpdate::Done => {
                self.busy = false;
                self.status = "For all time. Always.".to_string();
                if let Some(last) = self.messages.last_mut() {
                    if last.role == Role::Assistant && last.content.is_empty() {
                        last.content =
                            "Well, the timeline came back empty. Want to try that again?"
                                .to_string();
                    }
                }
            }
            StreamUpdate::Error(err) => {
                self.busy = false;
                let voiced = format!("Hold on, sugar — {err}");
                self.status = voiced.clone();
                if let Some(last) = self.messages.last_mut() {
                    if last.role == Role::Assistant {
                        if last.content.is_empty() {
                            last.content = voiced;
                        } else {
                            last.content.push_str("\n\n");
                            last.content.push_str(&voiced);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_moves_by_character() {
        let mut editor = Editor::new();
        editor.insert_str("café");
        editor.left();
        editor.backspace();
        assert_eq!(editor.value, "caé");
        editor.end();
        editor.backspace();
        assert_eq!(editor.value, "ca");
        editor.home();
        editor.delete();
        assert_eq!(editor.value, "a");
    }

    #[test]
    fn commands_parse() {
        assert_eq!(parse_command("  /HELP  "), Command::Help);
        assert_eq!(
            parse_command("/model gpt-4o-mini"),
            Command::Model("gpt-4o-mini".into())
        );
        assert_eq!(
            parse_command("/read notes/a b.txt"),
            Command::Read("notes/a b.txt".into())
        );
        assert_eq!(parse_command("/read"), Command::Read(String::new()));
        assert_eq!(parse_command("/nope"), Command::Unknown("/nope".into()));
        assert_eq!(parse_command("/quit"), Command::Quit);
    }
}
