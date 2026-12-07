use crate::chat::{Chat, DIM, GRAY, RED};
use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Color, Style},
    text::Line,
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

fn tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.)
    } else {
        n.to_string()
    }
}

fn meter(chat: &Chat) -> String {
    let mut parts = Vec::new();
    if chat.context > 0 {
        let budget = if chat.budget > 0 {
            format!("/{}", tokens(chat.budget))
        } else {
            String::new()
        };
        parts.push(format!("ctx:{}{budget}", tokens(chat.context)));
    }
    let count = |k: &str| chat.usage[k].as_u64().unwrap_or(0);
    if count("input") + count("output") > 0 {
        let mut sum = format!(
            "Σ {}in {}out",
            tokens(count("input")),
            tokens(count("output"))
        );
        for (key, label) in [("cacheRead", "hit"), ("cacheWrite", "write")] {
            if count(key) > 0 {
                sum.push_str(&format!(" {}{label}", tokens(count(key))));
            }
        }
        if let Some(cost) = chat.usage.pointer("/cost/total").and_then(|v| v.as_f64())
            && cost > 0.
            && chat.usage["quota"].is_null()
        {
            let digits = if cost < 1.0 { 3 } else { 2 };
            sum.push_str(&format!(" ${cost:.digits$}"));
        }
        parts.push(sum);
    }
    if let Some(quota) = chat.usage["quota"].as_str() {
        parts.push(quota.into());
    }
    parts.push(
        if chat.verbose {
            "C-v:terse"
        } else {
            "C-v:verbose"
        }
        .into(),
    );
    parts.join("  ")
}

pub struct Viewport {
    pub top: usize,
    pub bottom: usize,
    pub height: usize,
}
pub fn draw(f: &mut Frame, chat: &Chat) -> Viewport {
    let Rect {
        width: w,
        height: h,
        ..
    } = f.area();
    let base = Color::Rgb(255, 255, 255);
    f.buffer_mut().set_style(Rect::new(0, 0, w, h), base);
    let height = h.saturating_sub(2);

    let logical: Vec<_> = chat
        .rows
        .iter()
        .map(|row| {
            let color = if row.undone { DIM } else { row.color };
            let text = if row.undone {
                format!("(undone) {}", row.text)
            } else {
                row.text.clone()
            };
            (text, color)
        })
        .collect();
    let layout = |columns| {
        logical
            .iter()
            .flat_map(|(text, color)| {
                text.split('\n').flat_map(move |s| {
                    crate::wrap::rows(s, columns)
                        .into_iter()
                        .map(move |part| Line::styled(part, *color))
                })
            })
            .collect::<Vec<_>>()
    };
    let mut lines = layout(w);
    let scroll_bar = lines.len() > height as usize && w > 1;
    let columns = w.saturating_sub(u16::from(scroll_bar));

    if scroll_bar && chat.narrow_viewport {
        lines = layout(columns);
    }
    let bottom = lines.len().saturating_sub(height as usize);
    let top = chat.scroll.unwrap_or(bottom).min(bottom);
    f.render_widget(
        Paragraph::new(
            lines
                .into_iter()
                .skip(top)
                .take(height as usize)
                .collect::<Vec<_>>(),
        ),
        Rect::new(0, 0, columns, height),
    );
    if scroll_bar && height > 0 && w > 0 {
        let track = usize::from(height) * 2;
        let viewport = if chat.resized { height as usize } else { 1 };
        let thumb = (track * viewport / (bottom + viewport)).max(1);
        let start = (top * (track - thumb) + bottom / 2) / bottom.max(1);
        for y in 0..height {
            let half = 2 * usize::from(y);
            let filled = |n| n >= start && n < start + thumb;
            let symbol = match (filled(half), filled(half + 1)) {
                (true, true) => "█",
                (true, false) => "▀",
                (false, true) => "▄",
                _ => " ",
            };
            let cell = &mut f.buffer_mut()[(w - 1, y)];
            cell.set_symbol(symbol).set_bg(Color::Rgb(37, 37, 39));
            if symbol != " " {
                cell.set_fg(Color::Rgb(154, 158, 163));
            }
        }
    }
    let right = meter(chat);
    let right_w = right.width().min(w.saturating_sub(2) as usize) as u16;
    let status_y = h.saturating_sub(2);
    let left = match chat.phase.as_str() {
        "idle" => "[✓ idle]".into(),
        "background" => "[↓ background Esc:stop]".into(),
        "error" => "[✗ error]".into(),
        "thinking" | "tools" | "command" => {
            let mark = ["·", ".", "o", "O"][chat.chunks % 4];
            let count = if chat.phase == "thinking" && chat.stream_tokens > 0 {
                format!(" {} tok", tokens(chat.stream_tokens as u64))
            } else {
                String::new()
            };
            let tool = if chat.tool.is_empty() {
                String::new()
            } else {
                format!(" | {}", chat.tool)
            };
            format!(
                "[… {} {mark}{count}{tool} Ctrl+B:bg Esc:stop]",
                if chat.phase == "command" {
                    "thinking"
                } else {
                    &chat.phase
                }
            )
        }
        s => format!("[… {s}]"),
    };
    let available = w.saturating_sub(right_w + 1).saturating_sub(3).max(12) as usize;
    let left = if left.chars().count() > available {
        format!(
            "{}…",
            left.chars()
                .take(available.saturating_sub(1))
                .collect::<String>()
        )
    } else {
        left
    };
    f.render_widget(
        Paragraph::new(Line::styled(left, GRAY)),
        Rect::new(1, status_y, w.saturating_sub(2), 1),
    );
    f.render_widget(
        Paragraph::new(right).style(if chat.budget > 0 && chat.context * 10 > chat.budget * 9 {
            RED
        } else {
            DIM
        }),
        Rect::new(w.saturating_sub(right_w + 1), status_y, right_w, 1),
    );
    let input_w = w.saturating_sub(1).max(1);
    let prefix = &chat.editor.text[..chat.editor.cursor];
    let current = prefix.rsplit('\n').next().unwrap_or("");
    let line = chat.editor.text[prefix.len() - current.len()..]
        .split('\n')
        .next()
        .unwrap_or("");
    let mut remaining = current.len();
    let mut visible = "";
    let mut cursor = 0;
    for visual in crate::wrap::rows(line, input_w) {
        visible = visual;
        if remaining < visual.len() {
            cursor = visual[..remaining].width();
            break;
        }
        remaining -= visual.len();
        cursor = visual.width();
    }
    let (text, fg) = if chat.editor.text.is_empty() {
        (
            "Type a message or /help — Alt+Enter for newline",
            Color::Rgb(102, 102, 102),
        )
    } else {
        (visible, base)
    };
    f.render_widget(
        Paragraph::new(Line::styled(text, Style::default().fg(fg))),
        Rect::new(1, h.saturating_sub(1), w.saturating_sub(1), 1),
    );
    f.set_cursor_position(Position::new(
        (1 + (cursor % input_w as usize) as u16).min(w.saturating_sub(1)),
        h.saturating_sub(1),
    ));
    Viewport {
        top,
        bottom,
        height: height as usize,
    }
}
