// uq-nav 1.0.0
// A MouseArea the keyboard and a controller can use too, in uQ's shell and its apps. Tab and
// Shift+Tab reach it, Return, Enter or Space does what a click does, and the Menu key or
// Shift+F10 does what a right-click does; while the keyboard is on it, a UqFocusRing shows.
// A controller drives it through uQ (the d-pad, A and B are arrows, Return and Escape; the
// shoulder buttons are Shift+Tab and Tab). Vendor it unchanged next to UqFocusRing.qml and
// register both in the QML module that uses them (a Theme singleton there is optional).
//
//     UqTapArea { anchors.fill: parent; name: "Open " + model.title; onActivated: open() }
//
// Use `onActivated` (click, Return, Enter, Space, a screen reader's press) and `onMenuRequested`
// (right-click when `menu` is on, Menu, Shift+F10) in place of `onClicked`.
import QtQuick

MouseArea {
    id: tap

    // What it does, for screen readers ("Open Downloads"). Also its tooltip text if the app shows one.
    property string name: ""
    // false: the pointer only (something around it already takes the keys for it).
    property bool keys: true
    // On: a right-click, the Menu key and Shift+F10 send menuRequested().
    property bool menu: false
    // On: a click also gives it the keyboard (a list row that then moves with the arrows).
    property bool focusOnPress: false
    // false: draw no ring (the app marks keyboard focus itself, e.g. with UqPick's `focused`).
    property bool ring: true
    // How far outside it the ring is drawn.
    property real ringInset: 2
    // The keyboard is on it, and it got there by the keyboard (not by a click).
    readonly property bool keyFocus: activeFocus && !tap.byPointer

    // Set by a press, cleared by a key: whether the ring should stay hidden.
    property bool byPointer: false

    // A click, Return, Enter, Space or a screen reader's press.
    signal activated()
    // A right-click (with `menu`), the Menu key or Shift+F10.
    signal menuRequested()

    activeFocusOnTab: keys && enabled && visible
    hoverEnabled: true
    cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
    acceptedButtons: menu ? (Qt.LeftButton | Qt.RightButton) : Qt.LeftButton

    Accessible.role: Accessible.Button
    Accessible.name: name
    Accessible.focusable: keys
    Accessible.onPressAction: tap.activated()

    onPressed: {
        tap.byPointer = true;
        if (tap.focusOnPress)
            tap.forceActiveFocus(Qt.MouseFocusReason);
    }
    onActiveFocusChanged: {
        if (activeFocus && !pressed)
            tap.byPointer = false;
    }
    onClicked: mouse => {
        if (mouse.button === Qt.RightButton)
            tap.menuRequested();
        else
            tap.activated();
    }
    Keys.onPressed: ev => {
        tap.byPointer = false;
        const go = ev.key === Qt.Key_Return || ev.key === Qt.Key_Enter
            || ev.key === Qt.Key_Space || ev.key === Qt.Key_Select;
        const asksMenu = ev.key === Qt.Key_Menu || (ev.key === Qt.Key_F10 && (ev.modifiers & Qt.ShiftModifier));
        const plain = (ev.modifiers & ~Qt.KeypadModifier) === Qt.NoModifier;
        if (go && plain) {
            ev.accepted = true;
            if (!ev.isAutoRepeat)
                tap.activated();
        } else if (asksMenu && tap.menu) {
            ev.accepted = true;
            tap.menuRequested();
        }
    }

    UqFocusRing {
        target: tap
        inset: tap.ringInset
        shown: tap.ring && tap.keyFocus
    }
}
