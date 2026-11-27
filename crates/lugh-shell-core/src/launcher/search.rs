//! [`Launcher`]: answers a query with grouped, ranked results.
//!
//! Apps are scored with nucleo's fuzzy matcher over each entry's name
//! (highest weight), untranslated name, generic name, keywords and exec
//! program, plus tier bonuses for an exact name, a name prefix and a word
//! start. That match quality is multiplied by a usage factor from
//! [`History`] (frequency × recency, up to ×1.5), so habits reorder similar
//! matches without lifting a weak fuzzy match over an exact one. Ties go to
//! the alphabetically first name.
//!
//! Speed: haystacks are prepared once at index time; per keystroke there is no
//! haystack allocation, a 64-bit character mask rejects most entries before
//! the matcher runs, and when the query extends the previous one only the
//! previous matches are re-scored.

mod alias;
mod arrange;
mod rank;
#[cfg(test)]
mod tests;

use std::path::Path;

use nucleo_matcher::{Config, Matcher};

use self::alias::{Resolved, ResolvedAlias, pack_alias, resolve_aliases, unpack_alias};
use self::arrange::arrange;
pub(crate) use self::rank::bonus;
use self::rank::{Prep, alias_tier, boosted, score_entry};
use super::aliases::AliasTable;
use super::history::{History, HistoryError};
use super::index::AppIndex;
use super::settings::SettingsProvider;
use super::{Provider, Query, ResultKind, SearchResult, calc, groups, unix_now};

/// How long cached usage boosts stay valid (recency changes slowly).
const BOOST_TTL_SECS: u64 = 600;

/// An app shown in the empty-query "recent" row (QML `launcher.recent`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RecentApp {
    /// App id.
    pub app_id: String,
    /// Display name.
    pub name: String,
    /// Freedesktop icon name.
    pub icon: String,
}

/// The previous query's matches, for narrowing while the user types.
#[derive(Debug, Default)]
struct Narrowing {
    generation: u64,
    folded: String,
    candidates: Vec<u32>,
    valid: bool,
}

/// One app match being ranked.
#[derive(Debug, Clone, Copy)]
struct Scored {
    score: i64,
    index: u32,
    /// `(alias, name) + 1` when an alias gave the best score, else 0.
    alias: u32,
}

/// The launcher search engine. Not thread-safe by design: keep one per shell
/// and call it from the thread that owns it (it reuses buffers between
/// queries).
#[derive(Debug)]
pub struct Launcher {
    index: AppIndex,
    history: History,
    aliases: AliasTable,
    resolved: Vec<ResolvedAlias>,
    resolved_generation: u64,
    providers: Vec<Box<dyn Provider>>,
    matcher: Matcher,
    boosts: Vec<f32>,
    boost_key: Option<(u64, u64, u64)>,
    narrowing: Narrowing,
    scored: Vec<Scored>,
    next_candidates: Vec<u32>,
}

impl Launcher {
    /// A launcher over `index` and `history`, with the built-in alias table
    /// and no extra providers.
    pub fn new(index: AppIndex, history: History) -> Self {
        let mut config = Config::DEFAULT;
        config.prefer_prefix = true;
        Self {
            index,
            history,
            aliases: AliasTable::embedded(),
            resolved: Vec::new(),
            resolved_generation: 0,
            providers: Vec::new(),
            matcher: Matcher::new(config),
            boosts: Vec::new(),
            boost_key: None,
            narrowing: Narrowing::default(),
            scored: Vec::new(),
            next_candidates: Vec::new(),
        }
    }

    /// The session launcher: [`AppIndex::from_env`], [`History::from_env`],
    /// built-in aliases merged with `/usr/share/lugh/launcher/aliases.toml`,
    /// and the settings provider when its index file exists.
    pub fn from_env() -> Self {
        let mut l = Self::new(AppIndex::from_env(), History::from_env());
        l.set_aliases(AliasTable::system());
        if let Some(p) = SettingsProvider::load(Path::new(super::settings::SETTINGS_INDEX)) {
            l.add_provider(Box::new(p));
        }
        l
    }

