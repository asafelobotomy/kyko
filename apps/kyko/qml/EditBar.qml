// The edit buttons on the tab bar (terminal.edit_buttons): Cut, Copy, Paste, Copy all and
// Export for the focused pane. Part of TabStrip.qml.
import QtQuick
import org.kyko.app

Row {
    id: edits

    // The workspace (Workspace.qml): its colours, controller and helpers.
    property var host
    spacing: 2

    Repeater {
        model: [
            { icon: "cut", op: "cut", tip: "Cut from the command line" },
            { icon: "copy", op: "copy", tip: "Copy the selection" },
            { icon: "paste", op: "paste", tip: "Paste" },
            { icon: "copy-all", op: "copy_all", tip: "Copy all" },
            { icon: "export", op: "export", tip: "Export to a file" }
        ]
        delegate: Rectangle {
            id: btn
            required property var modelData
            width: 26
            height: 26
            radius: edits.host.r(0.8)
            color: bh.hovered ? Qt.rgba(edits.host.fg.r, edits.host.fg.g, edits.host.fg.b, 0.2) : "transparent"
            Accessible.role: Accessible.Button
            Accessible.name: btn.modelData.tip
            HoverHandler {
                id: bh
                onHoveredChanged: {
                    tipTimer.done = false
                    if (hovered) tipTimer.restart(); else tipTimer.stop()
                }
            }
            EditIcon {
                anchors.centerIn: parent
                name: btn.modelData.icon
                color: edits.host.fg
                size: 16
            }
// uq-nav: the terminal keeps Tab for the shell, so the keyboard's way is kyko's own shortcut: each edit button has its own (Copy, Paste, Cut, Copy all, Export; Preferences › Keys), and the command palette runs any of them
            MouseArea {
                anchors.fill: parent
                onClicked: {
                    edits.host.focusPane()
                    edits.host.ctl.edit(btn.modelData.op)
                }
            }
            // The button's name, after a moment's hover.
            Rectangle {
                visible: bh.hovered && tipTimer.done
                z: 20
                anchors.top: edits.host.tabsBottom ? undefined : parent.bottom
                anchors.bottom: edits.host.tabsBottom ? parent.top : undefined
                anchors.margins: 4
                anchors.right: parent.right
                width: tipText.implicitWidth + 12
                height: tipText.implicitHeight + 8
                radius: edits.host.r(0.5)
                color: edits.host.bg
                border.width: 1
                border.color: edits.host.dim
                Text {
                    id: tipText
                    anchors.centerIn: parent
                    color: edits.host.fg
                    font.pixelSize: 12
                    textFormat: Text.PlainText
                    text: btn.modelData.tip
                }
            }
            Timer {
                id: tipTimer
                property bool done: false
                interval: 600
                onTriggered: done = true
            }
        }
    }
}
