//! A local Spanish adapter. No process, network calls or system dictionaries.
use lunita_application::{SharedSpeller, Speller};
use spellbook::Dictionary;
use std::{
    collections::BTreeMap,
    sync::{Arc, LazyLock, OnceLock},
};

const AFFIXES: &str = include_str!("../assets/es.aff");
const STEMS: &str = include_str!("../assets/es.dic");
const RULES: &str = include_str!("automatic.tsv");

// Spellbook represents a flag with a single u16. Some RLA-ES flags share
// the first surrogate of their UTF-16 representation. Assign distinct BMP
// values to those flags in both inputs to avoid mixing unrelated affixes.
const FLAGS: &str = "🔭🔍💯📏🏅🥇🧠";
fn compatible(data: &str) -> String {
    data.chars()
        .map(|c| {
            if u32::from(c) <= 0xffff {
                return c;
            }
            let index = FLAGS
                .chars()
                .position(|f| f == c)
                .expect("known RLA-ES flag");
            char::from_u32(0xe000 + index as u32).unwrap()
        })
        .collect()
}

static AUTOMATIC: LazyLock<BTreeMap<&str, &str>> = LazyLock::new(|| {
    RULES
        .lines()
        .map(|line| line.split_once('\t').expect("reviewed correction pair"))
        .collect()
});

/// One immutable dictionary shared by the windows and panes of the app.
/// Construction of the adapter at startup does not parse the 71k stems.
#[derive(Default)]
pub struct Spanish(OnceLock<Dictionary>);

impl Spanish {
    pub fn shared() -> SharedSpeller {
        Arc::new(Self::default())
    }
    fn dictionary(&self) -> &Dictionary {
        self.0.get_or_init(|| {
            let mut dictionary = Dictionary::new(&compatible(AFFIXES), &compatible(STEMS))
                .expect("tested bundled RLA-ES v2.9");
            for entry in [
                "Lunita",
                "Íñigo",
                "gigavatio/S",
                "gigahercio/S",
                "gigabyte/S",
            ] {
                dictionary.add(entry).expect("valid supplemental entry");
            }
            dictionary
        })
    }
}

fn capitalize(s: &str) -> String {
    let mut letters = s.chars();
    let Some(first) = letters.next() else {
        return String::new();
    };
    first.to_uppercase().chain(letters).collect()
}

fn match_case(input: &str, word: &str) -> String {
    if input.chars().all(char::is_uppercase) {
        word.to_uppercase()
    } else if input.starts_with(char::is_uppercase) {
        capitalize(word)
    } else {
        word.to_string()
    }
}

impl Speller for Spanish {
    fn accepts(&self, word: &str) -> bool {
        self.dictionary().check(word)
    }

    fn automatic(&self, word: &str) -> Option<String> {
        // No loading or approximate matching on the input thread. Every
        // eligible pair is checked against the embedded data by a test.
        if !word.chars().skip(1).all(char::is_lowercase) {
            return None;
        }
        // The initial capital can turn a typo into a valid proper name.
        if matches!(
            word,
            "Angel"
                | "Angeles"
                | "Azucar"
                | "Balcon"
                | "Conto"
                | "Corazon"
                | "Dificil"
                | "Estacion"
                | "Frias"
                | "Principe"
                | "Rincon"
                | "Veintidos"
                | "Veintiseis"
        ) {
            return None;
        }
        let target = AUTOMATIC.get(word.to_lowercase().as_str())?;
        Some(match_case(word, target))
    }