    /// Replaces the alias table.
    pub fn set_aliases(&mut self, aliases: AliasTable) {
        self.aliases = aliases;
        self.resolved_generation = 0;
        self.narrowing.valid = false;
    }

    /// Adds a provider (settings, open windows, files, …). Results appear in
    /// the provider's groups, in [`groups::ORDER`].
    pub fn add_provider(&mut self, provider: Box<dyn Provider>) {
        self.providers.push(provider);
    }

    /// The app index.
    pub fn index(&self) -> &AppIndex {
        &self.index
    }

    /// The launch history.
    pub fn history(&self) -> &History {
        &self.history
    }

    /// Re-scans the app index if its directories changed (see
    /// [`AppIndex::rescan`]). Returns whether anything changed.
    pub fn rescan(&mut self) -> bool {
        let changed = self.index.rescan();
        if changed {
            self.narrowing.valid = false;
        }
        changed
    }

    /// Records a launch now (call it whenever an app is started from the
    /// launcher, dock or Start).
    pub fn record_launch(&mut self, app_id: &str) -> Result<(), HistoryError> {
        self.history.record(app_id, unix_now())
    }

    /// Clears the launch history ("Clear history").
    pub fn clear_history(&mut self) -> Result<(), HistoryError> {
        self.history.clear()
    }

    /// Up to `n` recently launched apps that are still installed, newest
    /// first, for the empty-query view.
    pub fn recent(&self, n: usize) -> Vec<RecentApp> {
        self.history
            .recent(usize::MAX)
            .into_iter()
            .filter_map(|id| self.index.get(id))
            .take(n)
            .map(|e| RecentApp {
                app_id: e.id.clone(),
                name: e.name.clone(),
                icon: icon_or_default(e.icon.as_deref()),
            })
            .collect()
    }

    /// Results for `query`, at most `limit`, grouped in [`groups::ORDER`]
    /// and ranked within each group. An empty query gives no results (show
    /// [`Launcher::recent`] instead).
    pub fn search(&mut self, query: &str, limit: usize) -> Vec<SearchResult> {
        self.search_at(query, limit, unix_now())
    }

    /// [`Launcher::search`] with an explicit clock (Unix seconds).
    pub fn search_at(&mut self, query: &str, limit: usize, now: u64) -> Vec<SearchResult> {
        let q = Query::new(query, limit);
        if q.is_empty() || limit == 0 {
            return Vec::new();
        }
        if let Some(cmd) = q.text.strip_prefix('>') {
            let cmd = cmd.trim();
            if cmd.is_empty() {
                return Vec::new();
            }
            return vec![SearchResult {
                kind: ResultKind::Command,
                group: groups::RUN.into(),
                title: cmd.into(),
                subtitle: "Run in Terminal".into(),
                icon: "terminal".into(),
                target: cmd.into(),
                score: 0,
            }];
        }

        self.refresh(now);
        let mut out = Vec::new();
        self.search_apps(&q, &mut out);
        if let Some(a) = calc::answer(&q.text) {
            out.push(SearchResult {
                kind: ResultKind::Calc,
                group: groups::CALCULATOR.into(),
                title: a.display,
                subtitle: "Press Enter to copy".into(),
                icon: "calculator".into(),
                target: a.value,
                score: 0,
            });
        }
        for p in &self.providers {
            out.extend(p.search(&q).into_iter().take(limit));
        }
        arrange(&mut out, limit);
        out
    }

    /// Re-resolves aliases and usage boosts when the index, the history or
    /// the clock moved on.
    fn refresh(&mut self, now: u64) {
        let generation = self.index.generation();
        if self.resolved_generation != generation {
            self.resolved = resolve_aliases(&self.aliases, &self.index);
            self.resolved_generation = generation;
        }
        let key = (generation, self.history.revision(), now / BOOST_TTL_SECS);
        if self.boost_key != Some(key) {
            self.boosts.clear();
            self.boosts.resize(self.index.len(), 0.0);
            for (id, usage) in self.history.iter() {
                if let Some(i) = self.index.position(id) {
                    self.boosts[i] = usage.weight(now) as f32;
                }
            }
            self.boost_key = Some(key);
        }
    }

