// Pure geometry for the panel: rect helpers and the magnify lens.
.pragma library

function contains(r, p) { return p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height; }

function union(a, b) {
    const x = Math.min(a.x, b.x), y = Math.min(a.y, b.y);
    return Qt.rect(x, y, Math.max(a.x + a.width, b.x + b.width) - x, Math.max(a.y + a.height, b.y + b.height) - y);
}

// Lens scale of an icon whose centre is d px from the pointer: a raised
// cosine over `range`, up to `maxMag` at full `amount`.
function scaleAt(d, range, maxMag, amount) {
    const t = Math.abs(d) / range;
    return t >= 1 ? 1 : 1 + (maxMag - 1) * amount * (Math.cos(t * Math.PI) + 1) / 2;
}

// Sideways displacement at d px from the pointer: the integral of the growth
// between the pointer and there, so neighbours part by exactly the room the
// scaled icons need. `k` = (maxMag − 1) · amount · size / (size + spacing) / 2.
function shiftAt(d, range, k) {
    if (d >= range) return k * range;
    if (d <= -range) return -k * range;
    return k * (d + range / Math.PI * Math.sin(d * Math.PI / range));
}
