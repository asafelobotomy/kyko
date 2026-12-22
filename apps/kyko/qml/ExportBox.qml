// Export: saves everything in the focused pane (scrollback and screen) to a text file. Part of
// Workspace.qml; the window opens it on Ctrl+Shift+S, the edit menu or the edit button.
import QtQuick
import org.kyko.app

Rectangle {
    id: box

    // The workspace (Workspace.qml): its colours, controller and helpers.
    property var host
    property bool open: false
    property string error: ""
    visible: open
    z: 10
    anchors.centerIn: parent
    width: Math.min(parent.width - 32, 460)
    height: col.implicitHeight + 28
    radius: box.host.radius
    color: box.host.bg
    border.width: 1
    border.color: box.host.accent

    function show() {
        error = ""
        field.text = box.host.ctl.exportPath()
        open = true
        field.forceActiveFocus()
        // The name is picked, so typing replaces it and the folder stays.
        var slash = field.text.lastIndexOf("/")
        var dot = field.text.lastIndexOf(".")
        field.select(slash + 1, dot > slash ? dot : field.text.length)
    }
    function save() {
        var said = box.host.ctl.exportTo(field.text)
        if (said.indexOf("Saved") === 0) {
            open = false
            box.host.toast(said)
            box.host.focusPane()
        } else error = said
    }
    function cancel() {
        open = false
        box.host.focusPane()
    }
    MouseArea { anchors.fill: parent }
    Column {
        id: col
        anchors.centerIn: parent
        width: parent.width - 28
        spacing: 10
        Row {
            spacing: 8
            EditIcon { name: "export"; color: box.host.fg; size: 18 }
            Text {
                color: box.host.fg
                font.pixelSize: 14
                font.bold: true
                text: "Export this pane to a text file"
            }
        }
        Rectangle {
            width: parent.width
            height: 30
            radius: box.host.r(0.5)
            color: box.host.dim
            TextInput {
                id: field
                anchors.fill: parent
                anchors.leftMargin: 8
                anchors.rightMargin: 8
                verticalAlignment: TextInput.AlignVCenter
                color: box.host.fg
                selectionColor: box.host.accent
                selectedTextColor: box.host.bg
                font.pixelSize: 13
                clip: true
                Keys.onReturnPressed: box.save()
                Keys.onEnterPressed: box.save()
                Keys.onEscapePressed: box.cancel()
            }
        }
        Row {
            visible: box.error.length > 0
            width: parent.width
            spacing: 6
            Text {
                width: parent.width - errorCopy.width - parent.spacing
                wrapMode: Text.Wrap
                color: "#e5534b"
                font.pixelSize: 12
                textFormat: Text.PlainText
                text: box.error
            }
            UqCopy {
                id: errorCopy
                ink: box.host.fg
                copyText: box.error
            }
        }
        Row {
            spacing: 8
            anchors.right: parent.right
            Repeater {
                model: [{ label: "Cancel", yes: false }, { label: "Save", yes: true }]
                delegate: Rectangle {
                    required property var modelData
                    width: 90
                    height: 28
                    radius: box.host.r(0.8)
                    color: modelData.yes ? box.host.accent : box.host.dim
                    Text {
                        anchors.centerIn: parent
                        color: parent.modelData.yes ? box.host.bg : box.host.fg
                        font.pixelSize: 13
                        textFormat: Text.PlainText
                        text: parent.modelData.label
                    }
// uq-nav: Return saves, Escape cancels (Keys above)
                    MouseArea {
                        anchors.fill: parent
                        onClicked: parent.modelData.yes ? box.save() : box.cancel()
                    }
                }
            }
        }
    }
}
