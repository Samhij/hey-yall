use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
    Frame,
};
use unicode_width::UnicodeWidthChar;

use crate::app::{App, Screen};
use crate::art::{self, Pose};
use crate::client::Role;

const INK: Color = Color::Rgb(42, 24, 16);
const PANEL: Color = Color::Rgb(74, 42, 24);
const ORANGE: Color = Color::Rgb(241, 143, 1);
const CREAM: Color = Color::Rgb(246, 231, 193);
const MUTED: Color = Color::Rgb(196, 165, 116);
const STAMP: Color = Color::Rgb(184, 84, 58);

const GREETING: &str = "\
Well hey there! I'm Miss Minutes.\n\
\n\
This desk is read-only. Ask me somethin' and I'll answer in plain talk. \
Hand me a file with /read if you want me to look it over — I can quote it, \
I just can't change it, and I won't run a thing on your machine. /help lists the forms.\n\
\n\
For all time. Always.";

pub(crate) fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    frame.render_widget(Block::default().style(ink()), area);
    if area.width < 40 || area.height < 10 {
        frame.render_widget(
            Paragraph::new("This desk needs a taller window, sugar.")
                .style(ink())
                .alignment(Alignment::Center),
            area,
        );
        return;
    }
    match app.screen {
        Screen::Chat => draw_chat(frame, area, app),
        Screen::Setup => draw_setup(frame, area, app),
    }
    if app.help {
        draw_help(frame, area);
    }
}

fn draw_chat(frame: &mut Frame, area: Rect, app: &mut App) {
    let mut constraints = vec![Constraint::Length(3), Constraint::Min(3)];
    if app.attachment.is_some() {
        constraints.push(Constraint::Length(1));
    }
    constraints.push(Constraint::Length(3));
    let rows = Layout::vertical(constraints).split(area);
    let mut index = 0;
    draw_header(frame, rows[index], app);
    index += 1;
    draw_body(frame, rows[index], app);
    index += 1;
    if let Some(file) = &app.attachment {
        let line = Line::from(vec![
            Span::styled(" attached ", Style::default().fg(INK).bg(ORANGE)),
            Span::styled(
                format!(" {}  ·  goes out with your next question", file.label),
                Style::default().fg(ORANGE).bg(INK),
            ),
        ]);
        frame.render_widget(Paragraph::new(line).style(ink()), rows[index]);
        index += 1;
    }
    draw_input(frame, rows[index], app);
}

fn draw_setup(frame: &mut Frame, area: Rect, app: &App) {
    let rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(6),
        Constraint::Length(3),
    ])
    .split(area);
    draw_header(frame, rows[0], app);
    let form_area = split_portrait(frame, rows[1], app);

    let body = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
    ])
    .split(form_area);

    let blurb = "Bring your own key and name the model. OpenAI-compatible endpoints only — OpenRouter, Groq, or a local server all count. The key stays in the clearance file on this machine.";
    let blurb_paragraph = Paragraph::new(blurb)
        .style(Style::default().fg(MUTED).bg(INK))
        .wrap(Wrap { trim: true });
    if body[0].height >= 3 {
        frame.render_widget(
            blurb_paragraph.block(plain_block(" TEMPORAL CLEARANCE ")),
            body[0],
        );
    } else {
        frame.render_widget(blurb_paragraph, body[0]);
    }

    let labels = ["Base URL", "API key", "Model"];
    let masks = [false, true, false];
    let placeholders = ["https://api.openai.com/v1", "paste your key", "gpt-4o-mini"];
    for (offset, ((label, mask), placeholder)) in
        labels.into_iter().zip(masks).zip(placeholders).enumerate()
    {
        let field = &app.setup.fields[offset];
        let active = app.setup.active == offset;
        let shown = if field.value.is_empty() {
            Line::from(Span::styled(
                placeholder,
                Style::default().fg(MUTED).add_modifier(Modifier::ITALIC),
            ))
        } else {
            editor_line(
                &field.value,
                field.cursor,
                body[offset + 1].width.saturating_sub(4) as usize,
                mask,
            )
        };
        frame.render_widget(
            Paragraph::new(shown).block(field_block(label, active)),
            body[offset + 1],
        );
    }

    draw_status_line(
        frame,
        rows[2],
        " ASK THE DESK ",
        &app.status,
        " Tab next · Enter file it · Esc back ",
    );
}

