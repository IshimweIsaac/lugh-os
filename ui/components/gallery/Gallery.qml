// LughUI gallery: every Lugh.UI component in every state it supports, light
// and dark. It is the design reference and the source of the screenshot tests
// (phase-1 §3, acceptance 12).
//
//   scripts/qml-shot.sh ui/components/gallery/Gallery.qml out.png 1600 3700 1200 [-- args]
//   qml6 -I ui/components ui/components/gallery/main.qml [-- args]      (interactive)
//
// Args (after `--`):
//   --dark              dark theme
//   --accent NAME       amber | teal | green | blue | red | graphite
//   --section NAME      render one section only (focused screenshots):
//                       tokens icons buttons iconbuttons toggles sliders badges
//                       fields lists tabs menus surfaces feedback overlays
//                       icontoggles chips drawers islands morph   (liquid set)
//   --liquid-closed     start with the morph panel closed and the live island narrow
//   --reduce-motion     Theme.reduceMotion (also --reduce)
//
// States: rest, pressed (`down`/`pressed` forced), focus, selected/checked,
// disabled, loading/busy, empty and error are rendered statically. Only one
// item can hold keyboard focus, so one specimen per page gets real Tab focus
// (its ring proves the visualFocus path) and the other "Focus" specimens get
// the same FocusRing forced on in the same parent. Hover cannot be forced from
// QML (Control.hovered is read-only): check it in main.qml with a pointer.
//
// Each section lives in parts/, one file per --section name.
import QtQuick
import QtQuick.Layouts
import Lugh.UI
import "parts"

Rectangle {
    id: root
    color: Theme.bg
    implicitWidth: 1600
    implicitHeight: page.implicitHeight

    readonly property int _margin: GalleryState.solo ? Theme.space32 : Theme.space48
    readonly property int _gap: GalleryState.solo ? 0 : Theme.space32
    readonly property real _contentW: width - 2 * _margin
    readonly property real _colW: GalleryState.solo ? _contentW : Math.floor((_contentW - Theme.space32) / 2)

    Component.onCompleted: {
        Theme.dark = GalleryState.has("--dark");
        const a = GalleryState.arg("--accent", "");
        if (a !== "") {
            if (Theme.accentNames.indexOf(a) < 0)
                console.warn("gallery: unknown accent", a, "- use one of", Theme.accentNames.join(" "));
            Theme.accentName = a;
        }
        Theme.reduceMotion = GalleryState.has("--reduce-motion") || GalleryState.has("--reduce");
        const s = GalleryState.sectionFilter;
        if (GalleryState.solo && GalleryState.sectionNames.indexOf(s) < 0)
            console.warn("gallery: unknown section", s, "- use one of", GalleryState.sectionNames.join(" "));
    }

    // ---- forced focus rings + the one real keyboard focus ----------------------
    // Specimens opt in with `property string galleryRing: "<path to the item
    // that hosts the component's own FocusRing>"` ("self" = the specimen) and
    // optionally `property int galleryRealFocus: <priority>` (lowest wins).
    Component { id: ringComponent; FocusRing { show: true } }

    function _hostOf(item) {
        const p = item.galleryRing;
        if (p === "self") return item;
        return p.split(".").reduce((o, k) => o ? o[k] : null, item);
    }
    function _collect(item, out) {
        if (!item || !item.visible) return;
        if (item.galleryRing) out.push(item);
        for (let i = 0; i < item.children.length; ++i)
            _collect(item.children[i], out);
    }
    function _applyFocus() {
        const specs = [];
        _collect(page, specs);
        let real = null;
        for (const s of specs)
            if (s.galleryRealFocus !== undefined && (!real || s.galleryRealFocus < real.galleryRealFocus))
                real = s;
        for (const s of specs) {
            if (s === real) continue;
            const host = _hostOf(s);
            if (host) ringComponent.createObject(host);
            else console.warn("gallery: no focus-ring host for", s, s.galleryRing);
        }
        if (real) real.forceActiveFocus(Qt.TabFocusReason);
    }
    Timer {
        interval: 60; running: true
        onTriggered: { GalleryState.ready = true; focusTimer.start(); }
    }
    Timer {
        id: focusTimer; interval: 120
        onTriggered: {
            root._applyFocus();
            if (GalleryState.has("--print-size"))
                console.info("gallery-size", Math.ceil(root.width), Math.ceil(page.implicitHeight));
        }
    }

    // A column of sections, half the page wide (all of it with --section).
    component Col: ColumnLayout {
        Layout.alignment: Qt.AlignTop
        Layout.preferredWidth: root._colW
        Layout.maximumWidth: root._colW
        spacing: Theme.space48
    }

    Flickable {
        id: flick
        anchors.fill: parent
        contentWidth: width
        contentHeight: page.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height
        clip: true

        ColumnLayout {
            id: page
            width: flick.width
            spacing: 0

            GalleryHeader { margin: root._margin }

            ColumnLayout {
                Layout.leftMargin: root._margin
                Layout.rightMargin: root._margin
                Layout.topMargin: GalleryState.solo ? root._margin : Theme.space48
                Layout.bottomMargin: root._margin
                Layout.preferredWidth: root._contentW
                spacing: Theme.space48

                TokensSection {}

                RowLayout {
                    Layout.fillWidth: true
                    spacing: root._gap
                    Col {
                        visible: secButtons.shown || secToggles.shown || secBadges.shown || secLists.shown
                                 || secSurfaces.shown || secMenus.shown
                        ButtonsSection { id: secButtons }
                        TogglesSection { id: secToggles }
                        BadgesSection { id: secBadges }
                        ListsSection { id: secLists }
                        SurfacesSection { id: secSurfaces }
                        MenusSection { id: secMenus }
                    }
                    Col {
                        visible: secIconButtons.shown || secSliders.shown || secIcons.shown || secFields.shown
                                 || secTabs.shown || secFeedback.shown
                        IconButtonsSection { id: secIconButtons }
                        SlidersSection { id: secSliders }
                        IconsSection { id: secIcons }
                        FieldsSection { id: secFields }
                        TabsSection { id: secTabs }
                        FeedbackSection { id: secFeedback }
                    }
                }

                // Liquid set (design language v2).
                RowLayout {
                    Layout.fillWidth: true
                    spacing: root._gap
                    Col {
                        visible: secIconToggles.shown || secChips.shown || secDrawers.shown
                        IconTogglesSection { id: secIconToggles }
                        ChipsSection { id: secChips }
                        DrawersSection { id: secDrawers }
                    }
                    Col {
                        visible: secIslands.shown || secMorph.shown
                        IslandsSection { id: secIslands }
                        MorphSection { id: secMorph }
                    }
                }

                OverlaysSection {}
            }
        }
    }
}