    fn search_apps(&mut self, q: &Query, out: &mut Vec<SearchResult>) {
        let prep = Prep::new(&q.folded);
        let hay = self.index.haystacks();
        let generation = self.index.generation();
        self.scored.clear();
        self.next_candidates.clear();

        let narrow = self.narrowing.valid
            && self.narrowing.generation == generation
            && prep.folded.starts_with(&self.narrowing.folded);
        let mut consider = |i: u32, matcher: &mut Matcher| {
            let h = &hay[i as usize];
            if prep.mask & !h.mask != 0 {
                return;
            }
            if let Some(quality) = score_entry(matcher, h, &prep) {
                self.next_candidates.push(i);
                self.scored.push(Scored {
                    score: boosted(quality, self.boosts[i as usize]),
                    index: i,
                    alias: 0,
                });
            }
        };
        if narrow {
            for &i in &self.narrowing.candidates {
                consider(i, &mut self.matcher);
            }
        } else {
            for i in 0..hay.len() as u32 {
                consider(i, &mut self.matcher);
            }
        }
        std::mem::swap(&mut self.narrowing.candidates, &mut self.next_candidates);
        self.narrowing.folded.clone_from(&prep.folded);
        self.narrowing.generation = generation;
        self.narrowing.valid = true;

        // Aliases: few, so always checked in full.
        for (ai, alias) in self.resolved.iter().enumerate() {
            let best = alias
                .names
                .iter()
                .enumerate()
                .filter_map(|(ni, (fold, text))| {
                    let tier = alias_tier(fold, &prep.folded)?;
                    let fuzzy = self
                        .matcher
                        .fuzzy_match(text.slice(..), prep.whole.slice(..))
                        .map_or(0, u32::from);
                    Some((tier + fuzzy, ni))
                })
                .max_by_key(|&(s, ni)| (s, std::cmp::Reverse(ni)));
            let Some((quality, ni)) = best else { continue };
            match &alias.target {
                Resolved::App(i) => {
                    let score = boosted(quality, self.boosts[*i]);
                    let tag = pack_alias(ai, ni);
                    match self.scored.iter_mut().find(|s| s.index as usize == *i) {
                        Some(s) if s.score < score => {
                            s.score = score;
                            s.alias = tag;
                        }
                        Some(_) => {}
                        None => self.scored.push(Scored {
                            score,
                            index: *i as u32,
                            alias: tag,
                        }),
                    }
                }
                Resolved::Other(r) => {
                    let mut r = r.clone();
                    r.score = i64::from(quality);
                    r.subtitle = if r.subtitle.is_empty() {
                        matches_text(&alias.names[ni].0)
                    } else {
                        format!("{} · {}", r.subtitle, matches_text(&alias.names[ni].0))
                    };
                    out.push(r);
                }
            }
        }

        // Top `limit` by score, ties by name (index order is name order).
        let cmp = |a: &Scored, b: &Scored| b.score.cmp(&a.score).then(a.index.cmp(&b.index));
        if self.scored.len() > q.limit {
            self.scored.select_nth_unstable_by(q.limit - 1, cmp);
            self.scored.truncate(q.limit);
        }
        self.scored.sort_unstable_by(cmp);

        let entries = self.index.entries();
        out.extend(self.scored.iter().map(|s| {
            let e = &entries[s.index as usize];
            let subtitle = match unpack_alias(s.alias) {
                Some((ai, ni)) => matches_text(&self.resolved[ai].names[ni].0),
                None => e
                    .generic_name
                    .clone()
                    .or_else(|| e.comment.clone())
                    .unwrap_or_else(|| "Application".into()),
            };
            SearchResult {
                kind: ResultKind::App,
                group: groups::APPS.into(),
                title: e.name.clone(),
                subtitle,
                icon: icon_or_default(e.icon.as_deref()),
                target: e.id.clone(),
                score: s.score,
            }
        }));
    }
}

fn matches_text(name: &str) -> String {
    format!("Matches ‘{name}’")
}

fn icon_or_default(icon: Option<&str>) -> String {
    icon.unwrap_or("application-x-executable").to_owned()
}
