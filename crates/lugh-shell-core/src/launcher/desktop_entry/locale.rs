//! Locale matching for `Key[locale]` entries.

/// The user's message locale, used to pick `Name[xx_YY]` style keys.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locale {
    lang: String,
    country: Option<String>,
    modifier: Option<String>,
}

impl Locale {
    /// Parses a POSIX locale name (`fr_FR.UTF-8@euro`). `C`, `POSIX` and empty
    /// strings give the untranslated locale.
    pub fn parse(name: &str) -> Self {
        let (rest, modifier) = match name.split_once('@') {
            Some((r, m)) if !m.is_empty() => (r, Some(m.to_owned())),
            Some((r, _)) => (r, None),
            None => (name, None),
        };
        let rest = rest.split_once('.').map_or(rest, |(r, _)| r);
        let (lang, country) = match rest.split_once('_') {
            Some((l, c)) if !c.is_empty() => (l, Some(c.to_owned())),
            Some((l, _)) => (l, None),
            None => (rest, None),
        };
        if lang.is_empty() || lang == "C" || lang == "POSIX" {
            return Self::default();
        }
        Self {
            lang: lang.to_owned(),
            country,
            modifier,
        }
    }

    /// The locale from `LC_ALL`, `LC_MESSAGES` or `LANG` (first non-empty).
    pub fn from_env() -> Self {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .find(|v| !v.is_empty())
            .map(|v| Self::parse(&v))
            .unwrap_or_default()
    }

    /// The untranslated locale (only plain keys match).
    pub fn untranslated() -> Self {
        Self::default()
    }

    /// Match quality of a key's `[locale]` suffix: 0 is best
    /// (`lang_COUNTRY@MODIFIER`), 3 is `lang`; `None` when it does not apply.
    pub(super) fn rank(&self, key_locale: &str) -> Option<u8> {
        if self.lang.is_empty() {
            return None;
        }
        let (rest, m) = match key_locale.split_once('@') {
            Some((r, m)) => (r, Some(m)),
            None => (key_locale, None),
        };
        let rest = rest.split_once('.').map_or(rest, |(r, _)| r);
        let (l, c) = match rest.split_once('_') {
            Some((l, c)) => (l, Some(c)),
            None => (rest, None),
        };
        if l != self.lang {
            return None;
        }
        if c.is_some() && c != self.country.as_deref() {
            return None;
        }
        if m.is_some() && m != self.modifier.as_deref() {
            return None;
        }
        Some(match (c.is_some(), m.is_some()) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 3,
        })
    }
}
