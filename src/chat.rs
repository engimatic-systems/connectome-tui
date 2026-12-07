use crate::editor::Editor;
use ratatui::style::Color;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::mpsc::SyncSender,
};
use time::{OffsetDateTime, UtcOffset};

pub const GREEN: Color = Color::Rgb(0, 204, 0);
pub const CYAN: Color = Color::Rgb(0, 204, 204);
pub const YELLOW: Color = Color::Rgb(204, 204, 0);
pub const RED: Color = Color::Rgb(204, 0, 0);
pub const WHITE: Color = Color::Rgb(204, 204, 204);
pub const GRAY: Color = Color::Rgb(136, 136, 136);
pub const DIM: Color = Color::Rgb(85, 85, 85);
const THOUGHT: Color = Color::Rgb(138, 122, 168);

pub fn string<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn stamp() -> String {
    let now = OffsetDateTime::now_utc();
    let t = now.to_offset(UtcOffset::local_offset_at(now).unwrap_or(UtcOffset::UTC));
    format!("{:02}:{:02}", t.hour(), t.minute())
}

#[derive(Default)]
pub struct Row {
    pub text: String,
    pub color: Color,
    pub undone: bool,
    record: Option<(u64, String)>,
    transient: bool,
    exposed_by_undo: bool,
}

#[derive(Default)]
pub struct Chat {
    pub rows: Vec<Row>,
    pub editor: Editor,
    pub session: String,
    pub phase: String,
    pub endpoint: String,
    pub socket: Option<SyncSender<Value>>,
    pub ready: bool,
    pub quitting: bool,
    pub verbose: bool,
    pub resized: bool,
    pub narrow_viewport: bool,
    pub interrupting: bool,
    background: bool,
    unseen: Vec<Row>,
    pub scroll: Option<usize>,
    pub usage: Value,
    pub context: u64,
    pub budget: u64,
    pub chunks: usize,
    pub stream_tokens: usize,
    pub tool: String,
    agent: String,
    branch: String,
    stream: Option<(usize, String, String)>,
    hidden_stream: bool,
    confirm: bool,
    commands: HashMap<String, String>,
    serial: u64,
    echoes: VecDeque<(String, String)>,
    last_index: Option<u64>,
    answers: Vec<String>,
}
impl Chat {
    pub fn new(endpoint: String) -> Self {
        Self {
            endpoint,
            phase: "connecting".into(),
            ..Self::default()
        }
    }
    pub fn line(&mut self, text: impl Into<String>, color: Color) {
        self.rows.push(Row {
            text: text.into(),
            color,
            ..Row::default()
        });
    }
    pub fn background_turn(&mut self) {
        if self.phase == "thinking" && !self.background {
            self.background = true;
            self.phase = "background".into();
            self.line(
                "  (researcher moved to background — result will appear when done)",
                CYAN,
            );
        } else {
            self.line("  (nothing to background)", DIM);
        }
    }
    pub fn prune(&mut self) {
        const LIMIT: usize = 2000;
        let drop = self.rows.len().saturating_sub(LIMIT);
        if drop > 0 {
            self.rows.drain(..drop);
            self.scroll = self.scroll.map(|n| n.saturating_sub(drop));
            self.stream = self
                .stream
                .take()
                .and_then(|(i, k, s)| i.checked_sub(drop).map(|i| (i, k, s)));
        }
        self.unseen.drain(..self.unseen.len().saturating_sub(LIMIT));
    }
    pub fn send(&self, frame: Value) -> bool {
        self.ready
            && self
                .socket
                .as_ref()
                .is_some_and(|s| s.try_send(frame).is_ok())
    }
    pub fn submit(&mut self) {
        let raw = self.editor.text.trim().to_owned();
        let content = self.editor.expanded();
        if self.confirm {
            let (action, keep) = match raw.to_lowercase().as_str() {
                "y" | "yes" | "q" | "quit" | "/q" | "/quit" => ("kill-children", false),
                "d" | "detach" => ("detach", false),
                "" | "n" | "no" | "cancel" => ("cancel", false),
                _ => ("cancel", true),
            };
            if !self.send(json!({"type":"quit-confirm","action":action})) {
                return;
            }
            self.confirm = false;
            self.quitting = action != "cancel";
            if !keep {
                self.editor = Editor::default();
            }
            self.line(match action {
                "kill-children" => "  (stopping children and exiting...)",
                "detach" => "  (detaching — children stay running; next parent will adopt them)",
                _ if keep => "  (quit cancelled — your message was restored to the input; press Enter to send)",
                _ => "  (quit cancelled)",
            }, if action == "detach" { CYAN } else { GRAY });
            return;
        }
        if raw.is_empty() {
            self.editor = Editor::default();
            return;
        }
        let command = content.starts_with('/');
        self.serial += 1;
        let id = self.serial.to_string();
        let frame = if command {
            json!({"type":"command","command":content,"corrId":id})
        } else {
            json!({"type":"user-message","content":content})
        };
        if !self.send(frame) {
            self.line("Input kept in composer. Waiting for connection.", RED);
            return;
        }
        self.editor = Editor::default();
        if command {
            self.commands.insert(id, content);
        } else {
            self.echoes
                .push_back((content, format!("{} You: {raw}", stamp())));
            if self.phase == "idle" {
                self.phase = "thinking".into();
            }
        }
    }

