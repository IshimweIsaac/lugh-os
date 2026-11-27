//! Precomputed match haystacks: each entry's searchable fields, prepared once
//! at index time.

use nucleo_matcher::Utf32String;

use super::super::desktop_entry::DesktopEntry;
use super::super::fold;

/// Which part of an entry a haystack field comes from. The order is the
/// search weight order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldKind {
    Name,
    UntranslatedName,
    GenericName,
    Keywords,
    Exec,
}

impl FieldKind {
    /// Weight of a fuzzy match in this field, in tenths.
    pub(crate) const fn weight(self) -> u32 {
        match self {
            Self::Name => 10,
            Self::UntranslatedName => 9,
            Self::GenericName => 7,
            Self::Keywords | Self::Exec => 6,
        }
    }

    pub(crate) const fn is_name(self) -> bool {
        matches!(self, Self::Name | Self::UntranslatedName)
    }
}

/// One searchable string of an entry, prepared once at index time.
#[derive(Debug)]
pub(crate) struct Field {
    pub(crate) kind: FieldKind,
    /// Original text for nucleo (it folds case itself and keeps camelCase
    /// boundaries for its bonuses).
    pub(crate) text: Utf32String,
    /// Folded text for exact/prefix/word-start checks.
    pub(crate) fold: Box<str>,
    /// [`char_mask`] of `fold`.
    pub(crate) mask: u64,
}

/// All searchable fields of one entry.
#[derive(Debug)]
pub(crate) struct Haystack {
    pub(crate) fields: Vec<Field>,
    /// Union of the field masks.
    pub(crate) mask: u64,
}

impl Haystack {
    pub(super) fn new(e: &DesktopEntry) -> Self {
        let mut fields = Vec::with_capacity(5);
        let mut push = |kind, text: &str| {
            let f = fold(text);
            if f.is_empty() {
                return;
            }
            fields.push(Field {
                kind,
                text: Utf32String::from(text),
                mask: char_mask(&f),
                fold: f.into_boxed_str(),
            });
        };
        push(FieldKind::Name, &e.name);
        if let Some(n) = &e.untranslated_name {
            push(FieldKind::UntranslatedName, n);
        }
        if let Some(g) = &e.generic_name {
            push(FieldKind::GenericName, g);
        }
        if !e.keywords.is_empty() {
            push(FieldKind::Keywords, &e.keywords.join(" "));
        }
        if let Some(p) = e.exec_program() {
            push(FieldKind::Exec, p);
        }
        let mask = fields.iter().fold(0, |m, f| m | f.mask);
        Self { fields, mask }
    }
}

/// A 64-bit set of the characters in a folded string, for rejecting entries
/// that cannot contain a query before running the matcher. Letters and digits
/// get a bit each, other ASCII shares 27 bits, all non-ASCII shares one.
/// Spaces are ignored.
pub(crate) fn char_mask(folded: &str) -> u64 {
    let mut m = 0u64;
    for b in folded.bytes() {
        m |= match b {
            b'a'..=b'z' => 1 << (b - b'a'),
            b'0'..=b'9' => 1 << (26 + b - b'0'),
            b' ' => 0,
            0..=0x7f => 1 << (36 + b % 27),
            _ => 1 << 63,
        };
    }
    m
}

#[cfg(test)]
mod tests {
    use super::super::AppIndex;
    use super::*;
    use crate::launcher::Locale;

    #[test]
    fn masks() {
        assert_eq!(char_mask("ab"), 0b11);
        assert_eq!(char_mask("a b"), char_mask("ab"));
        assert_ne!(char_mask("é") & (1 << 63), 0);
        assert_eq!(char_mask("abc") & !char_mask("cab"), 0);
    }

    #[test]
    fn haystack_fields() {
        let e = DesktopEntry::parse(
            "[Desktop Entry]\nName=Text Editor\nGenericName=Editor\nKeywords=notepad;txt;\nExec=featherpad %f\n",
            "featherpad",
            &Locale::untranslated(),
        )
        .unwrap();
        let idx = AppIndex::from_entries(vec![e.clone(), e]);
        assert_eq!(idx.len(), 1);
        let h = &idx.haystacks()[0];
        let kinds: Vec<_> = h.fields.iter().map(|f| f.kind).collect();
        assert_eq!(
            kinds,
            [
                FieldKind::Name,
                FieldKind::GenericName,
                FieldKind::Keywords,
                FieldKind::Exec
            ]
        );
        assert_eq!(&*h.fields[2].fold, "notepad txt");
    }
}
