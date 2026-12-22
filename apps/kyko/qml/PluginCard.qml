import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import org.kyko.app

// One chosen plugin on the Plugins page: where it comes from, and how it runs in each shell
// (the user's own shell first).
Rectangle {
    id: card
    required property var plugin
    required property string shell
    required property bool first
    required property bool last
    property bool busy: false
    property color fg: Theme.text
    property color dim: Theme.textMuted
    property color accent: Theme.accent
    property int radiusBase: Theme.radius
    signal act(var words)

    implicitHeight: col.implicitHeight + 24
    radius: Math.round(radiusBase * 0.6)
    color: Qt.rgba(fg.r, fg.g, fg.b, plugin.enabled ? 0.07 : 0.035)
    border.color: Qt.rgba(fg.r, fg.g, fg.b, 0.12)

    // What each kind of answer looks like: a mark and its colour.
    function mark(how) {
        switch (how) {
        case "as-is": case "tool": return { glyph: "●", color: Theme.success }
        case "carried": return { glyph: "◐", color: card.accent }
        case "missing": return { glyph: "!", color: Theme.warning }
        default: return { glyph: "○", color: card.dim }
        }
    }
    readonly property var order: [shell].concat(["bash", "zsh", "fish"].filter(s => s !== shell))

    ColumnLayout {
        id: col
        anchors.fill: parent
        anchors.margins: 12
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                textFormat: Text.PlainText
                text: card.plugin.name
                color: card.fg
                font.pixelSize: 15
                font.bold: true
                opacity: card.plugin.enabled ? 1 : 0.6
            }
            Rectangle {
                radius: height / 2
                color: Qt.rgba(card.accent.r, card.accent.g, card.accent.b, 0.18)
                implicitWidth: worldText.implicitWidth + 14
                implicitHeight: worldText.implicitHeight + 4
                Text {
                    id: worldText
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: card.plugin.world
                    color: card.fg
                    font.pixelSize: 11
                }
            }
            Text {
                Layout.fillWidth: true
                textFormat: Text.PlainText
                text: card.plugin.source
                color: card.dim
                font.pixelSize: 12
                font.family: Theme.fontMono
                elide: Text.ElideMiddle
            }
            Switch {
                objectName: "pluginSwitch_" + card.plugin.id
                checked: card.plugin.enabled
                enabled: !card.busy
                onToggled: card.act([checked ? "on" : "off", card.plugin.id])
                ToolTip.visible: hovered
                ToolTip.text: checked ? "Turn off" : "Turn on"
            }
        }
        Text {
            visible: card.plugin.about.length > 0
            Layout.fillWidth: true
            textFormat: Text.PlainText
            text: card.plugin.about
            color: card.dim
            font.pixelSize: 12
            wrapMode: Text.Wrap
        }
        Repeater {
            model: card.order
            delegate: RowLayout {
                required property string modelData
                required property int index
                readonly property var st: card.plugin.shells[modelData]
                readonly property var m: card.mark(st.how)
                Layout.fillWidth: true
                spacing: 8
                Text {
                    textFormat: Text.PlainText
                    text: m.glyph
                    color: m.color
                    font.pixelSize: 13
                    Layout.preferredWidth: 14
                    horizontalAlignment: Text.AlignHCenter
                }
                Text {
                    textFormat: Text.PlainText
                    text: modelData + (index === 0 ? " (yours)" : "")
                    color: card.fg
                    font.pixelSize: 12
                    font.bold: index === 0
                    Layout.preferredWidth: 78
                }
                Text {
                    Layout.fillWidth: true
                    textFormat: Text.PlainText
                    text: st.text
                    color: st.how === "missing" ? Theme.warning : card.fg
                    opacity: st.how === "none" || st.how === "instead" || st.how === "off" ? 0.65 : 0.9
                    font.pixelSize: 12
                    wrapMode: Text.Wrap
                }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: 2
            spacing: 6
            Item { Layout.fillWidth: true }
            Button {
                text: "Load earlier"
                enabled: !card.first && !card.busy
                onClicked: card.act(["up", card.plugin.id])
            }
            Button {
                text: "Load later"
                enabled: !card.last && !card.busy
                onClicked: card.act(["down", card.plugin.id])
            }
            Button {
                objectName: "pluginRemove_" + card.plugin.id
                text: "Remove"
                enabled: !card.busy
                onClicked: card.act(["remove", card.plugin.id])
            }
        }
    }
}
