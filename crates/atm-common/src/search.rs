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

impl std::hash::Hash for SearchText {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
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

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SearchExpression {
    Phrase(Phrase),
    And(Box<SearchExpression>, Box<SearchExpression>),
    Or(Box<SearchExpression>, Box<SearchExpression>),
    Not(Box<SearchExpression>, Box<SearchExpression>),
}

impl SearchExpression {
    fn matches(&self, entries: &[Vec<String>]) -> bool {
        match self {
            Self::Phrase(phrase) => entries.iter().any(|words| phrase.is_in(words)),
            Self::And(a, b) => a.matches(entries) && b.matches(entries),
            Self::Or(a, b) => a.matches(entries) || b.matches(entries),
            Self::Not(a, b) => a.matches(entries) && !b.matches(entries),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Phrase {
    words: Vec<String>,
    prefix: bool,
}

impl Phrase {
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

#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Word(String),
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

fn in_bare_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || !c.is_ascii()
}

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
