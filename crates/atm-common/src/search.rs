//! A search's text (ATM-1166): an FTS5 query, the one syntax atm takes on every store. Words are all required, and
//! `OR`, `NOT`, `AND`, `( … )`, `"a phrase"` and `prefix*` work, as in SQLite's FTS5, which the sidedb store answers
//! it with. It is checked here, so both stores refuse the same texts, and matched here, against a task's searched
//! fields ([`SEARCHED_FIELDS`]), for a store with no index of its own: each field alone, as sidedb's index keeps a row
//! per field, so a task is found when one of its fields matches the whole search.
//!
//! A text is split into words as FTS5's default tokenizer splits it: runs of letters and digits, in any case. FTS5
//! also drops accents (`café` finds `cafe`); the match here doesn't, so only the sidedb store does that.

use crate::{Error, Result, Task};

/// The fields of a task a search finds words in, on every store: its name and its description.
pub const SEARCHED_FIELDS: [&str; 2] = ["name", "description"];

/// A task's list of texts a search finds words in, its entries one text (ATM-1229): its labels.
pub const SEARCHED_LIST: &str = "labels";

/// A task's list of maps a search finds words in, under one key of each (ATM-1229): its notes' texts, never their
/// authors or kinds.
pub const SEARCHED_ENTRIES: (&str, &str) = ("notes", "text");

/// What a search is asked for, checked: refused when it isn't one FTS5 can read, or has no word to find.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchText {
    text: String,
    expression: SearchExpression,
}

impl SearchText {
    /// `text` as a search.
    ///
    /// # Errors
    /// `Invalid` for a text with no word, an unclosed quote or parenthesis, an operator with nothing on one side, or a
    /// character that is only search syntax in quotes (`-`, `:`, `.`, …), saying which.
    pub fn parse(text: &str) -> Result<Self> {
        let pieces = pieces(text)?;
        if pieces.is_empty() {
            return Err(Error::Invalid("a search needs a word to find".into()));
        }
        let mut parser = Parser { pieces, at: 0 };
        let expression = parser.any_of()?;
        if let Some(piece) = parser.peek() {
            return Err(Error::Invalid(format!(
                "the search {text:?} has {} where an operator or a word goes",
                piece.shown()
            )));
        }
        Ok(Self {
            text: text.to_string(),
            expression,
        })
    }

    /// The text as given: what an FTS5 index is asked.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether one of `fields`' texts matches it, the whole search within that one field, as an FTS5 index of a row
    /// per field answers it (the sidedb store's): `timeline NOT review` finds a task whose name says timeline and
    /// whose description says review.
    #[must_use]
    pub fn matches(&self, fields: &[&str]) -> bool {
        fields
            .iter()
            .any(|field| self.expression.matches(&[words(field)]))
    }

    /// Whether `task`'s searched fields match it ([`SEARCHED_FIELDS`], then its labels and its notes' texts, ATM-1229),
    /// each field alone, as sidedb's index answers it: a list (the labels, the notes) is one text whose entries can each
    /// have some of the words, a phrase within one entry; a note is found by its text, never its author or kind.
    #[must_use]
    pub fn finds(&self, task: &Task) -> bool {
        let one = |text: Option<&str>| vec![words(text.unwrap_or_default())];
        let fields = [
            one(task.name()),
            one(task.description()),
            task.labels().map(|l| words(l.as_str())).collect(),
            task.notes()
                .map(|n| words(n.text().unwrap_or_default()))
                .collect(),
        ];
        fields
            .iter()
            .any(|entries| self.expression.matches(entries))
    }
}

impl std::fmt::Display for SearchText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

/// The words of `text`, as FTS5's default tokenizer finds them: runs of letters and digits, in lowercase.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// A search read into what it asks: phrases joined by the operators, `NOT` binding tightest, then `AND`, then `OR`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SearchExpression {
    Phrase(Phrase),
    And(Box<SearchExpression>, Box<SearchExpression>),
    Or(Box<SearchExpression>, Box<SearchExpression>),
    /// The left without the right.
    Not(Box<SearchExpression>, Box<SearchExpression>),
}

impl SearchExpression {
    /// Whether a field of these `words` matches it.
    /// Whether a field of `entries` (each entry's words; a text is one entry) matches: a phrase within one entry, the
    /// operators over the whole field.
    fn matches(&self, entries: &[Vec<String>]) -> bool {
        match self {
            Self::Phrase(phrase) => entries.iter().any(|words| phrase.is_in(words)),
            Self::And(a, b) => a.matches(entries) && b.matches(entries),
            Self::Or(a, b) => a.matches(entries) || b.matches(entries),
            Self::Not(a, b) => a.matches(entries) && !b.matches(entries),
        }
    }
}

/// Words that follow each other, the last one a prefix when it ends in `*`. A bare word is a phrase of its words (a
/// word with `_` in it is two).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Phrase {
    words: Vec<String>,
    prefix: bool,
}

impl Phrase {
    /// Whether its words follow each other in `words`. One of no words (a phrase of punctuation) is in nothing.
    fn is_in(&self, words: &[String]) -> bool {
        let Some((last, first)) = self.words.split_last() else {
            return false;
        };
        words.windows(self.words.len()).any(|window| {
            let (end, start) = window.split_last().expect("a window of at least one word");
            start == first
                && if self.prefix {
                    end.starts_with(last.as_str())
                } else {
                    end == last
                }
        })
    }
}

