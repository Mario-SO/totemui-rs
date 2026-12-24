//! Colors for Rust source, in the faces of the theme.

use totemui::Tone;

const KEYWORDS: [&str; 33] = [
    "as", "async", "await", "break", "const", "continue", "crate", "else", "enum", "false", "fn",
    "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "self", "static", "struct", "super", "true", "type", "use", "where", "while",
];

/// Split source into its lines, and each line into stretches of one tone.
pub fn highlight(source: &str) -> Vec<Vec<(String, Tone)>> {
    let mut lines = vec![Vec::new()];
    let mut rest = source;
    while !rest.is_empty() {
        let (length, tone) = token(rest);
        // A token may hold several lines, as a long string does.
        for (index, part) in rest[..length].split('\n').enumerate() {
            if index > 0 {
                lines.push(Vec::new());
            }
            if part.is_empty() {
                continue;
            }
            let line: &mut Vec<(String, Tone)> = lines.last_mut().expect("there is a first line");
            match line.last_mut() {
                Some((text, last)) if *last == tone => text.push_str(part),
                _ => line.push((part.to_string(), tone)),
            }
        }
        rest = &rest[length..];
    }
    lines
}

/// The length of the token that `source` starts with, and its tone.
fn token(source: &str) -> (usize, Tone) {
    let first = source.chars().next().unwrap_or_default();
    let while_in = |test: fn(char) -> bool| source.find(|c| !test(c)).unwrap_or(source.len());
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    if source.starts_with("//") {
        (source.find('\n').unwrap_or(source.len()), Tone::Muted)
    } else if first == '"' {
        (quoted(source, '"'), Tone::Green)
    } else if first == '\'' {
        // A character closes its quote at once. Otherwise this is a lifetime.
        let length = quoted(source, '\'');
        let letters = source[1..length].trim_end_matches('\'').chars().count();
        if source[1..].starts_with('\\') || letters == 1 {
            (length, Tone::Green)
        } else {
            (1, Tone::Muted)
        }
    } else if first.is_ascii_digit() {
        let mut length = while_in(is_word);
        // A dot belongs to a number only if more digits follow, as they do not in `0..4`.
        let tail = &source[length..];
        if tail.starts_with('.') && tail[1..].starts_with(|c: char| c.is_ascii_digit()) {
            length += 1 + tail[1..].find(|c| !is_word(c)).unwrap_or(tail.len() - 1);
        }
        (length, Tone::Red)
    } else if is_word(first) {
        let length = while_in(is_word);
        let tone = if KEYWORDS.contains(&&source[..length]) {
            Tone::Pink
        } else if first.is_uppercase() {
            Tone::Blue
        } else {
            Tone::Paper
        };
        (length, tone)
    } else if first.is_whitespace() {
        (while_in(char::is_whitespace), Tone::Paper)
    } else {
        (first.len_utf8(), Tone::Muted)
    }
}

/// The length of the quoted text that `source` starts with, up to and including the quote that ends it.
fn quoted(source: &str, quote: char) -> usize {
    let mut escaped = false;
    for (at, letter) in source.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if letter == '\\' {
            escaped = true;
        } else if letter == quote {
            return at + 1;
        }
    }
    source.len()
}
