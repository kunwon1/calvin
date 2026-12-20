// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Telling Rust code apart from its comments and strings.

/// Replaces comments, strings and characters in Rust source with spaces.
///
/// Line breaks stay, so line numbers still match. This knows enough of the
/// language for the project's own checks; it is not a parser.
pub fn code_only(source: &str) -> String {
    let mut code = String::with_capacity(source.len());
    let mut rest = source;
    let mut previous = ' ';
    while let Some(next) = rest.chars().next() {
        let after_name = previous.is_alphanumeric() || previous == '_';
        let skipped = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            block_comment(rest)
        } else if next == '"' {
            quoted(rest, '"')
        } else if next == 'r' && !after_name {
            raw_string(rest)
        } else if next == '\'' {
            character(rest)
        } else {
            0
        };
        let (blank, remaining) = rest.split_at_checked(skipped).unwrap_or((rest, ""));
        if blank.is_empty() {
            code.push(next);
            previous = next;
            rest = rest.strip_prefix(next).unwrap_or("");
        } else {
            code.extend(blank.chars().map(|c| if c == '\n' { c } else { ' ' }));
            previous = ' ';
            rest = remaining;
        }
    }
    code
}

/// The length of the block comment `text` starts with. They can be nested.
fn block_comment(text: &str) -> usize {
    let mut depth = 0_u32;
    let mut at = 0;
    while let Some(rest) = text.get(at..).filter(|rest| !rest.is_empty()) {
        if rest.starts_with("/*") {
            depth += 1;
            at += 2;
        } else if rest.starts_with("*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    text.len()
}

/// The length of the quoted text `text` starts with, with its quotes.
fn quoted(text: &str, quote: char) -> usize {
    let mut escaped = false;
    for (index, character) in text.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == quote {
            return index + 1;
        }
    }
    text.len()
}

/// The length of the raw string `text` starts with, or 0 if it is not one.
fn raw_string(text: &str) -> usize {
    let after_r = text.get(1..).unwrap_or("");
    let body = after_r.trim_start_matches('#');
    let hashes = after_r.len() - body.len();
    if !body.starts_with('"') {
        return 0;
    }
    let end = format!("\"{}", "#".repeat(hashes));
    let start = 1 + hashes + 1;
    text.get(start..)
        .and_then(|inner| inner.find(&end))
        .map_or(text.len(), |length| start + length + end.len())
}

/// The length of the character `text` starts with, or 0 if it is a lifetime.
fn character(text: &str) -> usize {
    let mut characters = text.chars().skip(1);
    match (characters.next(), characters.next()) {
        (Some('\\'), _) | (Some(_), Some('\'')) => quoted(text, '\''),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_code_is_left() {
        for (source, code) in [
            ("a // b\nc", "a     \nc"),
            ("a /* b /* c */ d */ e", "a                   e"),
            ("f(\"x \\\" y\") g", "f(        ) g"),
            ("r\"b\" r#\"c\"d\"# e", "              e"),
            ("'x' '\\'' '\"' z", "             z"),
            ("&'a str", "&'a str"),
            ("for r in var\"q\"", "for r in var   "),
            ("/* open", "       "),
            ("\"open", "     "),
            ("r\"open", "      "),
        ] {
            let found = code_only(source);
            assert_eq!(found.trim_end(), code.trim_end(), "{source}");
            assert_eq!(found.len(), source.len());
        }
    }
}
