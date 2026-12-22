// Ctrl+Space at a prompt: what the word being typed could be (files, programs, subcommands,
// flags), each with what it is, under the cursor. Part of Workspace.qml, filling it so a click
// elsewhere closes it.
import QtQuick
import org.kyko.app

Item {
    id: menu

    // The workspace (Workspace.qml): its colours, controller and helpers.
    property var host
    property bool open: false
    property var items: []
    property string word: ""
    property int current: 0
    // The rows shown at once; the list scrolls past them.
    readonly property int shown: 10
    property int first: 0
    anchors.fill: parent
    visible: open
    z: 11

    // Opens under the cell at (x, y) of `grid` (the focused pane's grid), kept inside the window.
    function openAt(grid) {
        var m = JSON.parse(menu.host.ctl.completeItems())
        if (!m.items || m.items.length === 0) return
        items = m.items
        word = m.word
        current = 0
        first = 0
        open = true
        var p = grid.mapToItem(menu, m.x, m.y)
        box.x = Math.max(4, Math.min(p.x, menu.width - box.width - 4))
        // Below the line when it fits, else above it.
        var below = p.y + 2
        var above = p.y - (m.ch || 16) - box.height - 2
        box.y = below + box.height <= menu.height - 4 ? below : Math.max(4, above)
        box.forceActiveFocus()
    }
    function close(index) {
        open = false
        menu.host.ctl.completeDone(index)
        menu.host.focusPane()
    }
    function move(by) {
        current = Math.max(0, Math.min(items.length - 1, current + by))
        if (current < first) first = current
        if (current >= first + shown) first = current - shown + 1
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: menu.close(-1)
    }
    Rectangle {
        id: box
        width: Math.min(menu.width - 8, 520)
        height: col.implicitHeight + 12
        radius: menu.host.r(0.8)
        color: menu.host.bg
        border.width: 1
        border.color: menu.host.dim
        Keys.onEscapePressed: menu.close(-1)
        Keys.onUpPressed: menu.move(-1)
        Keys.onDownPressed: menu.move(1)
        Keys.onReturnPressed: menu.close(menu.current)
        Keys.onEnterPressed: menu.close(menu.current)
        Keys.onTabPressed: menu.close(menu.current)
        Keys.onPressed: function (event) {
            if (event.key === Qt.Key_PageDown) { menu.move(menu.shown); event.accepted = true }
            else if (event.key === Qt.Key_PageUp) { menu.move(-menu.shown); event.accepted = true }
            else if (event.key !== Qt.Key_Shift && event.key !== Qt.Key_Control) {
                // Any other key: back to typing.
                menu.close(-1)
            }
        }
        MouseArea { anchors.fill: parent }
        WheelHandler {
            onWheel: function (event) {
                var step = event.angleDelta.y < 0 ? 1 : -1
                menu.first = Math.max(0, Math.min(menu.items.length - menu.shown, menu.first + step))
            }
        }
        Column {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 6
            Repeater {
                model: menu.items.slice(menu.first, menu.first + menu.shown)
                UqPick {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property int at: menu.first + index
                    width: col.width
                    height: 26
                    selected: at === menu.current
                    hovered: mouse.containsMouse
                    focused: false
                    Text {
                        id: name
                        anchors.left: parent.left
                        anchors.leftMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, parent.width * 0.55)
                        elide: Text.ElideMiddle
                        color: row.ink
                        font.family: Theme.fontMono
                        font.pixelSize: 13
                        textFormat: Text.PlainText
                        text: row.modelData.word
                    }
                    Text {
                        anchors.left: name.right
                        anchors.leftMargin: 14
                        anchors.right: parent.right
                        anchors.rightMargin: 8
                        anchors.verticalCenter: parent.verticalCenter
                        horizontalAlignment: Text.AlignRight
                        elide: Text.ElideRight
                        color: row.inkMuted
                        font.pixelSize: 12
                        textFormat: Text.PlainText
                        text: row.modelData.about
                    }
// uq-nav: Up/Down, Return or Tab pick a suggestion (Keys above)
                    MouseArea {
                        id: mouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: menu.close(row.at)
                    }
                }
            }
            Text {
                visible: menu.items.length > menu.shown
                anchors.right: parent.right
                anchors.rightMargin: 8
                color: menu.host.fg
                opacity: 0.6
                font.pixelSize: 11
                textFormat: Text.PlainText
                text: (menu.current + 1) + " of " + menu.items.length
            }
        }
    }
}
