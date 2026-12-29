//! Lexical inventory for comparing the Rust frontend with the Niron scanner.
use super::lexer::{Kind, lex};
use crate::diagnostic::Diagnostic;
use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
enum Category {
    Word = 1,
    Integer = 2,
    Float = 3,
    Text = 4,
    Operator = 5,
    Assign = 6,
    Punctuation = 7,
}

#[derive(Serialize)]
pub struct TokenRange {
    kind: Category,
    start: usize,
    end: usize,
}

pub fn tokens(source: &str) -> Result<Vec<TokenRange>, Diagnostic> {
    let code = source.strip_prefix('\u{feff}').unwrap_or(source);
    let lines = lex(0, code)?;
    let mut lines = lines.iter().peekable();
    let mut base = source.len() - code.len();
    let mut ranges = Vec::new();
    for (number, raw) in code.split_inclusive('\n').enumerate() {
        if let Some(line) = lines.next_if(|line| line.end.line == number + 1) {
            let offsets: Vec<_> = raw
                .char_indices()
                .map(|(index, _)| base + index)
                .chain([base + raw.len()])
                .collect();
            for token in &line.tokens {
                let kind = match token.kind {
                    Kind::Word(_) => Category::Word,
                    Kind::Number(_) => Category::Integer,
                    Kind::Float(_) => Category::Float,
                    Kind::Text(_) => Category::Text,
                    Kind::Op(_) => Category::Operator,
                    Kind::Assign => Category::Assign,
                    Kind::Open | Kind::Close | Kind::Comma | Kind::Dot => Category::Punctuation,
                };
                ranges.push(TokenRange {
                    kind,
                    start: offsets[token.span.column - 1],
                    end: offsets[token.span.end_column - 1],
                });
            }
        }
        base += raw.len();
    }
    Ok(ranges)
}

// Preserve every byte, including comments, BOM and CRLF. Each token begins
// with its own rank, so adjacent tokens of the same kind remain distinct.
pub fn nice_records(source: &str, ranges: &[TokenRange]) -> Vec<u8> {
    let mut records = Vec::with_capacity(source.len() * 2);
    for byte in source.bytes() {
        records.extend([byte, 0]);
    }
    for token in ranges {
        records[2 * token.start + 1] = token.kind as u8;
        for offset in token.start + 1..token.end {
            records[2 * offset + 1] = 8;
        }
    }
    records
}
