// Keyboard navigation over the overview's cards (indices into `cells`).
.pragma library

// Rows of card indices as laid out: the grid's rows (the last may be short),
// then the strip of `total - gridN` cards past the grid.
function layoutRows(gridN, cols, total) {
    const out = [];
    for (let i = 0; i < gridN; i += cols) {
        const row = [];
        for (let j = i; j < Math.min(gridN, i + cols); ++j) row.push(j);
        out.push(row);
    }
    if (total > gridN) {
        const row = [];
        for (let j = gridN; j < total; ++j) row.push(j);
        out.push(row);
    }
    return out;
}

// Arrow keys from card index `i`: within a row by position, between rows to
// the card whose centre is nearest (rows differ in length and card size;
// `rectOf(index)` gives a card's rect). Wraps with `wrap`, else stops at the
// edges. Returns the new index.
function move(lines, i, dc, dr, wrap, rectOf) {
    const r = lines.findIndex(l => l.indexOf(i) >= 0);
    if (dc !== 0) {
        const l = lines[r], len = l.length;
        let c = l.indexOf(i) + dc;
        c = wrap ? (c + len) % len : Math.max(0, Math.min(len - 1, c));
        i = l[c];
    }
    if (dr !== 0) {
        const n = lines.length;
        let r2 = r + dr;
        r2 = wrap ? (r2 + n) % n : Math.max(0, Math.min(n - 1, r2));
        if (r2 !== r) {
            const from = rectOf(i), cx = from.x + from.width / 2;
            let best = lines[r2][0], bestD = Infinity;
            for (const j of lines[r2]) {
                const rc = rectOf(j), d = Math.abs(rc.x + rc.width / 2 - cx);
                if (d < bestD) { bestD = d; best = j; }
            }
            i = best;
        }
    }
    return i;
}
