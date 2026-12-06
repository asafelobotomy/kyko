// The layer-shell form of prompt-window.qml: namespace from the last argument (uq-polkit
// by default), overlay, Exclusive keyboard, like uQ's polkit agent.
import QtQuick
import org.kde.layershell as LayerShell

Window {
    width: 420
    height: 140
    visible: true
    color: "#353"

    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.scope: Qt.application.arguments.length > 0 ? Qt.application.arguments[Qt.application.arguments.length - 1] : "uq-polkit"
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityExclusive
    LayerShell.Window.anchors: 0

    TextInput {
        anchors.fill: parent
        anchors.margins: 20
        focus: true
        color: "white"
        echoMode: TextInput.Password
        onAccepted: console.log("PROMPT-GOT:" + text)
    }
}
