// One of the edit icons (cut, copy, paste, copy-all, export, select-all, search), drawn as
// paths on a 24-unit grid in `color`: no icon theme or SVG module needed, and it follows the
// theme's colours.
import QtQuick
import QtQuick.Shapes

Item {
    id: icon
    property string name
    property color color: "white"
    property real size: 16

    width: size
    height: size

    readonly property var paths: ({
        "cut": "M3 18a3 3 0 1 0 6 0a3 3 0 1 0 -6 0M15 18a3 3 0 1 0 6 0a3 3 0 1 0 -6 0M8.1 15.9L19 4M15.9 15.9L5 4",
        "copy": "M10 8h9a2 2 0 0 1 2 2v9a2 2 0 0 1 -2 2h-9a2 2 0 0 1 -2 -2v-9a2 2 0 0 1 2 -2zM4 16a2 2 0 0 1 -1 -1.7V5a2 2 0 0 1 2 -2h9.3a2 2 0 0 1 1.7 1",
        "paste": "M9 4H6a2 2 0 0 0 -2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2 -2V6a2 2 0 0 0 -2 -2h-3M10 2h4a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h-4a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1zM9 12h6M9 16h4",
        "copy-all": "M10 8h9a2 2 0 0 1 2 2v9a2 2 0 0 1 -2 2h-9a2 2 0 0 1 -2 -2v-9a2 2 0 0 1 2 -2zM4 16a2 2 0 0 1 -1 -1.7V5a2 2 0 0 1 2 -2h9.3a2 2 0 0 1 1.7 1M11.5 12h6M11.5 14.5h6M11.5 17h4",
        "export": "M12 3v12M7 8l5 -5l5 5M5 15v4a2 2 0 0 0 2 2h10a2 2 0 0 0 2 -2v-4",
        "select-all": "M5 3a2 2 0 0 0 -2 2M19 3a2 2 0 0 1 2 2M21 19a2 2 0 0 1 -2 2M5 21a2 2 0 0 1 -2 -2M9 3h1M9 21h1M14 3h1M14 21h1M3 9v1M21 9v1M3 14v1M21 14v1M9 8h6a1 1 0 0 1 1 1v6a1 1 0 0 1 -1 1h-6a1 1 0 0 1 -1 -1v-6a1 1 0 0 1 1 -1z",
        "search": "M4 11a7 7 0 1 0 14 0a7 7 0 1 0 -14 0M21 21l-4.3 -4.3"
    })

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: icon.size / 24; yScale: icon.size / 24 }
        ShapePath {
            strokeColor: icon.color
            strokeWidth: 2
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: icon.paths[icon.name] || "" }
        }
    }
}
