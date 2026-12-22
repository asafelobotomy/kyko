import QtCore
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Window
import QtQuick.Dialogs
import org.kyko.app

// kyko's Preferences (spec 2.6): an ordinary window over config.toml. Every change is written at
// once; the drop-down re-reads the file, so there is no Apply.
Window {
    id: root
    visible: true
    width: 820
    height: 600
    minimumWidth: 560
    minimumHeight: 380
    title: "kyko Preferences"

    function hex(v) { return "#" + ("000000" + v.toString(16)).slice(-6) }
    property color bg: hex(ctl.setting("background"))
    property color fg: hex(ctl.setting("foreground"))
    property color accent: hex(ctl.setting("accent"))
    // uQ's corner radius (ui.radius); rows take a share of it, as in the main window.
    readonly property int radius: ctl.setting("radius")
    readonly property color dim: Qt.rgba(fg.r, fg.g, fg.b, 0.6)
    readonly property color panel: Qt.rgba(fg.r, fg.g, fg.b, 0.08)
    color: bg
    palette.window: bg
    palette.windowText: fg
    palette.base: Qt.rgba(fg.r, fg.g, fg.b, 0.12)
    palette.text: fg
    palette.button: Qt.rgba(fg.r, fg.g, fg.b, 0.14)
    palette.buttonText: fg
    palette.highlight: accent
    palette.highlightedText: bg
    palette.mid: Qt.rgba(fg.r, fg.g, fg.b, 0.35)
    palette.dark: Qt.rgba(fg.r, fg.g, fg.b, 0.5)
    // The file dialog's bars and its picked row.
    palette.light: Qt.lighter(bg, 1.5)
    palette.midlight: Qt.lighter(bg, 1.3)
    palette.alternateBase: Qt.lighter(bg, 1.15)
    palette.placeholderText: Qt.rgba(fg.r, fg.g, fg.b, 0.6)

    // The settings pages, then Plugins (its own view, not a list of settings).
    property var pages: JSON.parse(ctl.prefsPages()).concat([{ id: "plugins", title: "Plugins", items: [] }])
    property int page: Math.max(0, pages.findIndex(p => p.id === ctl.prefsPage()))
    readonly property bool onPlugins: pages[page].id === "plugins"
    property var vals: ({})
    property var defaults: ({})
    // Marks the settings that are not at their default (uQ's one switch for all apps).
    readonly property bool markChanged: ctl.setting("highlight_changed") !== 0
    property string fileError: ""
    property string status: ""

    Controller { id: ctl; onLookChanged: root.dressBars() }
    readonly property var controller: ctl

    FileDialog {
        id: themeFile
        title: "A theme from kitty, Ghostty, Alacritty, Windows Terminal, iTerm2, base16 or Xresources"
        currentFolder: StandardPaths.writableLocation(StandardPaths.HomeLocation)
        onAccepted: {
            const why = ctl.importTheme(selectedFile.toString())
            root.status = why
            root.reload()
        }
    }

    function reload() {
        const v = JSON.parse(ctl.prefsValues())
        defaults = v.defaults
        vals = v.values
        fileError = v.error
    }
    // Writes one setting; shows why when it is refused and puts the shown value back.
    function save(key, value) {
        const why = ctl.prefsSet(key, JSON.stringify(value))
        status = why
        reload()
    }
    // A default in words, as its control shows it.
    function words(item, value) {
        if (item.type === "bool") return value ? "On" : "Off"
        if (item.type === "optint" && value === 0) return "theme"
        return value === "" ? (item.type === "key" ? "none" : "not set") : String(value)
    }
    // The scroll bars' colours are this window's, and their width and hiding uQ's.
    function dressBars() {
        Theme.tokens = {
            present: true, variant: bg.hslLightness < 0.5 ? "dark" : "light",
            colors: { bg: bg, surface: bg, text: fg, accent: accent, accent_text: bg },
            scrollbar: { size: ctl.setting("scroll_size"), autoHide: ctl.setting("scroll_hide") !== 0 }
        }
    }
    Component.onCompleted: { dressBars(); reload() }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        // ---- the pages ------------------------------------------------------------------
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 170
            color: root.panel
            ListView {
                id: sidebar
                anchors.fill: parent
                anchors.margins: 8
                spacing: 2
                model: root.pages
                ScrollBar.vertical: UqScrollBar {}
                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    width: sidebar.width - sidebar.ScrollBar.vertical.room
                    height: 34
                    radius: Math.round(root.radius * 0.6)
                    color: root.page === index ? root.accent : "transparent"
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        x: 12
                        textFormat: Text.PlainText
                        text: modelData.title
                        color: root.page === index ? root.bg : root.fg
                        font.pixelSize: 14
                    }
                    UqTapArea { anchors.fill: parent; name: modelData.title; onActivated: root.page = index }
                }
            }
        }

        // ---- one page -------------------------------------------------------------------
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.margins: 20
            spacing: 10

            RowLayout {
                visible: root.fileError.length > 0
                Layout.fillWidth: true
                Text {
                    id: fileErrorLine
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: "#fb4934"
                    textFormat: Text.PlainText
                    text: root.fileError + ". Fix the file by hand; changes here are refused until it parses."
                }
                UqCopy {
                    copyText: root.fileError
                }
            }

            PluginsPage {
                visible: root.onPlugins
                Layout.fillWidth: true
                Layout.fillHeight: true
                ctl: root.controller
                fg: root.fg
                dim: root.dim
                accent: root.accent
                bg: root.bg
                radiusBase: root.radius
            }

            // The Prompt page: how the prompt looks with what is set below, redrawn on each change.
            Rectangle {
                visible: root.pages[root.page].id === "prompt"
                Layout.fillWidth: true
                Layout.preferredHeight: visible ? promptPicture.implicitHeight + 24 : 0
                radius: Math.round(root.radius * 0.6)
                color: root.panel
                Text {
                    id: promptPicture
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 12
                    textFormat: Text.RichText
                    font.family: "monospace"
                    font.pixelSize: 14
                    lineHeight: 1.15
                    text: root.vals && parent.visible ? ctl.promptPreview() : ""
                }
            }

            Flickable {
                visible: !root.onPlugins
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentHeight: items.implicitHeight
                clip: true
                ScrollBar.vertical: UqScrollBar {}
                ColumnLayout {
                    id: items
                    x: 8
                    width: parent.width - 20
                    spacing: 16
                    Repeater {
                        model: root.pages[root.page].items
                        delegate: RowLayout {
                            id: row
                            required property var modelData
                            readonly property string key: modelData.key
                            readonly property var current: root.vals[key]
                            Layout.fillWidth: true
                            // A fixed row height keeps the rows where the test clicks, whatever the font;
                            // a help text that wraps past two lines makes its row taller.
                            Layout.preferredHeight: Math.max(40, implicitHeight)
                            spacing: 16
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2
                                Text {
                                    Layout.fillWidth: true
                                    textFormat: Text.PlainText
                                    text: row.modelData.label
                                    color: root.fg
                                    font.pixelSize: 14
                                }
                                Text {
                                    visible: row.modelData.help.length > 0
                                    Layout.fillWidth: true
                                    textFormat: Text.PlainText
                                    text: row.modelData.help
                                    color: root.dim
                                    wrapMode: Text.Wrap
                                    font.pixelSize: 12
                                }
                            }
                            UqChangedMark {
                                on: root.markChanged
                                changed: root.defaults[row.key] !== undefined && row.current !== root.defaults[row.key]
                                defaultText: root.words(row.modelData, root.defaults[row.key])
                                settingName: row.modelData.label
                                accent: root.accent
                                radius: Math.round(root.radius * 0.6)
                                onPutBack: root.save(row.key, root.defaults[row.key])
                            }
                            Loader {
                                Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
                                sourceComponent: {
                                    switch (row.modelData.type) {
                                    case "bool": return boolControl
                                    case "int": case "optint": return intControl
                                    case "choice": return choiceControl
                                    case "key": return keyControl
                                    default: return textControl
                                    }
                                }
                                property alias item_: row
                            }
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Text {
                    Layout.fillWidth: true
                    textFormat: Text.PlainText
                    text: root.status
                    color: "#fb4934"
                    wrapMode: Text.Wrap
                    elide: Text.ElideRight
                }
                // Appearance: colours from another terminal's theme file.
                Button {
                    visible: root.pages[root.page].id === "appearance"
                    text: "Import a theme file…"
                    onClicked: themeFile.open()
                }
                Button {
                    visible: !root.onPlugins
                    text: "Reset this page"
                    onClicked: {
                        root.status = ctl.prefsReset(root.pages[root.page].id)
                        root.reload()
                    }
                }
            }
        }
    }

    // ---- the controls: each reads `item_.current` and saves through `root.save` ------------
    Component {
        id: boolControl
        Switch {
            checked: item_.current === true
            onToggled: root.save(item_.key, checked)
        }
    }
    Component {
        id: intControl
        SpinBox {
            readonly property bool optional: item_.modelData.type === "optint"
            editable: true
            from: optional ? 0 : item_.modelData.min
            to: item_.modelData.max
            value: item_.current
            // An optional number is 0 (follow the theme) or in range: step over the gap.
            textFromValue: function (v) { return optional && v === 0 ? "theme" : v }
            valueFromText: function (t) { return optional && t === "theme" ? 0 : Number(t) }
            onValueModified: {
                if (optional && value > 0 && value < item_.modelData.min)
                    value = item_.current === 0 ? item_.modelData.min : 0
                root.save(item_.key, value)
            }
        }
    }
    Component {
        id: choiceControl
        ComboBox {
            model: item_.modelData.options
            currentIndex: model.indexOf(item_.current)
            onActivated: root.save(item_.key, model[currentIndex])
        }
    }
    Component {
        id: textControl
        TextField {
            implicitWidth: 200
            text: item_.current
            // Empty follows the theme: show the font that is in use.
            placeholderText: item_.key === "terminal.font" ? (root.vals["terminal.font_now"] || "") : ""
            placeholderTextColor: root.dim
            onEditingFinished: root.save(item_.key, text)
        }
    }
    // A key: click, then press the sequence. Esc cancels, Backspace clears.
    Component {
        id: keyControl
        Button {
            id: capture
            property bool listening: false
            implicitWidth: 200
            text: listening ? "Press a key…" : (item_.current === "" ? "none" : item_.current)
            onClicked: { listening = true; forceActiveFocus() }
            onActiveFocusChanged: if (!activeFocus) listening = false
            Keys.onPressed: function (e) {
                if (!listening) return
                e.accepted = true
                if (e.modifiers === Qt.NoModifier && e.key === Qt.Key_Escape) {
                    listening = false
                    return
                }
                const seq = e.modifiers === Qt.NoModifier && e.key === Qt.Key_Backspace
                    ? "" : ctl.prefsKey(e.key, e.modifiers, e.text)
                // Only a modifier so far: keep waiting.
                if (seq === "" && e.key !== Qt.Key_Backspace) return
                listening = false
                root.save(item_.key, seq)
            }
        }
    }
}