    pub fn disconnected(&mut self, why: &str) {
        if self.phase != "disconnected" {
            self.line(format!("Disconnected: {why}"), RED);
        }
        self.socket = None;
        self.phase = "disconnected".into();
        self.ready = false;
        self.confirm = false;
        self.commands.clear();
        self.answers.clear();
        self.echoes.clear();
    }

    fn append(&mut self, entry: &Value, history: bool) {
        let index = entry["index"].as_u64().unwrap_or(0);
        if self.last_index.is_some_and(|last| index <= last) {
            return;
        }
        self.last_index = Some(index);
        let role = string(entry, "participant");
        let speaker = string(entry, "speaker");
        let echo = if role == "user" && speaker == "you" && !history {
            self.echoes
                .iter()
                .position(|(text, _)| text == string(entry, "text"))
                .and_then(|i| self.echoes.remove(i))
                .map(|(_, s)| s)
        } else {
            None
        };
        if role == "assistant" {
            self.stream = None;
            self.rows.retain(|r| !r.transient);
            if std::mem::take(&mut self.hidden_stream) {
                return;
            }
        }
        let begin = self.rows.len();
        let mut tools = Vec::new();
        for block in list(&entry["blocks"]) {
            let s = string(block, "text");
            match string(block, "kind") {
                "text" if !s.trim().is_empty() => {
                    if role == "user" {
                        let (label, color) = match speaker {
                            "you" => ("You", GREEN),
                            "" => ("user", CYAN),
                            host if host.starts_with("host") => (host, DIM),
                            other => (other, CYAN),
                        };
                        self.line(
                            echo.clone().unwrap_or_else(|| format!("{label}: {s}")),
                            color,
                        );
                    } else {
                        self.line(s, WHITE);
                    }
                }
                "thinking" if !s.trim().is_empty() => {
                    let short = s.split_whitespace().collect::<Vec<_>>().join(" ");
                    let line = if !history && !self.verbose {
                        format!("(thought, ~{} tok)", s.encode_utf16().count().div_ceil(4))
                    } else if history && short.chars().count() > 120 {
                        format!("{}…", short.chars().take(117).collect::<String>())
                    } else {
                        short
                    };
                    self.line(format!("💭 {line}"), THOUGHT);
                }
                "tool_use" => tools.push(string(block, "name")),
                _ => {}
            }
        }
        if !tools.is_empty() {
            let prefix = if !history && self.phase == "tools" {
                format!("{} ", stamp())
            } else {
                String::new()
            };
            self.line(format!("{prefix}[tools] {}", tools.join(", ")), YELLOW);
        }
        let unseen = !history
            && (speaker.starts_with("host")
                || role == "system"
                || (string(entry, "text").starts_with("[Topic Transition]")
                    && self
                        .commands
                        .values()
                        .any(|cmd| cmd.split_whitespace().next() == Some("/newtopic")))
                || (role == "assistant"
                    && !tools.is_empty()
                    && (self.phase == "command"
                        || self
                            .commands
                            .values()
                            .any(|cmd| cmd.starts_with("/puppet ")))));
        for row in &mut self.rows[begin..] {
            row.undone = entry["undone"] == true;
            row.record = Some((index, string(entry, "id").into()));
        }
        if unseen {
            self.unseen.extend(self.rows.drain(begin..));
        }
    }