    fn suggestions(&self, word: &str) -> Vec<String> {
        if word.is_empty() || word.chars().count() > 32 || self.accepts(word) {
            return Vec::new();
        }
        let lower = word.to_lowercase();
        let dictionary = self.dictionary();
        let mut choices = Vec::new();
        let mut offer = |candidate: String| {
            if !candidate.eq(word)
                && !choices.contains(&candidate)
                && candidate
                    .split_whitespace()
                    .all(|part| dictionary.check(part))
            {
                choices.push(candidate);
            }
        };
        // An audited correction already identifies the intended form.
        // Filling five slots with unrelated inflections makes these slower
        // to review, especially in literary dialogue.
        if let Some(target) = AUTOMATIC.get(lower.as_str()) {
            offer(match_case(word, target));
            return choices;
        }
        let preferred: &[&str] = match lower.as_str() {
            "qe" | "ke" => &["que", "qué"],
            "haci" => &["así", "hacia"],
            "aver" => &["a ver", "haber"],
            "ahy" => &["ahí", "hay", "ay"],
            "atravez" => &["a través"],
            "porqe" => &["porque", "por qué"],
            "almenos" => &["al menos"],
            "aser" => &["hacer", "a ser"],
            "hize" => &["hice"],
            "serca" => &["cerca"],
            "tí" => &["ti"],
            "haiga" => &["haya"],
            "abeces" => &["a veces"],
            "holaa" | "hloa" => &["hola"],
            "mexico" => &["México"],
            "peru" => &["Perú"],
            _ => &[],
        };
        for target in preferred {
            offer(match_case(word, target));
        }
        if !preferred.is_empty() {
            return choices;
        }
        // Accent-only edits take precedence over unrelated valid words.
        // Also recover a second error (missing accent after swapping two
        // letters, confusing b/v, or repeating a key).
        let mut letters = lower.chars().collect::<Vec<_>>();
        let mut candidate = |s: &[char]| {
            let text = s.iter().collect::<String>();
            let fixed = AUTOMATIC.get(text.as_str()).copied().unwrap_or(&text);
            offer(match_case(word, fixed));
        };
        for i in 0..letters.len() {
            let old = letters[i];
            let alternatives = match old {
                'a' => "á",
                'e' => "é",
                'i' => "í",
                'o' => "ó",
                'u' => "úü",
                'n' => "ñ",
                'á' => "a",
                'é' => "e",
                'í' => "i",
                'ó' => "o",
                'ú' | 'ü' => "u",
                'ñ' => "n",
                _ => "",
            };
            for c in alternatives.chars() {
                letters[i] = c;
                candidate(&letters);
            }
            letters[i] = old;
        }
        for i in 1..letters.len() {
            if letters[i - 1] == letters[i] {
                let removed = letters.remove(i);
                candidate(&letters);
                letters.insert(i, removed);
            } else {
                letters.swap(i - 1, i);
                candidate(&letters);
                letters.swap(i - 1, i);
            }
        }
        for i in 0..letters.len() {
            let old = letters[i];
            let alternatives = match old {
                'b' => "v",
                'v' => "b",
                'g' => "j",
                'j' => "g",
                'z' => "s",
                'c' => "s",
                's' => "cz",
                'k' => "c",
                _ => "",
            };
            for c in alternatives.chars() {
                letters[i] = c;
                candidate(&letters);
            }
            letters[i] = old;
        }
        // Avoid a full n-gram walk over the dictionary and far-fetched
        // completions for invented names.
        let mut raw = Vec::new();
        if choices.len() < 5 {
            dictionary
                .suggester()
                .with_ngram_suggestions(false)
                .suggest(word, &mut raw);
            for s in raw {
                if !s.contains('-') && !choices.contains(&s) && s != word {
                    choices.push(s);
                }
            }
        }
        choices.truncate(5);
        choices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static SPANISH: LazyLock<Spanish> = LazyLock::new(Spanish::default);

    #[test]
    fn all_automatic_rules_are_distinct_and_validated() {
        assert_eq!(AUTOMATIC.len(), RULES.lines().count());
        let mut invalid = Vec::new();
        for (&from, &to) in AUTOMATIC.iter() {
            if SPANISH.accepts(from)
                || (SPANISH.accepts(&capitalize(from))
                    && SPANISH.automatic(&capitalize(from)).is_some())
                || !to.split_whitespace().all(|part| SPANISH.accepts(part))
                || AUTOMATIC.contains_key(to)
            {
                invalid.push((from, to));
            }
        }
        assert_eq!(invalid, vec![]);
    }

    #[test]
    fn capability_is_local_and_cold_typing_never_loads_the_dictionary() {
        let es = Spanish::default();
        for (from, to) in [
            ("qeu", "que"),
            ("tambien", "también"),
            ("Arbol", "Árbol"),
            ("escrivir", "escribir"),
            ("Habia", "Había"),
        ] {
            assert_eq!(es.automatic(from).as_deref(), Some(to), "{from}");
        }
        for word in [
            "venia", "como", "el", "él", "esta", "tú", "aun", "sí", "si", "mas", "IVA", "QEU",
            "iPhone", "habia1", "valla", "vaya", "haya", "llegO",
        ] {
            assert_eq!(es.automatic(word), None, "{word}");
        }
        assert!(es.0.get().is_none());
    }

    #[test]
    fn spanish_fiction_and_inflections() {
        assert_eq!(STEMS.lines().count() - 1, 71198);
        assert!(
            !AFFIXES
                .chars()
                .chain(STEMS.chars())
                .any(|c| ('\u{e000}'..='\u{e006}').contains(&c))
        );
        for word in "México Inés Vera escribió contarías contándoselo había vos tenés ustedes bicicleta vergüenza pingüinos apareció mágica ángel facilísimo amabilísima amablemente minifalda kilómetro gigawatt gigavatio Íñigo".split_whitespace() {
            assert!(SPANISH.accepts(word),"{word}");
        }
        for word in [
            "qeu",
            "escrivir",
            "cancion",
            "habia",
            "arvol",
            "kilofalda",
            "macroamperio",
            "recivir",
            "vazío",
        ] {
            assert!(!SPANISH.accepts(word), "{word}");
        }
    }

    #[test]
    fn a_clear_correction_does_not_offer_unrelated_words() {
        assert_eq!(SPANISH.suggestions("pajaro"), ["pájaro"]);
        assert_eq!(SPANISH.suggestions("Tambien"), ["También"]);
        assert_eq!(SPANISH.suggestions("qe"), ["que", "qué"]);
    }

    #[test]
    fn useful_first_choice_for_accents_typos_and_phonetic_confusion() {
        for (word, first) in [
            ("camion", "camión"),
            ("CANCION", "CANCIÓN"),
            ("escrivir", "escribir"),
            ("havia", "había"),
            ("Arbol", "Árbol"),
            ("verguenza", "vergüenza"),
            ("cancionn", "canción"),
            ("hloa", "hola"),
            ("arvol", "árbol"),
            ("qeu", "que"),
            ("tambienn", "también"),
            ("ocacion", "ocasión"),
            ("aora", "ahora"),
            ("rapdio", "rápido"),
            ("vicicleta", "bicicleta"),
            ("esxritor", "escritor"),
            ("facilmente", "fácilmente"),
            ("bolver", "volver"),
            ("dificil", "difícil"),
            ("llendo", "yendo"),
        ] {
            let choices = SPANISH.suggestions(word);
            assert_eq!(
                choices.first().map(String::as_str),
                Some(first),
                "{word} {choices:?}"
            );
            assert!(choices.len() <= 5);
        }
    }
}
