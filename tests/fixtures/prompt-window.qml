// A stand-in password prompt for scripts/prompt-live.sh: a window whose app id is the name the qml
// runtime was started under (a link named pinentry-qt). What is typed and entered is printed as
// PROMPT-GOT:<text>. prompt-layer.qml is the layer-shell form.
import QtQuick

Window {
    width: 420
    height: 140
    visible: true
    color: "#335"
    title: "Password"

    TextInput {
        anchors.fill: parent
        anchors.margins: 20
        focus: true
        color: "white"
        echoMode: TextInput.Password
        onAccepted: console.log("PROMPT-GOT:" + text)
    }
}
