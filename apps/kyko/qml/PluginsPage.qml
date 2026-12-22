import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import org.kyko.app

// Preferences › Plugins: plugins from any shell's world (oh-my-zsh, zsh, Fisher, bash-it, any
// git repository, tools like zoxide), loaded in every tab. In a shell a plugin was not written
// for, kyko carries over its aliases, settings and commands; each card says what made it.
ColumnLayout {
    id: page
    required property var ctl
    property color fg: Theme.text
    property color dim: Theme.textMuted
    property color accent: Theme.accent
    property color bg: Theme.bg
    property int radiusBase: Theme.radius
    spacing: 10

    property var st: ({ shell: "", error: "", plugins: [], catalog: [] })
    property bool busy: false
    property string status: ""
    property bool statusBad: false
    property int tab: 0
    property string world: "all"

    function reload() { st = JSON.parse(ctl.pluginsState()) }
    // A change: runs `kyko plugins <words> --json` in the background.
    function run(words, saying) {
        const why = ctl.pluginsStart(JSON.stringify(words))
        if (why.length > 0) {
            status = why
            statusBad = true
            return
        }
        busy = true
        status = saying
        statusBad = false
        poll.start()
    }
    Component.onCompleted: reload()

    Timer {
        id: poll
        interval: 200
        repeat: true
        onTriggered: {
            const r = JSON.parse(page.ctl.pluginsPoll())
            if (r.busy)
                return
            stop()
            page.busy = false
            page.statusBad = r.ok === false
            page.status = r.ok === false ? r.error : (r.message || "")
            page.reload()
        }
    }

    Text {
        Layout.fillWidth: true
        text: "Plugins from any shell"
        color: page.fg
        font.pixelSize: 18
        font.bold: true
    }
    Text {
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        color: page.dim
        font.pixelSize: 12
        text: "Pick favourites from oh-my-zsh, zsh, Fisher and bash-it, or any git repository. "
            + "Each runs as written in its own shell; in your other shells kyko carries over its "
            + "aliases, settings and commands. New tabs load them. Plugins run as you: add only ones you trust."
            + (page.st.shell ? " Your shell is " + page.st.shell + "." : "")
    }

    // ---- add any plugin by name or address ----------------------------------------------
    RowLayout {
        Layout.fillWidth: true
        spacing: 8
        TextField {
            id: addField
            objectName: "pluginAddField"
            Layout.fillWidth: true
            placeholderText: "omz:git, owner/repo, a git address or a folder"
            placeholderTextColor: page.dim
            enabled: !page.busy
            onAccepted: addButton.clicked()
        }
        Button {
            id: addButton
            text: "Add"
            enabled: !page.busy && addField.text.trim().length > 0
            onClicked: {
                const s = addField.text.trim()
                page.run(["add", s], "Fetching " + s + "…")
                addField.text = ""
            }
        }
        Button {
            text: "Update all"
            enabled: !page.busy && page.st.plugins.length > 0
            onClicked: page.run(["update"], "Updating plugins…")
        }
    }
    // Always takes its line, so nothing below moves when a message comes and goes.
    RowLayout {
        Layout.fillWidth: true
        Layout.preferredHeight: 22
        BusyIndicator {
            visible: page.busy
            running: page.busy
            Layout.preferredWidth: 20
            Layout.preferredHeight: 20
        }
        Text {
            id: statusLine
            Layout.fillWidth: true
            textFormat: Text.PlainText
            text: page.st.error.length > 0 ? page.st.error : page.status
            color: page.statusBad || page.st.error.length > 0 ? Theme.error : page.dim
            wrapMode: Text.Wrap
            font.pixelSize: 12
        }
        UqCopy {
            visible: page.statusBad || page.st.error.length > 0
            copyText: statusLine.text
        }
    }

    // ---- yours / find more ----------------------------------------------------------------
    RowLayout {
        spacing: 6
        Repeater {
            model: ["Yours (" + page.st.plugins.length + ")", "Find more"]
            delegate: Chip {
                required property string modelData
                required property int index
                objectName: "pluginsTab" + index
                text: modelData
                selected: page.tab === index
                fg: page.fg
                accent: page.accent
                bg: page.bg
                onClicked: page.tab = index
            }
        }
        Item { Layout.fillWidth: true }
        TextField {
            id: search
            visible: page.tab === 1
            implicitWidth: 180
            placeholderText: "Search"
            placeholderTextColor: page.dim
        }
    }
    RowLayout {
        visible: page.tab === 1
        spacing: 6
        Repeater {
            model: ["all", "oh-my-zsh", "zsh", "fish", "bash", "any shell"]
            delegate: Chip {
                required property string modelData
                text: modelData === "all" ? "All" : modelData
                small: true
                selected: page.world === modelData
                fg: page.fg
                accent: page.accent
                bg: page.bg
                onClicked: page.world = modelData
            }
        }
    }

    Flickable {
        id: scroller
        Layout.fillWidth: true
        Layout.fillHeight: true
        contentHeight: lists.implicitHeight
        clip: true
        ScrollBar.vertical: UqScrollBar {}
        ColumnLayout {
            id: lists
            width: scroller.width - Math.max(12, scroller.ScrollBar.vertical.room)
            spacing: 8
            Text {
                visible: page.tab === 0 && page.st.plugins.length === 0
                Layout.fillWidth: true
                Layout.topMargin: 20
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                color: page.dim
                text: "No plugins yet. Find favourites under Find more, or type one above."
            }
            Repeater {
                model: page.tab === 0 ? page.st.plugins : []
                delegate: PluginCard {
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    plugin: modelData
                    shell: page.st.shell || "bash"
                    first: index === 0
                    last: index === page.st.plugins.length - 1
                    busy: page.busy
                    fg: page.fg
                    dim: page.dim
                    accent: page.accent
                    radiusBase: page.radiusBase
                    onAct: words => page.run(words, "Saving…")
                }
            }
            Repeater {
                model: page.tab === 1 ? page.st.catalog.filter(c =>
                    (page.world === "all" || c.world === page.world)
                    && (search.text.length === 0
                        || (c.name + " " + c.about + " " + c.source).toLowerCase()
                            .indexOf(search.text.toLowerCase()) >= 0)) : []
                delegate: CatalogRow {
                    required property var modelData
                    Layout.fillWidth: true
                    item: modelData
                    busy: page.busy
                    fg: page.fg
                    dim: page.dim
                    accent: page.accent
                    radiusBase: page.radiusBase
                    onAdd: source => page.run(["add", source], "Fetching " + modelData.name + "…")
                }
            }
        }
    }
}
