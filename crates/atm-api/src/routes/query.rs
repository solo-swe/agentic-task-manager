//! A route's query: the [`QueryString`] the request came with, and the [`Query`] it is read as, the way Python's
//! `parse_qs` reads it (the Python atm's server, whose answers these keep).

/// A request's query string as it came, past the `?`, not yet decoded: read once, as a [`Query`], before any route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QueryString<'a>(pub &'a str);

impl QueryString<'_> {
    /// Its parameters, decoded.
    #[must_use]
    pub fn parse(self) -> Query {
        Query(
            self.0
                .split('&')
                .filter_map(|part| {
                    let (name, value) = part.split_once('=')?;
                    let value = decode(value);
                    (!value.is_empty()).then(|| (decode(name), value))
                })
                .collect(),
        )
    }
}

/// A query's parameters, decoded: each name's values in order, blank ones left out. What an `ETag` that depends on the
/// query is made of (serialized as its pairs), so two ways of writing one query are one version.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct Query(Vec<(String, String)>);

impl Query {
    /// The values of `name`, in order.
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.0
            .iter()
            .filter(move |(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The first value of `name`, if it has one.
    #[must_use]
    pub fn first(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The first value of `name`, or an empty text: what a route reads where none and blank are the same.
    #[must_use]
    pub fn parameter(&self, name: &str) -> &str {
        self.first(name).unwrap_or_default()
    }

    /// Each parameter, `(name, value)`, in order.
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(n, v)| (n.as_str(), v.as_str()))
    }
}

/// Percent-decoding of a query's part, `+` as a space.
fn decode(text: &str) -> String {
    let hex = |b: u8| {
        char::from(b)
            .to_digit(16)
            .and_then(|d| u8::try_from(d).ok())
    };
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let pair = (
            bytes.get(i + 1).copied().and_then(hex),
            bytes.get(i + 2).copied().and_then(hex),
        );
        match (bytes[i], pair) {
            (b'+', _) => out.push(b' '),
            (b'%', (Some(high), Some(low))) => {
                out.push(high * 16 + low);
                i += 2;
            }
            (b, _) => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_read_as_parse_qs_reads_it() {
        let query = QueryString("status=todo&status=blocked&q=a+b%21&empty=&x").parse();
        assert_eq!(
            query.pairs().collect::<Vec<_>>(),
            [("status", "todo"), ("status", "blocked"), ("q", "a b!")]
        );
        assert_eq!(query.all("status").collect::<Vec<_>>(), ["todo", "blocked"]);
        assert_eq!(query.first("status"), Some("todo"));
        // Blank, or not given: none
        assert_eq!(query.first("empty"), None);
        assert_eq!(query.parameter("x"), "");
        assert_eq!(QueryString("q=one&q=two").parse().parameter("q"), "one");
        assert_eq!(decode("%zz%4"), "%zz%4");
        assert_eq!(QueryString::default().parse(), Query::default());
    }
}
