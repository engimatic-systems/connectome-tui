use regex::Regex;
use std::sync::LazyLock;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub struct Editor {
    pub text: String,
    pub cursor: usize,
    pastes: Vec<String>,
}

impl Editor {
    pub fn insert(&mut self, s: &str) {
        self.text.insert_str(self.cursor, s);
        self.cursor += s.len();
    }
    pub fn left(&mut self) {
        self.cursor = self.text[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i);
    }
    pub fn right(&mut self) {
        self.cursor += self.text[self.cursor..]
            .graphemes(true)
            .next()
            .map_or(0, str::len);
    }
    pub fn home(&mut self) {
        self.cursor = self.text[..self.cursor].rfind('\n').map_or(0, |i| i + 1);
    }
    pub fn end(&mut self) {
        self.cursor += self.text[self.cursor..]
            .find('\n')
            .unwrap_or(self.text.len() - self.cursor);
    }
    pub fn vertical(&mut self, down: bool) {
        let start = self.text[..self.cursor].rfind('\n').map_or(0, |i| i + 1);
        let column = self.text[start..self.cursor].graphemes(true).count();
        let next = if down {
            self.text[self.cursor..]
                .find('\n')
                .map(|i| self.cursor + i + 1)
        } else {
            start
                .checked_sub(1)
                .map(|end| self.text[..end].rfind('\n').map_or(0, |i| i + 1))
        };
        if let Some(i) = next {
            self.cursor = i + self.text[i..]
                .split('\n')
                .next()
                .unwrap_or("")
                .graphemes(true)
                .take(column)
                .map(str::len)
                .sum::<usize>();
        }
    }
    pub fn backspace(&mut self) {
        let end = self.cursor;
        self.left();
        self.text.drain(self.cursor..end);
    }
    pub fn delete(&mut self) {
        let start = self.cursor;
        self.right();
        self.text.drain(start..self.cursor);
        self.cursor = start;
    }
    pub fn paste(&mut self, s: &str) {
        static ANSI: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\))").unwrap()
        });
        let s = ANSI.replace_all(s, "");
        let len = s.encode_utf16().count();
        if len <= 200 && !s.contains(['\r', '\n']) {
            self.insert(&s);
            return;
        }
        let head: String = s
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(30)
            .collect();
        let lines = s.split('\n').count();
        let suffix = if lines > 1 {
            format!(", {lines}L")
        } else {
            String::new()
        };
        self.pastes.push(s.into_owned());
        self.insert(&format!(
            "[paste #{}: \"{}…\" {len}ch{suffix}]",
            self.pastes.len(),
            head.replace(['[', ']'], "·")
        ));
    }
    pub fn expanded(&self) -> String {
        static TOKEN: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\[paste #(\d+):[^\]]*\]").unwrap());
        TOKEN
            .replace_all(self.text.trim(), |m: &regex::Captures| {
                m[1].parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|i| self.pastes.get(i))
                    .cloned()
                    .unwrap_or_else(|| m[0].to_owned())
            })
            .into_owned()
    }
}
