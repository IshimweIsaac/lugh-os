// Gallery-wide state shared by the section files: command-line args, the
// liquid set's live state, and a few asset paths.
pragma Singleton
import QtQuick
import Lugh.UI

QtObject {
    readonly property var _args: Qt.application.arguments
    function arg(name, fallback) {
        const i = _args.indexOf(name);
        return i >= 0 && i + 1 < _args.length ? _args[i + 1] : fallback;
    }
    function has(name) { return _args.indexOf(name) >= 0 }

    readonly property var sectionNames: ["tokens", "icons", "buttons", "iconbuttons", "toggles", "sliders",
        "badges", "fields", "lists", "tabs", "menus", "surfaces", "feedback", "overlays",
        "icontoggles", "chips", "drawers", "islands", "morph"]
    readonly property string sectionFilter: arg("--section", "")
    readonly property bool solo: sectionFilter !== ""
    function shows(name) { return !solo || sectionFilter === name }

    // Liquid set, live state: the morph panel (and its status island), the
    // drawer inside it, and what the live center island shows (clock ↔ OSD).
    property bool liquidOpen: !has("--liquid-closed")
    property bool liquidDrawer: true
    property bool islandOsd: false
    readonly property string ringIconToggle: "contentItem.children.0.children.2"
    readonly property string ringIsland: "background.children.1"

    // Popups open (and real focus is placed) after the first layout pass.
    property bool ready: false

    readonly property url logoUrl: Qt.resolvedUrl("../../../../branding/logo/png/lugh-logo" + (Theme.dark ? "-dark" : "") + "-128.png")
    readonly property string logoPath: logoUrl.toString().replace(/^file:\/\//, "")
    readonly property url wideArtUrl: Qt.resolvedUrl("../../../../branding/wallpapers/dawn-light-blur.jpg")

    // WCAG ratio of two opaque colors (live, from the running Theme).
    function _lum(c) {
        const f = v => v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
        return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b);
    }
    function contrast(a, b) {
        const x = _lum(a), y = _lum(b);
        return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
    }
}
