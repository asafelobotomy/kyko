import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import org.kyko.app

// One plugin in the catalog on the Plugins page, with its Add button.
Rectangle {
    id: row
    required property var item
    property bool busy: false
    property color fg: Theme.text
    property color dim: Theme.textMuted
    property color accent: Theme.accent
    property int radiusBase: Theme.radius
    signal add(string source)

    implicitHeight: lay.implicitHeight + 16
    radius: Math.round(radiusBase * 0.6)
    color: hover.hovered ? Qt.rgba(fg.r, fg.g, fg.b, 0.07) : "transparent"
    HoverHandler { id: hover }

    RowLayout {
        id: lay
        anchors.fill: parent
        anchors.margins: 8
        spacing: 12
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            RowLayout {
                spacing: 8
                Text {
                    text: row.item.name
                    color: row.fg
                    font.pixelSize: 14
                    font.bold: true
                }
                Rectangle {
                    radius: height / 2
                    color: Qt.rgba(row.accent.r, row.accent.g, row.accent.b, 0.18)
                    implicitWidth: w.implicitWidth + 14
                    implicitHeight: w.implicitHeight + 4
                    Text {
                        id: w
                        anchors.centerIn: parent
                        text: row.item.world
                        color: row.fg
                        font.pixelSize: 11
                    }
                }
                Text {
                    text: row.item.source
                    color: row.dim
                    font.pixelSize: 11
                    font.family: Theme.fontMono
                }
            }
            Text {
                Layout.fillWidth: true
                text: row.item.about
                color: row.dim
                font.pixelSize: 12
                wrapMode: Text.Wrap
            }
            Text {
                visible: !row.item.installed
                text: "Needs the " + row.item.package + " package"
                color: Theme.warning
                font.pixelSize: 11
            }
        }
        Button {
            objectName: "catalogAdd_" + row.item.id
            text: row.item.added ? "Added" : "Add"
            enabled: !row.item.added && !row.busy
            onClicked: row.add(row.item.source)
        }
    }
}
