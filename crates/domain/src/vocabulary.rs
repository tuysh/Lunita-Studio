//! User words belong to a single story. Keep their original spelling for
//! display, but recognize capitalization and canonically equivalent accents.
use std::{borrow::Cow, collections::BTreeMap, sync::Arc};
use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfc_quick};

pub const MAX_LETTERS: usize = 64;

pub fn normalized(word: &str) -> Cow<'_, str> {
    if word.is_ascii() || is_nfc_quick(word.chars()) == IsNormalized::Yes {
        Cow::Borrowed(word)
    } else {
        Cow::Owned(word.nfc().collect())
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WordError {
    #[error("Escribe una sola palabra de hasta 64 letras.")]
    Invalid,
    #[error("El diccionario ya contiene 10 000 palabras.")]
    Full,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Vocabulary(Arc<BTreeMap<String, String>>);

impl Vocabulary {
    pub const MAX_LETTERS: usize = MAX_LETTERS;

    pub fn contains(&self, word: &str) -> bool {
        !self.0.is_empty() && self.0.contains_key(&normalized(word).to_lowercase())
    }

    pub fn words(&self) -> impl ExactSizeIterator<Item = &str> {
        self.0.values().map(String::as_str)
    }

    /// Match any part of a name using the canonical, case-insensitive keys.
    /// No lowercasing or allocation per stored entry on a filter change.
    pub fn matching(&self, query: &str) -> impl Iterator<Item = &str> {
        let wanted = normalized(query.trim()).to_lowercase();
        self.0
            .iter()
            .filter_map(move |(key, word)| key.contains(&wanted).then_some(word.as_str()))
    }

    /// A misspelt name should still be recognizable to the author. Only
    /// consult the story's spelling for explicit suggestions, never for
    /// automatic edits. Short strings produce too many false matches.
    pub fn similar(&self, word: &str) -> impl Iterator<Item = &str> {
        let key = normalized(word).to_lowercase();
        let long_enough = key.chars().take(4).count() == 4;
        self.0.iter().filter_map(move |(candidate, original)| {
            (long_enough && single_edit(&key, candidate)).then_some(original.as_str())
        })
    }

    pub fn learn(&mut self, word: &str) -> Result<bool, WordError> {
        let word = word.trim();
        if word.is_empty() || word.len() > MAX_LETTERS * 4 {
            return Err(WordError::Invalid);
        }
        let word = normalized(word);
        if word.chars().count() > MAX_LETTERS || !word.chars().all(char::is_alphabetic) {
            return Err(WordError::Invalid);
        }
        let key = word.to_lowercase();
        if self.0.contains_key(&key) {
            return Ok(false);
        }
        if self.0.len() >= 10_000 {
            return Err(WordError::Full);
        }
        Arc::make_mut(&mut self.0).insert(key, word.into_owned());
        Ok(true)
    }

    pub fn forget(&mut self, word: &str) -> bool {
        Arc::make_mut(&mut self.0)
            .remove(&normalized(word).to_lowercase())
            .is_some()
    }
}

// Exactly one substitution, insertion, deletion or swap of two neighbours.
// Stop at the first difference and compare suffixes without allocating.
fn single_edit(a: &str, b: &str) -> bool {
    let (mut left, mut right) = (a.chars(), b.chars());
    loop {
        let (x, y) = (left.next(), right.next());
        match (x, y) {
            (None, None) => return false,
            (Some(x), Some(y)) if x == y => continue,
            (None, _) => return right.as_str().is_empty(),
            (_, None) => return left.as_str().is_empty(),
            (Some(x), Some(y)) => {
                let (l, r) = (left.as_str(), right.as_str());
                return l == r
                    || l.strip_prefix(y) == Some(r)
                    || r.strip_prefix(x) == Some(l)
                    || (left.next() == Some(y)
                        && right.next() == Some(x)
                        && left.as_str() == right.as_str());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_single_edit_in_a_name_offers_its_original_spelling() {
        let mut words = Vocabulary::default();
        words.learn("Atherlyón").unwrap();
        for typo in [
            "atherlyon",
            "Atherlyó",
            "Ahterlyón",
            "Atherlyónn",
            "Atherlyóñ",
            "therlyón",
            "Atherlyózn",
        ] {
            assert_eq!(
                words.similar(typo).collect::<Vec<_>>(),
                ["Atherlyón"],
                "{typo}"
            );
        }
        for other in [
            "atherlyón",
            "AtherliOn",
            "aTHerlyo\u{301}n",
            "Ath",
            "Atherly",
            "atherrlyon",
        ] {
            assert_eq!(words.similar(other).next(), None, "{other}");
        }
    }

    #[test]
    fn words_keep_accents_and_spelling_without_changing_a_snapshot() {
        let mut words = Vocabulary::default();
        assert_eq!(words.learn("  I\u{301}ñigo "), Ok(true));
        let saved = words.clone();
        assert_eq!(words.learn("íÑIGO"), Ok(false));
        assert!(!words.contains("Iñigo"));
        assert_eq!(words.words().collect::<Vec<_>>(), ["Íñigo"]);
        assert_eq!(words.matching("i\u{301}Ñ").collect::<Vec<_>>(), ["Íñigo"]);
        assert_eq!(words.matching("nigo").next(), None);
        assert!(words.forget("íñigo"));
        assert!(!words.contains("Íñigo"));
        assert!(saved.contains("Íñigo"));
        for invalid in ["", "dos líneas", "👨‍👩‍👧", "63", "a/b", "la.", &"x".repeat(65)]
        {
            assert_eq!(words.learn(invalid), Err(WordError::Invalid));
        }
    }
}