fn draw_body(frame: &mut Frame, area: Rect, app: &mut App) {
    let transcript = split_portrait(frame, area, app);
    draw_transcript(frame, transcript, app);
}

fn split_portrait(frame: &mut Frame, area: Rect, app: &App) -> Rect {
    let width = art::panel_width(area.width, area.height);
    if width == 0 {
        return area;
    }
    let cols = Layout::horizontal([Constraint::Length(width), Constraint::Min(24)]).split(area);
    draw_portrait(frame, cols[0], app);
    cols[1]
}

fn draw_portrait(frame: &mut Frame, area: Rect, app: &App) {
    let thinking = app.busy;
    let title = if thinking {
        " THINKING "
    } else {
        " MISS MINUTES "
    };
    let caption = if thinking {
        " checking the files "
    } else {
        " for all time "
    };
    let block = plain_block(title).title_bottom(
        Line::from(Span::styled(caption, Style::default().fg(MUTED))).right_aligned(),
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    let pose = if thinking { Pose::Thinking } else { Pose::Idle };
    let lines = art::render(pose, app.now.timestamp_millis(), inner.width, inner.height);
    frame.render_widget(Paragraph::new(lines).style(ink()), inner);
}

fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ORANGE))
        .style(ink())
        .title_top(Span::styled(
            " MISS MINUTES · TEMPORAL DESK ",
            Style::default()
                .fg(INK)
                .bg(ORANGE)
                .add_modifier(Modifier::BOLD),
        ))
        .title_top(
            Line::from(Span::styled(
                " READ ONLY ",
                Style::default()
                    .fg(CREAM)
                    .bg(STAMP)
                    .add_modifier(Modifier::BOLD),
            ))
            .right_aligned(),
        );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let second = app.now.timestamp().rem_euclid(60) as u32;
    let left = format!(
        " {}  {}   For all time. Always.",
        clock_face(second),
        app.now.format("%H:%M:%S")
    );
    let right = format!(
        "{} · {} ",
        app.config.model_label(),
        app.config.host_label()
    );
    let right_width = (display_width(&right) as u16).min(inner.width.saturating_sub(8));
    let cols =
        Layout::horizontal([Constraint::Min(8), Constraint::Length(right_width)]).split(inner);
    frame.render_widget(
        Paragraph::new(left).style(Style::default().fg(CREAM).bg(INK)),
        cols[0],
    );
    frame.render_widget(
        Paragraph::new(right)
            .style(Style::default().fg(ORANGE).bg(INK))
            .alignment(Alignment::Right),
        cols[1],
    );
}

fn draw_transcript(frame: &mut Frame, area: Rect, app: &mut App) {
    let width = area.width.saturating_sub(2) as usize;
    let lines = transcript_lines(app, width.max(1));
    let inner_h = area.height.saturating_sub(2);
    let total = u16::try_from(lines.len()).unwrap_or(u16::MAX);
    app.transcript_page = inner_h.max(1);
    app.transcript_max_scroll = total.saturating_sub(inner_h);
    if app.stick_to_bottom || app.scroll > app.transcript_max_scroll {
        app.scroll = app.transcript_max_scroll;
    }
    let paragraph = Paragraph::new(lines)
        .style(ink())
        .block(plain_block(" TRANSCRIPT "))
        .scroll((app.scroll, 0));
    frame.render_widget(paragraph, area);
}

fn transcript_lines(app: &App, width: usize) -> Vec<Line<'static>> {
    if app.messages.is_empty() {
        return styled_body("MISS MINUTES", GREETING, width, true);
    }
    let mut lines = Vec::new();
    for message in &app.messages {
        let (label, hers) = match message.role {
            Role::User => ("YOU", false),
            Role::Assistant => ("MISS MINUTES", true),
            Role::System => ("DESK", true),
        };
        let body = if message.content.is_empty() && hers && app.busy {
            "…"
        } else {
            message.content.as_str()
        };
        lines.extend(styled_body(label, body, width, hers));
    }
    lines
}

