//! Case-insensitive search with offsets in the original Unicode scalar space.
//! A lowercase mapping may produce several scalars (e.g. dotted capital I).
use std::ops::Range;

pub struct Pattern {
    symbols: Vec<char>,
    fallback: Vec<usize>,
}
impl Pattern {
    pub fn new(term: &str) -> Self {
        let symbols: Vec<_> = term.chars().flat_map(char::to_lowercase).collect();
        let mut fallback = vec![0; symbols.len()];
        let mut n = 0;
        for i in 1..symbols.len() {
            while n > 0 && symbols[n] != symbols[i] {
                n = fallback[n - 1];
            }
            if symbols[n] == symbols[i] {
                n += 1;
            }
            fallback[i] = n;
        }
        Self { symbols, fallback }
    }
    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }
    pub fn find(&self, text: &str) -> Option<Range<usize>> {
        self.ranges(text.chars()).next()
    }
    /// Streaming KMP. No copy of the manuscript is needed for matching.
    pub fn ranges<'a>(
        &'a self,
        text: impl Iterator<Item = char> + 'a,
    ) -> impl Iterator<Item = Range<usize>> + 'a {
        let len = self.symbols.len();
        let mut origins = vec![0; len];
        let mut slot = 0;
        let mut matched = 0;
        text.enumerate()
            .take_while(move |_| len > 0)
            .filter_map(move |(index, c)| {
                // Most characters in prose cannot start a match. Skip the
                // Unicode expansion and origin ring for these ASCII misses.
                if matched == 0 && c.is_ascii() && c.to_ascii_lowercase() != self.symbols[0] {
                    return None;
                }
                let mut found = None;
                for symbol in c.to_lowercase() {
                    origins[slot] = index;
                    slot += 1;
                    if slot == len {
                        slot = 0;
                    }
                    while matched > 0 && symbol != self.symbols[matched] {
                        matched = self.fallback[matched - 1];
                    }
                    if symbol == self.symbols[matched] {
                        matched += 1;
                    }
                    if matched == len {
                        found = Some(origins[slot]..index + 1);
                        matched = 0;
                        break;
                    }
                }
                found
            })
    }
}
/// Optional search modes share one compiled expression across the entire
/// search. Plain queries retain the streaming KMP path on the rope.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
}

pub enum Query {
    Literal(Pattern),
    Expression {
        expression: regex::Regex,
        captures: bool,
    },
}

impl Query {
    pub fn literal(term: &str) -> Self {
        Self::Literal(Pattern::new(term))
    }

    pub fn compile(term: &str, options: SearchOptions) -> Result<Self, String> {
        if term.is_empty() || options == SearchOptions::default() {
            return Ok(Self::literal(term));
        }
        let mut source = if options.regex {
            term.to_owned()
        } else {
            regex::escape(term)
        };
        if options.whole_word {
            // Unicode half-boundaries also admit punctuation at either end
            // of a query, and keep a combining accent with its base letter.
            source = format!(r"\b{{start-half}}(?:{source})\b{{end-half}}");
        }
        let expression = regex::RegexBuilder::new(&source)
            .case_insensitive(!options.case_sensitive)
            .multi_line(true)
            .size_limit(2 * 1024 * 1024)
            .dfa_size_limit(2 * 1024 * 1024)
            .build()
            .map_err(|e| match e {
                regex::Error::CompiledTooBig(_) => {
                    "La búsqueda es demasiado compleja. Prueba un patrón más corto.".to_owned()
                }
                _ => "Expresión regular no válida. Revisa los paréntesis, corchetes y escapes."
                    .to_owned(),
            })?;
        Ok(Self::Expression {
            expression,
            captures: options.regex,
        })
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Literal(p) if p.is_empty())
    }

    pub fn find(&self, text: &str) -> Option<Range<usize>> {
        let expression = match self {
            Self::Literal(literal) => return literal.find(text),
            Self::Expression { expression, .. } => expression,
        };
        let m = expression.find_iter(text).find(|m| !m.is_empty())?;
        let start = text[..m.start()].chars().count();
        Some(start..start + m.as_str().chars().count())
    }
}

#[cfg(test)]
mod tests {
    use super::Pattern;
    #[test]
    fn positions_follow_source_characters() {
        assert_eq!(Pattern::new("FARO").find("İñigo 🌔 Faro"), Some(8..12));
        assert_eq!(Pattern::new("i\u{307}").find("aİ!"), Some(1..2));
        assert_eq!(Pattern::new("río").find("UN RÍO"), Some(3..6));
    }
    #[test]
    fn non_overlapping_with_repeated_prefixes() {
        assert_eq!(Pattern::new("abaab").find("ababAABAAB"), Some(2..7));
        assert_eq!(
            Pattern::new("aa")
                .ranges("AAAAA".chars())
                .collect::<Vec<_>>(),
            vec![0..2, 2..4]
        );
        assert_eq!(Pattern::new("").find("hello"), None);
    }
}