    pub fn frame(&mut self, f: Value) {
        match string(&f, "type") {
            "welcome" => {
                let switching = self.ready && self.session != string(&f["session"], "id");
                let refresh = self.ready;
                self.ready = true;
                self.background = false;
                self.rows.clear();
                self.narrow_viewport = false;
                self.unseen.clear();
                self.last_index = None;
                self.stream = None;
                self.hidden_stream = false;
                self.scroll = refresh.then_some(0);
                self.agent = string(&f["agents"][0], "name").into();
                self.session = string(&f["session"], "id").into();
                self.branch = string(&f["branch"], "id").into();
                self.phase = match string(&f["agentPhases"][&self.agent], "phase") {
                    "streaming" | "sending" => "thinking",
                    "executing" | "invoking" => "tools",
                    _ => "idle",
                }
                .into();
                self.usage = f["usage"].clone();
                if !refresh {
                    self.line(
                        format!("{}. Type /help for commands.", string(&f["recipe"], "name")),
                        GRAY,
                    );
                    self.line(format!("Session: {}", string(&f["session"], "name")), DIM);
                    self.line(
                        format!("Attached: {} · {}", self.endpoint, self.session),
                        DIM,
                    );
                }
                let all = list(&f["messages"]);
                let total = f["history"]["totalCount"]
                    .as_u64()
                    .unwrap_or(all.len() as u64);
                let shown = &all[all.len().saturating_sub(50)..];
                if total > 0 {
                    let count = if (shown.len() as u64) < total {
                        format!(
                            "last {} of {total} messages — full history in the web UI",
                            shown.len()
                        )
                    } else {
                        format!("{total} messages")
                    };
                    self.line(format!("── session history ({count}) ──"), DIM);
                    for entry in shown {
                        self.append(entry, true);
                    }
                    self.line("── end history ──", DIM);
                }
                for answer in std::mem::take(&mut self.answers) {
                    self.line(answer, GRAY);
                }
                if switching {
                    self.usage = Value::Null;
                    self.context = 0;
                    self.line(format!("Session: {}", string(&f["session"], "name")), GRAY);
                }
                self.send(json!({"type":"request-settings","agent":self.agent}));
            }
            "message-appended" => self.append(&f["entry"], false),
            "trace" if f["event"]["agentName"] == self.agent => self.trace(&f["event"]),
            "usage" => self.usage = f["usage"].clone(),
            "settings" | "settings-state" => {
                if let Some(n) = f
                    .pointer("/settings/contextBudgetTokens")
                    .and_then(Value::as_u64)
                {
                    self.budget = n;
                }
            }
            "undone-marks" => {
                let undone: HashSet<_> = list(&f["undone"])
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                let mut hidden = Vec::new();
                for mut row in self.unseen.drain(..) {
                    if row
                        .record
                        .as_ref()
                        .is_some_and(|(_, id)| undone.contains(id.as_str()))
                    {
                        row.exposed_by_undo = true;
                        self.rows.push(row);
                    } else {
                        hidden.push(row);
                    }
                }
                self.unseen = hidden;
                let mut keep = Vec::new();
                for row in self.rows.drain(..) {
                    if row.exposed_by_undo
                        && row
                            .record
                            .as_ref()
                            .is_some_and(|(_, id)| !undone.contains(id.as_str()))
                    {
                        self.unseen.push(row);
                    } else {
                        keep.push(row);
                    }
                }
                self.rows = keep;
                for row in &mut self.rows {
                    if let Some((idx, id)) = &row.record
                        && *idx >= f["fromIndex"].as_u64().unwrap_or(0)
                    {
                        row.undone = undone.contains(id.as_str());
                    }
                }
            }
            "command-result" => {
                if self.interrupting
                    && f["corrId"].is_null()
                    && f["lines"][0]["text"] == "interrupted"
                {
                    self.interrupting = false;
                    return;
                }
                let id = string(&f, "corrId");
                let cmd = self.commands.get(id).map(String::as_str).unwrap_or("");
                let clear = cmd == "/clear" || cmd.starts_with("/clear ");
                if f["pending"] != true {
                    self.commands.remove(id);
                }
                if f["quit"] == true {
                    self.quitting = true;
                    return;
                }
                if clear {
                    self.hidden_stream = self.stream.take().is_some();
                    self.rows.clear();
                    self.narrow_viewport = false;
                    self.scroll = None;
                } else {
                    for l in list(&f["lines"]) {
                        let text = string(l, "text");
                        if f["branchChanged"] == true {
                            self.answers.push(text.into());
                        }
                        self.line(text, GRAY);
                    }
                }
                if f["pending"] == true && self.phase == "idle" {
                    self.phase = "command".into();
                } else if self.phase == "command" {
                    self.phase = "idle".into();
                }
            }
            "quit-confirm-required" => {
                self.quitting = false;
                self.confirm = true;
                let names: Vec<_> = list(&f["children"])
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                let n = names.len();
                self.line(
                    format!(
                        "  {n} {} still running: {}",
                        if n == 1 { "child" } else { "children" },
                        names.join(", ")
                    ),
                    YELLOW,
                );
                self.line("  Stop them before exit? [y/N/d]  — y=kill gracefully, d=detach and leave running, anything else cancels",YELLOW);
            }
            "error" => {
                self.commands.remove(string(&f, "corrId"));
                self.line(string(&f, "message"), RED);
            }
            _ => {}
        }
    }

