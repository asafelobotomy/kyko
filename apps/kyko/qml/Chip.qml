import QtQuick

// A tab or filter on the Plugins page, in the Preferences window's own colours: the choice is a
// solid accent fill with a frame, the pointer's is the same seen through (uQ's UqPick rule).
Rectangle {
    id: chip
    property string text
    property bool selected: false
    property bool small: false
    property color fg
    property color bg
    property color accent
    signal clicked()

    readonly property color frame: Qt.tint(accent, Qt.rgba(fg.r, fg.g, fg.b, 0.4))
    implicitWidth: label.implicitWidth + (small ? 18 : 24)
    implicitHeight: small ? 24 : 30
    radius: small ? height / 2 : 6
    color: selected ? accent
        : mouse.containsMouse ? Qt.rgba(accent.r, accent.g, accent.b, 0.22)
        : Qt.rgba(fg.r, fg.g, fg.b, small ? 0.06 : 0.08)
    border.width: selected || mouse.containsMouse ? 1 : 0
    border.color: selected ? frame : Qt.rgba(frame.r, frame.g, frame.b, 0.55)

    Text {
        id: label
        anchors.centerIn: parent
        textFormat: Text.PlainText
        text: chip.text
        color: chip.selected ? chip.bg : chip.fg
        font.pixelSize: chip.small ? 12 : 13
    }
    // Tab reaches it, Return or Space picks it.
    UqTapArea {
        id: mouse
        anchors.fill: parent
        name: chip.text
        onActivated: chip.clicked()
    }
}
