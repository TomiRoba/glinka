//! Texts in ten languages, one `key=text` per line in `core/lang`.

use std::collections::HashMap;

/// Code, own name and texts.
pub const LANGS: [(&str, &str, &str); 10] = [
    ("en", "English", include_str!("../lang/en.txt")),
    ("ru", "Русский", include_str!("../lang/ru.txt")),
    ("uk", "Українська", include_str!("../lang/uk.txt")),
    ("ko", "한국어", include_str!("../lang/ko.txt")),
    ("ja", "日本語", include_str!("../lang/ja.txt")),
    ("zh", "中文", include_str!("../lang/zh.txt")),
    ("de", "Deutsch", include_str!("../lang/de.txt")),
    ("fr", "Français", include_str!("../lang/fr.txt")),
    ("es", "Español", include_str!("../lang/es.txt")),
    ("pt", "Português", include_str!("../lang/pt.txt")),
];

pub struct Lang { pub at: usize, texts: HashMap<&'static str, &'static str> }

impl Lang {
    /// Accepts codes like "pt-BR"; unknown ones become English.
    pub fn find(code: &str) -> usize {
        let c = code.split(['-', '_']).next().unwrap_or("").to_lowercase();
        LANGS.iter().position(|l| l.0 == c).unwrap_or(0)
    }
    pub fn new(at: usize) -> Lang {
        Lang { at, texts: LANGS[at].2.lines().filter_map(|l| l.split_once('=')).collect() }
    }
    pub fn t(&self, key: &str) -> &'static str {
        debug_assert!(self.texts.contains_key(key), "no text for {key}");
        self.texts.get(key).copied().unwrap_or("")
    }
    pub fn code(&self) -> &'static str {
        LANGS[self.at].0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete() {
        let keys = |i: usize| LANGS[i].2.lines().map(|l| l.split_once('=').unwrap().0).collect::<Vec<_>>();
        for i in 0..LANGS.len() {
            assert_eq!(keys(i), keys(0), "{}", LANGS[i].0);
            assert!(LANGS[i].2.lines().all(|l| !l.ends_with('=') && !l.contains('\r')));
        }
        assert_eq!(LANGS[Lang::find("pt-BR")].0, "pt");
        assert_eq!(LANGS[Lang::find("xx")].0, "en");
    }

    #[test]
    fn letters() {
        let load = |b: &[u8]| fontdue::Font::from_bytes(b, Default::default()).unwrap();
        let main = [load(include_bytes!("../assets/fonts/text.ttf")), load(include_bytes!("../assets/fonts/head.ttf"))];
        let far = [("ja", load(include_bytes!("../assets/fonts/ja.ttf"))), ("ko", load(include_bytes!("../assets/fonts/ko.ttf"))), ("zh", load(include_bytes!("../assets/fonts/zh.ttf")))];
        for l in LANGS {
            for c in l.2.chars().filter(|c| *c != '\n') {
                let own = far.iter().find(|f| f.0 == l.0).is_some_and(|f| f.1.lookup_glyph_index(c) != 0);
                assert!(own || main.iter().all(|f| f.lookup_glyph_index(c) != 0), "{} lacks {c}", l.0);
            }
            assert!(l.1.chars().all(|c| main[0].lookup_glyph_index(c) != 0 || far.iter().any(|f| f.1.lookup_glyph_index(c) != 0)));
        }
    }
}
