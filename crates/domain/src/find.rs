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
                let mut found = None;
                for symbol in c.to_lowercase() {
                    origins[slot] = index;
                    slot = (slot + 1) % len;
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
