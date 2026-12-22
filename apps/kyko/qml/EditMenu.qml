// The edit menu: a right click on a pane (Shift+right-click where the program takes clicks),
// the Menu key or Shift+F10. Part of Workspace.qml, filling it so a click elsewhere closes it.
import QtQuick
import org.kyko.app

Item {
    id: menu

    // The workspace (Workspace.qml): its colours, controller and helpers.
    property var host
    property bool open: false
    property bool selection: false
    property var shortcuts: ({})
    anchors.fill: parent
    visible: open
    z: 11

    // Opens with its corner at (x, y) of the workspace, kept inside it.
    function openAt(x, y) {
        selection = menu.host.ctl.hasSelection()
        shortcuts = JSON.parse(menu.host.ctl.prefsValues()).values || {}
        open = true
        box.x = Math.max(4, Math.min(x, menu.width - box.width - 4))
        box.y = Math.max(4, Math.min(y, menu.height - box.height - 4))
        box.forceActiveFocus()
    }
    function close() {
        open = false
        menu.host.focusPane()
    }
    function run(op) {
        close()
        if (op === "search") menu.host.ctl.action("search")
        else menu.host.ctl.edit(op)
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: menu.close()
    }
    Rectangle {
        id: box
        width: 230
        height: col.implicitHeight + 12
        radius: menu.host.r(0.8)
        color: menu.host.bg
        border.width: 1
        border.color: menu.host.dim
        Keys.onEscapePressed: menu.close()
        MouseArea { anchors.fill: parent }
        Column {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 6
            Repeater {
                model: [
                    { icon: "cut", op: "cut", label: "Cut", key: "keys.cut" },
                    { icon: "copy", op: "copy", label: "Copy", key: "keys.copy", needs: true },
                    { icon: "paste", op: "paste", label: "Paste", key: "keys.paste" },
                    { sep: true },
                    { icon: "select-all", op: "select_all", label: "Select all" },
                    { icon: "copy-all", op: "copy_all", label: "Copy all", key: "keys.copy_all" },
                    { icon: "export", op: "export", label: "Export…", key: "keys.export" },
                    { sep: true },
                    { icon: "search", op: "search", label: "Find…", key: "keys.search" }
                ]
                delegate: Item {
                    id: row
                    required property var modelData
                    readonly property bool enabledItem: !modelData.needs || menu.selection
                    width: col.width
                    height: modelData.sep ? 9 : 30
                    Rectangle {
                        visible: row.modelData.sep === true
                        anchors.centerIn: parent
                        width: parent.width - 8
                        height: 1
                        color: menu.host.dim
                    }
                    Rectangle {
                        visible: !row.modelData.sep
                        anchors.fill: parent
                        radius: menu.host.r(0.5)
                        color: rh.hovered && row.enabledItem ? Qt.rgba(menu.host.fg.r, menu.host.fg.g, menu.host.fg.b, 0.14) : "transparent"
                        opacity: row.enabledItem ? 1 : 0.4
                        HoverHandler { id: rh }
                        EditIcon {
                            anchors.left: parent.left
                            anchors.leftMargin: 8
                            anchors.verticalCenter: parent.verticalCenter
                            name: row.modelData.icon || ""
                            color: menu.host.fg
                            size: 16
                        }
                        Text {
                            anchors.left: parent.left
                            anchors.leftMargin: 34
                            anchors.verticalCenter: parent.verticalCenter
                            color: menu.host.fg
                            font.pixelSize: 13
                            textFormat: Text.PlainText
                            text: row.modelData.label || ""
                        }
                        Text {
                            anchors.right: parent.right
                            anchors.rightMargin: 8
                            anchors.verticalCenter: parent.verticalCenter
                            color: menu.host.fg
                            opacity: 0.55
                            font.pixelSize: 12
                            textFormat: Text.PlainText
                            text: row.modelData.key ? (menu.shortcuts[row.modelData.key] || "") : ""
                        }
// uq-nav: the terminal keeps Tab for the shell, so the keyboard's way is kyko's own shortcut: each row shows its own shortcut beside it, and the command palette runs any of them
                        MouseArea {
                            anchors.fill: parent
                            enabled: row.enabledItem
                            onClicked: menu.run(row.modelData.op)
                        }
                    }
                }
            }
        }
    }
}
