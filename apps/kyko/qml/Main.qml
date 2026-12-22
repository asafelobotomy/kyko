import QtQuick
import QtQuick.Window
import org.kyko.app

Window {
    id: root
    readonly property int pad: ctl.setting("padding")
    visible: true
    color: "#282828"
    function hex(v) { return "#" + ("000000" + v.toString(16)).slice(-6) }
    // The theme's background at `window.opacity_pct`.
    function backdrop() {
        const c = Qt.color(hex(ctl.setting("background")))
        return Qt.rgba(c.r, c.g, c.b, Math.max(30, Math.min(100, ctl.setting("opacity_pct"))) / 100)
    }
    Controller {
        id: ctl
        // Follows the theme: the background the grids draw on.
        onLookChanged: {
            root.color = root.backdrop()
            picture.path = ctl.backgroundImage()
            picture.strength = ctl.setting("background_image_pct") / 100
        }
        // The last tab closed: a windowed kyko has nothing left to show.
        onCommand: function (code) { if (code === 3) Qt.quit() }
    }
    title: ctl.fixedTitle().length > 0 ? ctl.fixedTitle()
           : ws.title.length > 0 ? "kyko: " + ws.title : "kyko"

    // `window.background_image`, over the theme's colour, under the panes (which leave their
    // default background to this).
    Image {
        id: picture
        anchors.fill: parent
        property string path: ctl.backgroundImage()
        property real strength: ctl.setting("background_image_pct") / 100
        visible: path.length > 0
        source: visible ? "file://" + path : ""
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        opacity: strength * Math.max(30, Math.min(100, ctl.setting("opacity_pct"))) / 100
    }

    Workspace {
        id: ws
        ctl: ctl
        anchors.fill: parent
        anchors.margins: root.pad
    }

    // The first size: 100 columns by 28 rows of the first pane, under the tab bar.
    Component.onCompleted: {
        color = backdrop()
        const probe = Qt.createQmlObject('import org.kyko.app; GridView {}', ws)
        width = Math.round(probe.cellWidth() * 100 + 2 * pad + ctl.setting("scroll_size") + 4)
        height = Math.round(probe.cellHeight() * 28 + 2 * pad + ws.barH + 4)
        probe.destroy()
        ws.focusPane()
    }

    // Test aid: KYKO_TEST_SHOT=path saves the window to a PNG after a moment and quits.
    Timer {
        interval: ctl.shotDelay()
        running: ctl.shot().length > 0
        onTriggered: ws.grabToImage(function (r) { r.saveToFile(ctl.shot()); Qt.quit() })
    }
}
