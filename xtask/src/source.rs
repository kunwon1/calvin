// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding `unsafe` and exceptions to lints in Rust source.
//!
//! This looks at every token rather than at the parsed program, because code
//! inside a macro is nothing but tokens to a parser too.

use proc_macro2::{Delimiter, LexError, TokenStream, TokenTree};

/// The lines on which some source breaks a standard, in order.
///
/// # Errors
///
/// Fails if the text is not made of Rust tokens.
pub fn deviations(source: &str) -> Result<Vec<usize>, LexError> {
    let mut lines = Vec::new();
    look(source.parse()?, &mut lines);
    lines.sort_unstable();
    lines.dedup();
    Ok(lines)
}

/// Looks through some code and everything nested in it.
fn look(code: TokenStream, lines: &mut Vec<usize>) {
    // Whether the tokens just before were `#` or `#!`.
    let mut attribute = false;
    for token in code {
        attribute = match token {
            TokenTree::Punct(mark) => mark.as_char() == '#' || attribute && mark.as_char() == '!',
            TokenTree::Ident(word) => {
                if word == "unsafe" {
                    lines.push(word.span().start().line);
                }
                false
            }
            TokenTree::Group(group) => {
                if attribute && group.delimiter() == Delimiter::Bracket {
                    look_at_attributes(group.stream(), lines);
                }
                look(group.stream(), lines);
                false
            }
            TokenTree::Literal(_) => false,
        };
    }
}

/// Looks through a list of attributes with commas between them, such as
/// `cfg_attr` has after its condition.
fn look_at_attributes(list: TokenStream, lines: &mut Vec<usize>) {
    let list: Vec<TokenTree> = list.into_iter().collect();
    for attribute in list.split(is_comma) {
        let [TokenTree::Ident(name), TokenTree::Group(inside)] = attribute else {
            continue;
        };
        let inside = inside.stream();
        if name == "cfg_attr" {
            let mut rest = inside.into_iter();
            // The condition ends at the first comma.
            rest.by_ref().find(is_comma);
            look_at_attributes(rest.collect(), lines);
        } else if name == "allow"
            || name == "expect"
            || name == "coverage" && inside.to_string() == "off"
        {
            lines.push(name.span().start().line);
        }
    }
}

fn is_comma(token: &TokenTree) -> bool {
    matches!(token, TokenTree::Punct(mark) if mark.as_char() == ',')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_code_counts() {
        for source in [
            "// unsafe",
            "/* unsafe /* #[allow(a)] */ unsafe */",
            "/// Not unsafe.\nfn f() {}",
            "f(\"unsafe \\\" unsafe\");",
            "r#\"unsafe\" #[allow(a)]\"#",
            "let unsafely = '\"'; let a: &'static str;",
        ] {
            assert_eq!(deviations(source).unwrap(), [0; 0], "{source}");
        }
    }

    #[test]
    fn lines_are_those_of_the_deviation() {
        for (source, lines) in [
            (
                "\n\nunsafe { unsafe { f() } }\nunsafe fn g() {}",
                &[3, 4][..],
            ),
            ("/* a\nb */ unsafe {}", &[2]),
            ("#[cfg_attr(\n  test,\n  inline,\n  allow(a)\n)]", &[4]),
            ("macro_rules! m {\n  () => {\n    #[allow(a)]\n  }\n}", &[3]),
        ] {
            assert_eq!(deviations(source).unwrap(), lines, "{source}");
        }
    }

    #[test]
    fn text_that_is_not_rust_is_refused() {
        assert!(deviations("fn f() {").is_err());
    }
}
