// SPDX-License-Identifier: GPL-3.0-or-later
//! The catalogs are shared with the COSMIC version; `locales/windows.json`
//! adds or replaces only the strings that differ on Windows.
use std::collections::HashMap;

const CATALOGS: [(&str, &str); 6] = [
    ("pt_BR", include_str!("../../micmute_cosmic/locales/pt_BR.json")),
    ("en", include_str!("../../micmute_cosmic/locales/en.json")),
    ("es", include_str!("../../micmute_cosmic/locales/es.json")),
    ("fr", include_str!("../../micmute_cosmic/locales/fr.json")),
    ("de", include_str!("../../micmute_cosmic/locales/de.json")),
    ("ru", include_str!("../../micmute_cosmic/locales/ru.json")),
];
const OVERLAY: &str = include_str!("../locales/windows.json");
type Catalog = HashMap<String, String>;

pub struct Translator(Catalog);

impl Translator {
    /// `language` is a settings value, `system` the locale used for "auto".
    pub fn new(language: &str, system: &str) -> Self {
        let wanted = if language == "auto" { system } else { language };
        let short = wanted.split(['_', '-']).next().unwrap_or("en");
        let (name, source) = CATALOGS
            .into_iter()
            .find(|(name, _)| name.split('_').next() == Some(short))
            .unwrap_or(CATALOGS[1]);
        let mut catalog: Catalog = serde_json::from_str(source).expect("bundled catalog");
        for text in catalog.values_mut() {
            *text = text.replace("MicMute for COSMIC", "MicMute");
        }
        let mut overlay: HashMap<String, Catalog> =
            serde_json::from_str(OVERLAY).expect("bundled catalog");
        catalog.extend(overlay.remove(name).unwrap_or_default());
        Self(catalog)
    }

    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.0.get(key).map_or(key, String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_are_complete() {
        let english = Translator::new("en", "");
        for (name, _) in CATALOGS {
            let other = Translator::new(name, "");
            assert_eq!(other.0.len(), english.0.len(), "{name}");
            for key in english.0.keys() {
                assert!(other.0.get(key).is_some_and(|v| !v.trim().is_empty()), "{name}: {key}");
                assert!(!other.t(key).contains("COSMIC"), "{name}: {key}");
            }
        }
    }

    #[test]
    fn system_language_and_fallback() {
        assert_eq!(Translator::new("auto", "pt-PT").t("save"), "Salvar");
        assert_eq!(Translator::new("auto", "ja-JP").t("save"), "Save");
        assert_eq!(Translator::new("de", "pt-BR").t("save"), "Speichern");
    }
}