fn styled_body(label: &str, body: &str, width: usize, hers: bool) -> Vec<Line<'static>> {
    let label_style = if hers {
        Style::default().fg(ORANGE).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(CREAM).add_modifier(Modifier::BOLD)
    };
    let body_style = Style::default().fg(if hers {
        CREAM
    } else {
        Color::Rgb(255, 214, 160)
    });
    let mut lines = vec![Line::from(Span::styled(label.to_string(), label_style))];
    for row in wrap_words(body, width.max(1)) {
        lines.push(Line::from(Span::styled(row, body_style)));
    }
    lines.push(Line::from(""));
    lines
}

fn draw_input(frame: &mut Frame, area: Rect, app: &App) {
    let width = area.width.saturating_sub(4) as usize;
    let line = editor_line(&app.input.value, app.input.cursor, width.max(1), false);
    let status = truncate(&app.status, area.width.saturating_sub(4) as usize);
    let paragraph = Paragraph::new(line).block(field_block("ASK THE DESK", true).title_bottom(
        Line::from(Span::styled(status, Style::default().fg(MUTED))).right_aligned(),
    ));
    frame.render_widget(paragraph, area);
}

fn draw_status_line(frame: &mut Frame, area: Rect, title: &str, status: &str, hint: &str) {
    let paragraph = Paragraph::new(Span::styled(
        truncate(status, area.width.saturating_sub(4) as usize),
        Style::default().fg(CREAM),
    ))
    .block(plain_block(title).title_bottom(
        Line::from(Span::styled(hint.to_string(), Style::default().fg(MUTED))).right_aligned(),
    ));
    frame.render_widget(paragraph, area);
}

fn draw_help(frame: &mut Frame, area: Rect) {
    let popup = centered(
        area,
        62.min(area.width.saturating_sub(2)),
        16.min(area.height.saturating_sub(2)),
    );
    frame.render_widget(Clear, popup);
    let text = "\
/read <path>   look at one text file in this directory\n\
/read          drop the attached file\n\
/model <name>  switch models and remember it\n\
/setup         change the key, base URL, or model\n\
/clear         wipe the transcript\n\
/help          this card\n\
/quit          leave the desk\n\
\n\
Esc closes this card. She can quote a file. She cannot\n\
write one, and she cannot run a command.";
    frame.render_widget(
        Paragraph::new(text)
            .style(Style::default().fg(CREAM).bg(PANEL))
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(ORANGE))
                    .style(Style::default().bg(PANEL).fg(CREAM))
                    .title_top(Span::styled(
                        " VARIANTS & PROCEDURES ",
                        Style::default()
                            .fg(INK)
                            .bg(ORANGE)
                            .add_modifier(Modifier::BOLD),
                    )),
            ),
        popup,
    );
}

fn editor_line(value: &str, cursor: usize, width: usize, mask: bool) -> Line<'static> {
    let cursor = cursor.min(value.len());
    let rendered: String = if mask {
        "•".repeat(value.chars().count())
    } else {
        value.to_string()
    };
    let cursor_chars = value[..cursor].chars().count();
    let (shown, column) = window(&rendered, cursor_chars, width.max(1));
    let mut spans = Vec::new();
    for (index, ch) in shown.chars().enumerate() {
        if index == column {
            spans.push(Span::styled(
                ch.to_string(),
                Style::default()
                    .fg(INK)
                    .bg(ORANGE)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(ch.to_string(), Style::default().fg(CREAM)));
        }
    }
    if column >= shown.chars().count() {
        spans.push(Span::styled(" ", Style::default().fg(INK).bg(ORANGE)));
    }
    Line::from(spans)
}

fn window(value: &str, cursor_chars: usize, width: usize) -> (String, usize) {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() < width {
        return (value.to_string(), cursor_chars.min(chars.len()));
    }
    let mut start = cursor_chars.saturating_sub(width / 2);
    if start + width > chars.len() {
        start = chars.len().saturating_sub(width);
    }
    let end = (start + width).min(chars.len());
    let shown: String = chars[start..end].iter().collect();
    (shown, cursor_chars.saturating_sub(start))
}

