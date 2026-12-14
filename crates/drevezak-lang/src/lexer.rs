//! Splits a source into declarations, and declarations into tokens.
//!
//! A line starting at column 0 starts a declaration; an indented line continues the current
//! one. `#` starts a comment; `##` at column 0 is a doc comment for the next declaration. So a
//! broken declaration never spills into the next one.

use crate::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Num(f64),
    /// A string literal's raw content, between the quotes: escapes and `{…}` are left to the
    /// parser, which needs their positions.
    Str(String),
    Sym(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

/// A declaration's tokens, with its doc comment.
#[derive(Debug)]
pub struct RawDecl {
    pub doc: String,
    pub tokens: Vec<Token>,
}

const SYMBOLS_2: [&str; 8] = ["..", "**", "==", "!=", "<=", ">=", "->", "=>"];
const SYMBOLS_1: [&str; 16] = ["+", "-", "*", "/", "(", ")", "[", "]", "{", "}", ",", ".", "=", "<", ">", ":"];

/// Splits `src` into declarations. Problems (stray characters, unclosed strings, indented
/// lines before any declaration) go to `diags`.
pub fn split(src: &str, diags: &mut Vec<Diagnostic>) -> Vec<RawDecl> {
    let mut out: Vec<RawDecl> = Vec::new();
    let mut doc: Vec<&str> = Vec::new();
    let mut open = false;
    let mut start = 0;
    for line in src.split_inclusive('\n') {
        let offset = start;
        start += line.len();
        let text = line.trim_end_matches(['\n', '\r']);
        if text.trim().is_empty() {
            continue;
        }
        if let Some(d) = text.strip_prefix("##") {
            doc.push(d.strip_prefix(' ').unwrap_or(d));
            continue;
        }
        if text.starts_with('#') {
            continue;
        }
        if text.starts_with([' ', '\t']) {
            if open {
                let more = tokens(text, offset, diags);
                out.last_mut().expect("an open declaration exists").tokens.extend(more);
            } else {
                let at = offset + (text.len() - text.trim_start().len());
                diags.push(Diagnostic::error(
                    Span::new(at, offset + text.len()),
                    "Indented line outside any declaration: start it at column 0",
                ));
            }
            continue;
        }
        out.push(RawDecl { doc: doc.join("\n"), tokens: tokens(text, offset, diags) });
        doc.clear();
        open = true;
    }
    out.retain(|d| !d.tokens.is_empty());
    out
}

/// Returns the tokens of `text`, a fragment of the source starting at byte `offset`.
pub fn tokens(text: &str, offset: usize, diags: &mut Vec<Diagnostic>) -> Vec<Token> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let at = i;
        if c == b' ' || c == b'\t' || c == b'\r' {
            i += 1;
            continue;
        }
        if c == b'#' {
            break;
        }
        let tok = if c == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            if i >= b.len() {
                diags.push(Diagnostic::error(
                    Span::new(offset + at, offset + b.len()),
                    "Unclosed string: add the closing \"",
                ));
                out.push(Token {
                    tok: Tok::Str(text[at + 1..].to_owned()),
                    span: Span::new(offset + at, offset + b.len()),
                });
                break;
            }
            i += 1;
            Tok::Str(text[at + 1..i - 1].to_owned())
        } else if c.is_ascii_digit() {
            let digits = |i: &mut usize| {
                while *i < b.len() && b[*i].is_ascii_digit() {
                    *i += 1;
                }
            };
            digits(&mut i);
            if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
                i += 1;
                digits(&mut i);
            }
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                let sign = usize::from(i + 1 < b.len() && (b[i + 1] == b'+' || b[i + 1] == b'-'));
                if i + 1 + sign < b.len() && b[i + 1 + sign].is_ascii_digit() {
                    i += 1 + sign;
                    digits(&mut i);
                }
            }
            Tok::Num(text[at..i].parse().expect("digits parse as a number"))
        } else if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            Tok::Ident(text[at..i].to_owned())
        } else if c == b'%' {
            i += 1;
            Tok::Ident("%".to_owned())
        } else if let Some(s) = SYMBOLS_2.iter().find(|s| text[i..].starts_with(**s)) {
            i += 2;
            Tok::Sym(s)
        } else if let Some(s) = SYMBOLS_1.iter().find(|s| text[i..].starts_with(**s)) {
            i += 1;
            Tok::Sym(s)
        } else {
            let ch = text[i..].chars().next().expect("i is on a char boundary");
            i += ch.len_utf8();
            diags.push(Diagnostic::error(Span::new(offset + at, offset + i), format!("Unexpected character `{ch}`")));
            continue;
        };
        out.push(Token { tok, span: Span::new(offset + at, offset + i) });
    }
    out
}
