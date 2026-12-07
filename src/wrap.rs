use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

// OpenTUI 0.2.16 includes the delimiter at the end of a visual line.
// In particular ISO dates, JSON, and indentation wrap differently from
// whitespace-only wrapping. Never split a terminal grapheme.
pub fn rows(mut text: &str, columns: u16) -> Vec<&str> {
    let width = usize::from(columns.max(1));
    let mut rows = Vec::new();
    loop {
        let mut used = 0;
        let mut boundary = 0;
        let mut fit = 0;
        for (i, g) in text.grapheme_indices(true) {
            let next = used + g.width();
            if next > width && i != 0 {
                break;
            }
            used = next;
            fit = i + g.len();
            if g.chars().next().is_some_and(|c| {
                c.is_whitespace() || "-/\\.,;:!?()[]{}\u{200b}\u{ad}‐、。！？".contains(c)
            }) {
                boundary = fit;
            }
        }
        if fit == text.len() && (used < width || boundary == 0 || boundary == fit) {
            rows.push(text);
            break;
        }
        let cut = if boundary > 0 { boundary } else { fit };
        rows.push(&text[..cut]);
        text = &text[cut..];
    }
    rows
}
