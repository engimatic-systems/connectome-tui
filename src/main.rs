mod chat;
mod connection;
mod editor;
mod view;
mod wrap;

use chat::{Chat, DIM};
use crossterm::{
    cursor::Show,
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event, KeyCode as K, KeyEventKind, KeyModifiers as M, MouseEventKind,
    },
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use serde_json::json;
use std::{
    env,
    io::stdout,
    time::{Duration, Instant},
};

struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = execute!(
            stdout(),
            DisableMouseCapture,
            DisableBracketedPaste,
            LeaveAlternateScreen,
            Show
        );
        let _ = disable_raw_mode();
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let endpoint = match args.next().as_deref() {
        None => env::var("CONNECTOME_WS").unwrap_or_else(|_| "ws://127.0.0.1:7340/ws".into()),
        Some("--help" | "-h") => {
            println!(
                "Usage: connectome-tui [ws://HOST:PORT/ws]\nDefaults to CONNECTOME_WS or ws://127.0.0.1:7340/ws. Ctrl+D with an empty composer detaches."
            );
            return Ok(());
        }
        Some(s) if s.starts_with("ws://") => s.into(),
        _ => return Err("expected a ws:// endpoint (see --help)".into()),
    };
    if args.next().is_some() || !endpoint.starts_with("ws://") {
        return Err("expected a single ws:// endpoint".into());
    }
    crossterm::style::force_color_output(true);
    enable_raw_mode()?;
    let _restore = Restore;
    execute!(
        stdout(),
        EnterAlternateScreen,
        EnableBracketedPaste,
        EnableMouseCapture
    )?;
    let mut term = Terminal::new(CrosstermBackend::new(stdout()))?;
    let net = connection::listen(endpoint.clone());
    let mut chat = Chat::new(endpoint);
    let mut viewport = view::Viewport {
        top: 0,
        bottom: 0,
        height: 1,
    };
    let mut dirty = true;
    let mut last_tick = Instant::now();
    loop {
        for update in net.try_iter().take(256) {
            match update {
                connection::Event::Open(sender) => {
                    chat.socket = Some(sender);
                    chat.phase = "connecting".into();
                }
                connection::Event::Closed(reason) => {
                    if chat.quitting {
                        return Ok(());
                    }
                    chat.disconnected(&reason);
                }
                connection::Event::Frame(frame) => chat.frame(frame),
            }
            dirty = true;
        }
        if last_tick.elapsed() >= Duration::from_millis(500) {
            last_tick = Instant::now();
            if matches!(chat.phase.as_str(), "thinking" | "command" | "tools") {
                chat.chunks += 1;
                dirty = true;
            }
        }
        if dirty {
            chat.prune();
            term.draw(|f| viewport = view::draw(f, &chat))?;
            dirty = false;
        }
        if !event::poll(Duration::from_millis(16))? {
            continue;
        }
        dirty = true;
        let scroll = match event::read()? {
            Event::Resize(_, _) => {
                chat.resized = true;
                chat.narrow_viewport = viewport.bottom > 0;
                0
            }
            Event::Paste(text) => {
                chat.editor.paste(&text);
                0
            }
            Event::Mouse(m) => match m.kind {
                MouseEventKind::ScrollUp => -1,
                MouseEventKind::ScrollDown => 1,
                _ => 0,
            },
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                let ctrl = k.modifiers.contains(M::CONTROL);
                match k.code {
                    K::Char('d') if ctrl && chat.editor.text.is_empty() => break,
                    K::Char('v') if ctrl => {
                        chat.verbose = !chat.verbose;
                        chat.line(
                            if chat.verbose {
                                "(verbose: on — showing agent thoughts & subagent results)"
                            } else {
                                "(verbose: off)"
                            },
                            DIM,
                        );
                    }
                    K::Char('b') if ctrl => chat.background_turn(),
                    K::Char('c') if ctrl => {
                        chat.send(json!({"type":"command","command":"/quit"}));
                    }
                    K::Char('j') if ctrl => chat.editor.insert("\n"),
                    K::Enter if k.modifiers.contains(M::ALT) => chat.editor.insert("\n"),
                    K::Enter => chat.submit(),
                    K::Char('d') if ctrl => chat.editor.delete(),
                    K::Char('a') if ctrl => chat.editor.home(),
                    K::Char('e') if ctrl => chat.editor.end(),
                    K::Char(c) if !ctrl && !k.modifiers.contains(M::ALT) => {
                        chat.editor.insert(&c.to_string())
                    }
                    K::Backspace => chat.editor.backspace(),
                    K::Delete => chat.editor.delete(),
                    K::Left => chat.editor.left(),
                    K::Right => chat.editor.right(),
                    K::Home => chat.editor.home(),
                    K::End => chat.editor.end(),
                    K::Up => chat.editor.vertical(false),
                    K::Down => chat.editor.vertical(true),
                    K::Esc if !matches!(chat.phase.as_str(), "idle" | "error") => {
                        chat.interrupting = chat.send(json!({"type":"interrupt"}));
                    }
                    _ => {}
                }
                match k.code {
                    K::PageUp => -(viewport.height as isize),
                    K::PageDown => viewport.height as isize,
                    _ => 0,
                }
            }
            _ => 0,
        };
        if scroll != 0 {
            let at = viewport
                .top
                .saturating_add_signed(scroll)
                .min(viewport.bottom);
            chat.scroll = (at < viewport.bottom).then_some(at);
        }
    }
    Ok(())
}
