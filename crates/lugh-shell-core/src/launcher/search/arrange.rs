//! Final result order: by group, then score, trimmed fairly across groups.

use super::super::{SearchResult, groups};

/// Orders results by group, then score (stable for equal scores), and trims
/// to `limit` by shortening the largest groups first, so every group that
/// has results keeps some.
pub(super) fn arrange(out: &mut Vec<SearchResult>, limit: usize) {
    out.sort_by(|a, b| {
        groups::rank(&a.group)
            .cmp(&groups::rank(&b.group))
            .then_with(|| a.group.cmp(&b.group))
            .then(b.score.cmp(&a.score))
    });
    if out.len() <= limit {
        return;
    }
    // Group runs: (start, len).
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (i, r) in out.iter().enumerate() {
        match runs.last_mut() {
            Some((s, n)) if out[*s].group == r.group => *n += 1,
            _ => runs.push((i, 1)),
        }
    }
    let mut keep: Vec<usize> = runs.iter().map(|r| r.1).collect();
    let mut total: usize = keep.iter().sum();
    while total > limit {
        // Largest group loses one; ties: the later group.
        let (gi, _) = keep
            .iter()
            .enumerate()
            .max_by_key(|&(_, n)| *n)
            .unwrap_or((0, &0));
        keep[gi] -= 1;
        total -= 1;
    }
    let mut i = 0;
    out.retain(|_| {
        let gi = runs.partition_point(|(s, _)| *s <= i) - 1;
        let pos = i - runs[gi].0;
        i += 1;
        pos < keep[gi]
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::ResultKind;

    fn res(kind: ResultKind, group: &str, title: &str, score: i64) -> SearchResult {
        SearchResult {
            kind,
            group: group.into(),
            title: title.into(),
            subtitle: String::new(),
            icon: String::new(),
            target: title.into(),
            score,
        }
    }

    #[test]
    fn trimming_keeps_every_group() {
        let mut v: Vec<SearchResult> = (0..10)
            .map(|i| res(ResultKind::App, groups::APPS, &format!("a{i}"), 100 - i))
            .collect();
        v.push(res(ResultKind::Setting, groups::SETTINGS, "s", 1));
        v.push(res(ResultKind::File, groups::FILES, "f1", 2));
        v.push(res(ResultKind::File, groups::FILES, "f2", 1));
        arrange(&mut v, 6);
        let titles: Vec<_> = v.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["a0", "a1", "a2", "s", "f1", "f2"]);
        let mut w = vec![res(ResultKind::App, groups::APPS, "a", 1)];
        arrange(&mut w, 5);
        assert_eq!(w.len(), 1);
    }
}
