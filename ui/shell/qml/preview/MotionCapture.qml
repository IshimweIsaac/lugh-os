// --motion capture for preview.qml: once started (everything loaded and
// settled), grabs `target`, emits trigger() (the preview applies the state),
// then keeps grabbing every ~33 ms; the frames go to `dir` as
// f-<nn>-<ms>.png (ms since the trigger) and the app exits.
//
// Grab results are kept in memory and written at the end, so encoding
// PNGs never stalls the animation being recorded. Each frame carries the
// time it was asked for, in ms since the trigger (frame 0 = before).
import QtQuick

QtObject {
    id: cap
    required property Item target
    required property string dir
    property int maxFrames: 24
    property int maxMs: 0           // stop after this many ms (0: frames only)
    property int offset: 0          // ms before the first grab after the trigger
    signal trigger()

    function start() { _settle.start(); }

    property var _frames: []
    property double _t0: 0
    property double _lastGrab: 0
    readonly property Timer _settle: Timer { interval: 700; onTriggered: cap._grabFrame() }
    readonly property Timer _next: Timer { onTriggered: cap._grabFrame() }
    function _grabFrame() {
        const asked = Date.now();
        _lastGrab = asked;
        target.grabToImage(r => {
            const first = _frames.length === 0;
            _frames.push({ image: r, t: first ? 0 : Math.round(asked - _t0) });
            if (first) {
                _t0 = Date.now();
                cap.trigger();
            }
            if (_frames.length >= maxFrames || (maxMs > 0 && asked - _t0 >= maxMs)) {
                _save();
                return;
            }
            _next.interval = first ? Math.max(1, offset) : Math.max(1, 33 - (Date.now() - _lastGrab));
            _next.start();
        });
    }
    function _save() {
        const pad = (n, w) => String(n).padStart(w, "0");
        for (let i = 0; i < _frames.length; ++i) {
            const f = _frames[i];
            const path = dir + "/f-" + pad(i, 2) + "-" + pad(f.t, 4) + ".png";
            if (!f.image.saveToFile(path)) {
                console.error("lugh-preview: could not write", path);
                Qt.exit(3);
                return;
            }
        }
        console.info("lugh-preview: wrote", _frames.length, "frames over", _frames[_frames.length - 1].t, "ms to", dir);
        Qt.exit(0);
    }
}