fn wrap_words(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![];
    }
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut line = String::new();
        let mut col = 0usize;
        for word in paragraph.split(' ') {
            if word.is_empty() {
                if col + 1 > width && !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                    col = 0;
                }
                if !line.is_empty() {
                    line.push(' ');
                    col += 1;
                }
                continue;
            }
            let word_width = display_width(word);
            if word_width > width {
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                let mut piece = String::new();
                let mut piece_col = 0usize;
                for ch in word.chars() {
                    let w = UnicodeWidthChar::width(ch).unwrap_or(0).max(1);
                    if piece_col + w > width && !piece.is_empty() {
                        lines.push(std::mem::take(&mut piece));
                        piece_col = 0;
                    }
                    piece.push(ch);
                    piece_col += w;
                }
                line = piece;
                col = piece_col;
                continue;
            }
            let gap = if line.is_empty() { 0 } else { 1 };
            if col + gap + word_width > width && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                col = 0;
            } else if gap == 1 {
                line.push(' ');
                col += 1;
            }
            line.push_str(word);
            col += word_width;
        }
        lines.push(line);
    }
    lines
}

fn display_width(text: &str) -> usize {
    text.chars()
        .map(|ch| UnicodeWidthChar::width(ch).unwrap_or(0))
        .sum()
}

fn truncate(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut col = 0usize;
    for ch in text.chars() {
        let w = UnicodeWidthChar::width(ch).unwrap_or(0).max(1);
        if col + w > width {
            break;
        }
        out.push(ch);
        col += w;
    }
    out
}

fn clock_face(second: u32) -> &'static str {
    const FACES: [&str; 12] = [
        "🕛", "🕐", "🕑", "🕒", "🕓", "🕔", "🕕", "🕖", "🕗", "🕘", "🕙", "🕚",
    ];
    FACES[(second as usize) % FACES.len()]
}

fn ink() -> Style {
    Style::default().fg(CREAM).bg(INK)
}

fn plain_block(title: &str) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ORANGE))
        .style(ink())
        .title_top(Span::styled(
            title.to_string(),
            Style::default().fg(ORANGE).add_modifier(Modifier::BOLD),
        ))
}

fn field_block(title: &str, active: bool) -> Block<'static> {
    let border = if active { ORANGE } else { MUTED };
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border))
        .style(ink())
        .title_top(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(if active { INK } else { MUTED })
                .bg(if active { ORANGE } else { INK }),
        ))
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect::new(x, y, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_on_word_boundaries() {
        let lines = wrap_words("one two three four", 8);
        assert_eq!(lines, vec!["one two", "three", "four"]);
    }

    #[test]
    fn keeps_blank_lines() {
        let lines = wrap_words("a\n\nb", 10);
        assert_eq!(lines, vec!["a", "", "b"]);
    }

    #[test]
    fn setup_screen_names_the_desk() {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = crate::app::App::new();
        app.screen = crate::app::Screen::Setup;
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        let mut text = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                text.push_str(buffer[(x, y)].symbol());
            }
            text.push('\n');
        }
        assert!(text.contains("MISS MINUTES"), "{text}");
        assert!(text.contains("READ ONLY"), "{text}");
        assert!(text.contains("For all time. Always."), "{text}");
        assert!(text.contains("API key"), "{text}");
    }

    #[test]
    fn wide_chat_shows_her_portrait() {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;

        let backend = TestBackend::new(160, 48);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = crate::app::App::new();
        app.screen = crate::app::Screen::Chat;
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        let mut text = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                text.push_str(buffer[(x, y)].symbol());
            }
            text.push('\n');
        }
        assert!(text.contains("MISS MINUTES"), "{text}");
        assert!(text.contains("for all time"), "{text}");
        assert!(text.contains("Well hey there"), "{text}");

        app.busy = true;
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        let mut thinking = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                thinking.push_str(buffer[(x, y)].symbol());
            }
        }
        assert!(thinking.contains("THINKING"), "{thinking}");
        assert!(thinking.contains("checking the files"), "{thinking}");
    }

    #[test]
    fn window_follows_the_cursor() {
        let (shown, column) = window("abcdefghijklmnopqrstuvwxyz", 20, 5);
        assert_eq!(shown.chars().count(), 5);
        assert!(column < 5);
        assert!(shown.contains('u'));
    }
}
