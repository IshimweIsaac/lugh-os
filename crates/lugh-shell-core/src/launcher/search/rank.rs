//! Match scoring: field tiers, the prepared query and per-entry quality.

use nucleo_matcher::{Matcher, Utf32String};

use super::super::index::{FieldKind, Haystack, char_mask};

/// Exact name match.
const TIER_EXACT: u32 = 1000;
/// Name starts with the query.
const TIER_PREFIX: u32 = 600;
/// A word of the name starts with the query.
const TIER_WORD: u32 = 300;
/// Exact word in a secondary field (generic name, keywords, exec).
const TIER_FIELD_EXACT: u32 = 250;
/// Prefix or word start in a secondary field.
const TIER_FIELD_WORD: u32 = 150;
/// Maximum extra weight from usage history (+50 %).
const USAGE_BOOST: f64 = 0.5;

/// `quality` scaled by a usage weight in 0..=1 (up to ×1.5).
pub(super) fn boosted(quality: u32, usage: f32) -> i64 {
    (f64::from(quality) * (1.0 + USAGE_BOOST * f64::from(usage))).round() as i64
}

/// Prepared query for app matching.
#[derive(Debug)]
pub(super) struct Prep {
    pub(super) folded: String,
    pub(super) whole: Utf32String,
    pub(super) mask: u64,
    pub(super) words: Vec<(String, Utf32String, u64)>,
}

impl Prep {
    pub(super) fn new(folded: &str) -> Self {
        let words = if folded.contains(' ') {
            folded
                .split(' ')
                .map(|w| (w.to_owned(), Utf32String::from(w), char_mask(w)))
                .collect()
        } else {
            Vec::new()
        };
        Self {
            folded: folded.to_owned(),
            whole: Utf32String::from(folded),
            mask: char_mask(folded),
            words,
        }
    }
}

/// Best field score of `needle` in `h`: nucleo score × field weight plus a
/// tier bonus. `None` when no field matches.
fn best_field(
    m: &mut Matcher,
    h: &Haystack,
    needle: &Utf32String,
    folded: &str,
    mask: u64,
) -> Option<u32> {
    let mut best = None;
    for f in &h.fields {
        if mask & !f.mask != 0 {
            continue;
        }
        if let Some(s) = m.fuzzy_match(f.text.slice(..), needle.slice(..)) {
            let v = u32::from(s) * f.kind.weight() / 10 + bonus(&f.fold, folded, f.kind);
            best = Some(best.map_or(v, |b: u32| b.max(v)));
        }
    }
    best
}

/// Match quality of an entry: the best single-field match of the whole
/// query, or for multi-word queries, each word in its best field (×0.9).
pub(super) fn score_entry(m: &mut Matcher, h: &Haystack, p: &Prep) -> Option<u32> {
    let whole = best_field(m, h, &p.whole, &p.folded, p.mask);
    if p.words.is_empty() {
        return whole;
    }
    let mut total = 0u32;
    for (w, needle, mask) in &p.words {
        match best_field(m, h, needle, w, *mask) {
            Some(s) => total += s,
            None => return whole,
        }
    }
    Some(whole.map_or(total * 9 / 10, |s| s.max(total * 9 / 10)))
}

/// Tier bonus of a folded field for a folded query.
pub(crate) fn bonus(field: &str, q: &str, kind: FieldKind) -> u32 {
    if kind.is_name() {
        if field == q {
            TIER_EXACT
        } else if field.starts_with(q) {
            TIER_PREFIX
        } else if word_start(field, q).is_some() {
            TIER_WORD
        } else {
            0
        }
    } else {
        match word_start(field, q) {
            Some(true) => TIER_FIELD_EXACT,
            Some(false) => TIER_FIELD_WORD,
            None => 0,
        }
    }
}

/// Whether `q` starts a word of `field`; `Some(true)` when it is a whole word.
pub(super) fn word_start(field: &str, q: &str) -> Option<bool> {
    if q.is_empty() {
        return None;
    }
    let bytes = field.as_bytes();
    let boundary = |b: u8| !b.is_ascii_alphanumeric() && b < 0x80;
    let mut found = None;
    for (i, _) in field.match_indices(q) {
        if i == 0 || boundary(bytes[i - 1]) {
            let end = i + q.len();
            let whole = end == bytes.len() || boundary(bytes[end]);
            if whole {
                return Some(true);
            }
            found = Some(false);
        }
    }
    found
}

/// Alias name match: exact, prefix from 3 characters, or a word start from 4.
pub(super) fn alias_tier(name: &str, q: &str) -> Option<u32> {
    if name == q {
        Some(TIER_EXACT)
    } else if q.len() >= 3 && name.starts_with(q) {
        Some(TIER_PREFIX)
    } else if q.len() >= 4 && word_start(name, q).is_some() {
        Some(TIER_WORD)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_start_helper() {
        assert_eq!(word_start("file manager", "man"), Some(false));
        assert_eq!(word_start("file manager", "manager"), Some(true));
        assert_eq!(word_start("firefox", "fox"), None);
        assert_eq!(word_start("gnome-disks", "disks"), Some(true));
        assert_eq!(word_start("x", ""), None);
    }
}