    fn trace(&mut self, e: &Value) {
        match string(e, "type") {
            "inference:started" => {
                self.phase = "thinking".into();
                self.chunks = 0;
                self.stream_tokens = 0;
                self.tool.clear();
                self.stream = None;
                self.rows.retain(|r| !r.transient);
                self.hidden_stream = false;
            }
            "inference:tokens" if !self.hidden_stream && !self.background => {
                let content = string(e, "content");
                let kind = string(e, "blockType");
                if self.stream.as_ref().is_none_or(|(_, k, _)| k != kind) {
                    self.line("", if kind == "thinking" { THOUGHT } else { WHITE });
                    let i = self.rows.len() - 1;
                    self.rows[i].transient = true;
                    self.stream = Some((i, kind.into(), String::new()));
                }
                let (i, _, text) = self.stream.as_mut().unwrap();
                text.push_str(content);
                self.rows[*i].text = match kind {
                    "thinking" if !self.verbose => format!(
                        "💭 thinking… ~{} tok",
                        text.encode_utf16().count().div_ceil(4)
                    ),
                    "thinking" => format!("💭 {text}"),
                    _ => text.clone(),
                };
                self.phase = "thinking".into();
                self.chunks += 1;
                self.stream_tokens += content.encode_utf16().count().div_ceil(4);
            }
            "inference:usage" => {
                let u = &e["tokenUsage"];
                if let Some(input) = u["input"].as_u64() {
                    self.context = input
                        + u["cacheRead"].as_u64().unwrap_or(0)
                        + u["cacheWrite"].as_u64().unwrap_or(0);
                }
            }
            "inference:tool_calls_yielded" => {
                self.tool = list(&e["calls"])
                    .iter()
                    .map(|v| string(v, "name"))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.phase = "tools".into();
            }
            "inference:stream_resumed" => {
                self.tool.clear();
                self.phase = "thinking".into();
                self.stream = None;
            }
            "tool:started" => {
                self.tool = string(e, "tool").into();
                if self.tool == "files:write"
                    && let Some(path) = e["input"]["filePath"].as_str()
                {
                    self.line(format!("  write {path}"), DIM);
                }
            }
            "tool:completed" => {
                let ms = e["durationMs"].as_f64();
                if self.verbose || ms.is_some_and(|n| n >= 2000.) {
                    let elapsed = ms
                        .map(|n| format!(" ({:.1}s)", n / 1000.))
                        .unwrap_or_default();
                    self.line(format!("  ✓ {}{elapsed}", string(e, "tool")), DIM);
                }
            }
            "tool:failed" => self.line(
                format!(
                    "{} [tool error] {}: {}",
                    stamp(),
                    string(e, "tool"),
                    string(e, "error")
                ),
                RED,
            ),
            "inference:completed"
            | "inference:turn_ended"
            | "inference:aborted"
            | "inference:failed"
            | "inference:exhausted" => {
                self.stream = None;
                self.background = false;
                self.tool.clear();
                self.hidden_stream = false;
                let failure = matches!(
                    string(e, "type"),
                    "inference:failed" | "inference:exhausted"
                );
                self.phase = if failure { "error" } else { "idle" }.into();
                if failure {
                    self.line(format!("{} Error: {}", stamp(), string(e, "error")), RED);
                }
                if e["type"] == "inference:aborted" {
                    let reason = string(e, "reason");
                    let reason = if reason.is_empty() {
                        String::new()
                    } else {
                        format!(": {reason}")
                    };
                    self.line(format!("{} (turn aborted{reason})", stamp()), YELLOW);
                    for row in &mut self.rows {
                        row.transient = false;
                    }
                }
            }
            _ => {}
        }
    }
}
