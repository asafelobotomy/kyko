// uq-nav 1.0.1
// The keyboard's mark, in uQ's shell and its apps: an accent frame around whatever the keyboard
// (or a controller, which uQ turns into keys) is on. Vendor it unchanged and register it in the
// QML module that uses it. With a Theme singleton (a UqThemeBase) in that module it takes
// Theme.accent and Theme.radiusControl; without one (a Kirigami app) the system palette's
// highlight, which on uQ is uQ's accent.
//
//     Rectangle { id: card; activeFocusOnTab: true; UqFocusRing {} }
//     UqFocusRing { target: row; shown: row.activeFocus && !row.hovered }
//
// Put it inside the item it marks (or beside it, with `target`). It draws nothing else and
// takes no input, so it can sit over anything.
import QtQuick

Rectangle {
    id: ring

    // What it marks: the item it sits in, or a sibling.
    property Item target: parent
    // When it shows: while the target has the keyboard.
    property bool shown: !!target && target.activeFocus
    // How far outside the target it is drawn (negative: inside).
    property real inset: 2
    // Its colour and the target's corner radius.
    property color ringColor: themed ? Theme.accent : system.highlight
    property real targetRadius: themed ? Theme.radiusControl : 4

    readonly property bool themed: typeof Theme !== "undefined" && !!Theme && Theme.accent !== undefined

    anchors.fill: target
    anchors.margins: -inset
    radius: targetRadius + Math.max(0, inset)
    color: "transparent"
    border.color: ringColor
    border.width: 2
    visible: shown
    z: 100
    antialiasing: true

    SystemPalette { id: system }
}