/// A piece of a search's text.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    /// A bare word (or `AND`, `OR`, `NOT`, which are operators in capitals only).
    Word(String),
    /// A phrase in double quotes, `""` in it a quote.
    Quoted(String),
    Star,
    Open,
    Close,
}

impl Piece {
    fn shown(&self) -> String {
        match self {
            Self::Word(w) => format!("{w:?}"),
            Self::Quoted(q) => format!("\"{q}\""),
            Self::Star => "\"*\"".into(),
            Self::Open => "\"(\"".into(),
            Self::Close => "\")\"".into(),
        }
    }

    fn is_operator(&self, name: &str) -> bool {
        matches!(self, Self::Word(w) if w == name)
    }
}

/// Whether `c` can be in a bare word: FTS5's letters, digits, `_` and every character past ASCII.
fn in_bare_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || !c.is_ascii()
}

/// `text`'s pieces.
fn pieces(text: &str) -> Result<Vec<Piece>> {
    let mut pieces = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '*' => pieces.push(Piece::Star),
            '(' => pieces.push(Piece::Open),
            ')' => pieces.push(Piece::Close),
            '"' => {
                let mut quoted = String::new();
                loop {
                    match chars.next() {
                        Some('"') if chars.peek() == Some(&'"') => {
                            chars.next();
                            quoted.push('"');
                        }
                        Some('"') => break,
                        Some(c) => quoted.push(c),
                        None => {
                            return Err(Error::Invalid(format!(
                                "the search {text:?} opens a quote it doesn't close"
                            )));
                        }
                    }
                }
                pieces.push(Piece::Quoted(quoted));
            }
            c if in_bare_word(c) => {
                let mut word = c.to_string();
                while let Some(&next) = chars.peek().filter(|n| in_bare_word(**n)) {
                    word.push(next);
                    chars.next();
                }
                pieces.push(Piece::Word(word));
            }
            other => {
                return Err(Error::Invalid(format!(
                    "the search {text:?} has {other:?}, which is search syntax only in double quotes: \
                     \"{text}\" searches for it as a phrase"
                )));
            }
        }
    }
    Ok(pieces)
}

/// A search's pieces read in order, by FTS5's grammar: `any_of` is `OR`, `all_of` `AND` (or nothing between),
/// `without` `NOT`.
struct Parser {
    pieces: Vec<Piece>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Piece> {
        self.pieces.get(self.at)
    }

    fn next(&mut self) -> Option<Piece> {
        let piece = self.pieces.get(self.at).cloned();
        self.at += 1;
        piece
    }

    fn take_operator(&mut self, name: &str) -> bool {
        let found = self.peek().is_some_and(|p| p.is_operator(name));
        if found {
            self.at += 1;
        }
        found
    }

    fn any_of(&mut self) -> Result<SearchExpression> {
        let mut expression = self.all_of()?;
        while self.take_operator("OR") {
            expression = SearchExpression::Or(Box::new(expression), Box::new(self.all_of()?));
        }
        Ok(expression)
    }

    fn all_of(&mut self) -> Result<SearchExpression> {
        let mut expression = self.without()?;
        loop {
            let explicit = self.take_operator("AND");
            let next_starts_one = matches!(
                self.peek(),
                Some(Piece::Word(w)) if w != "OR" && w != "NOT" && w != "AND"
            ) || matches!(self.peek(), Some(Piece::Quoted(_) | Piece::Open));
            if !explicit && !next_starts_one {
                return Ok(expression);
            }
            expression = SearchExpression::And(Box::new(expression), Box::new(self.without()?));
        }
    }

    fn without(&mut self) -> Result<SearchExpression> {
        let mut expression = self.one()?;
        while self.take_operator("NOT") {
            expression = SearchExpression::Not(Box::new(expression), Box::new(self.one()?));
        }
        Ok(expression)
    }

    /// A phrase, or a search in parentheses.
    fn one(&mut self) -> Result<SearchExpression> {
        let text = match self.next() {
            Some(Piece::Open) => {
                let inner = self.any_of()?;
                return match self.next() {
                    Some(Piece::Close) => Ok(inner),
                    _ => Err(Error::Invalid(
                        "the search opens a parenthesis it doesn't close".into(),
                    )),
                };
            }
            Some(Piece::Word(w)) if w == "NEAR" && self.peek() == Some(&Piece::Open) => {
                return Err(Error::Invalid(
                    "the search's NEAR( … ) isn't one atm takes: search for the words, or a phrase"
                        .into(),
                ));
            }
            Some(Piece::Word(w)) if matches!(w.as_str(), "AND" | "OR" | "NOT") => {
                return Err(Error::Invalid(format!(
                    "the search's {w} has nothing before it: put it between two words, or in quotes to find it"
                )));
            }
            Some(Piece::Word(w) | Piece::Quoted(w)) => w,
            Some(other) => {
                return Err(Error::Invalid(format!(
                    "the search has {} where a word goes",
                    other.shown()
                )));
            }
            None => {
                return Err(Error::Invalid("the search ends where a word goes".into()));
            }
        };
        let prefix = self.peek() == Some(&Piece::Star);
        if prefix {
            self.at += 1;
        }
        Ok(SearchExpression::Phrase(Phrase {
            words: words(&text),
            prefix,
        }))
    }
}

#[cfg(test)]
mod tests;
