//! Aliases bound to the current index, and the tag that records which alias
//! name gave an app its score.

use nucleo_matcher::Utf32String;

use super::super::aliases::{AliasTable, AliasTarget};
use super::super::index::AppIndex;
use super::super::{ResultKind, SearchResult, groups};

/// An alias bound to the current index.
#[derive(Debug)]
pub(super) struct ResolvedAlias {
    pub(super) names: Vec<(Box<str>, Utf32String)>,
    pub(super) target: Resolved,
}

#[derive(Debug)]
pub(super) enum Resolved {
    App(usize),
    Other(SearchResult),
}

pub(super) fn pack_alias(alias: usize, name: usize) -> u32 {
    ((alias as u32) << 8 | (name as u32 & 0xff)) + 1
}

pub(super) fn unpack_alias(tag: u32) -> Option<(usize, usize)> {
    let t = tag.checked_sub(1)?;
    Some(((t >> 8) as usize, (t & 0xff) as usize))
}

pub(super) fn resolve_aliases(table: &AliasTable, index: &AppIndex) -> Vec<ResolvedAlias> {
    let names = |names: &[String]| -> Vec<(Box<str>, Utf32String)> {
        names
            .iter()
            .take(256)
            .map(|n| (n.clone().into_boxed_str(), Utf32String::from(n.as_str())))
            .collect()
    };
    let entries = index.entries();
    table
        .aliases()
        .iter()
        .filter(|a| a.requires.as_deref().is_none_or(|r| index.get(r).is_some()))
        .filter_map(|a| {
            let target = match &a.target {
                AliasTarget::App { apps, categories } => {
                    let by_id = apps.iter().find_map(|id| index.position(id));
                    let by_cat = || {
                        let in_cat = |i: &usize| {
                            entries[*i]
                                .categories
                                .iter()
                                .any(|c| categories.contains(c))
                        };
                        let all = 0..entries.len();
                        all.clone()
                            .filter(in_cat)
                            .find(|i| !entries[*i].terminal)
                            .or_else(|| all.clone().find(in_cat))
                    };
                    Resolved::App(by_id.or_else(by_cat)?)
                }
                AliasTarget::Setting { page, title, icon } => Resolved::Other(SearchResult {
                    kind: ResultKind::Setting,
                    group: groups::SETTINGS.into(),
                    title: title.clone(),
                    subtitle: "Settings".into(),
                    icon: icon.clone(),
                    target: page.clone(),
                    score: 0,
                }),
                AliasTarget::Help {
                    path,
                    title,
                    subtitle,
                    icon,
                } => Resolved::Other(SearchResult {
                    kind: ResultKind::File,
                    group: groups::FILES.into(),
                    title: title.clone(),
                    subtitle: subtitle.clone(),
                    icon: icon.clone(),
                    target: path.to_string_lossy().into_owned(),
                    score: 0,
                }),
            };
            Some(ResolvedAlias {
                names: names(&a.names),
                target,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alias_packing() {
        assert_eq!(unpack_alias(0), None);
        assert_eq!(unpack_alias(pack_alias(3, 7)), Some((3, 7)));
    }
}
