// kyko's page in uQ Settings: the drop-down terminal's position, size, dim and behaviour. Reads
// and writes go through `kyko config` (page.toml); the running drop-down follows its config file.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.uq.settings
import "logic.js" as Logic

SettingsPage {
    id: page

    property var ctx
    property string highlight
    property var values: null
    property var defaults: ({})
    /// The rows that aren't at their default: Settings marks them and puts one back.
    readonly property var changedSettings: Logic.changedRows(page.values, page.defaults)
    property string problem: ""
    property var plugins: null
    readonly property string position: values ? values["window.position"] : "top"
    readonly property var sizeKeys: Logic.sizeKeys(position)

    pageId: "kyko"

    function showConfig(result) {
        const v = Logic.valuesOf(result);
        if (v !== null) {
            page.defaults = Logic.defaultsOf(result);
            page.values = v;
        }
        page.problem = Logic.problemOf(result);
    }

    function set(key, value) {
        page.ctx.command.run("set", [key, String(value)], function (result) {
            const refused = Logic.problemOf(result);
            page.problem = refused;
            page.ctx.command.run("config", [], function (config) {
                page.showConfig(config);
                if (refused !== "")
                    page.problem = refused;
            });
        });
    }

    function resetSetting(settingId) {
        const key = Logic.rowKeys(page.position)[settingId];
        if (key !== undefined && page.defaults[key] !== undefined)
            page.set(key, page.defaults[key]);
    }

    function refresh() {
        if (page.ctx)
            page.ctx.command.run("config", [], page.showConfig);
    }

    onCtxChanged: {
        if (page.ctx) {
            page.ctx.command.watch("config", page.showConfig);
            page.ctx.command.watch("plugins", function (result) {
                page.plugins = Logic.pluginsOf(result);
            });
        }
    }

    headerItems: [
        QQC2.Button {
            text: "Open kyko"
            onClicked: page.ctx.openApp("org.kyko.Kyko.desktop")
        }
    ]

    banners: [
        ErrorCard {
            visible: page.problem !== ""
            title: "kyko's settings"
            detail: page.problem
            Layout.fillWidth: true
        }
    ]

    SettingsTab {
        title: "Drop-down"
        iconName: "org.kyko.Kyko"

        SettingsCard {
            title: "Where it shows"
            iconName: "view-split-top-bottom"
            help: "F12 shows and hides it; change the key in Shortcuts."

            SettingRow {
                iconName: "transform-move"
                settingId: "position"
                label: "Comes from"
                highlight: page.highlight
                UqComboBox {
                    model: Logic.POSITION_LABELS
                    enabled: page.values !== null
                    currentIndex: Math.max(0, Logic.POSITIONS.indexOf(page.position))
                    onActivated: function (i) {
                        page.set("window.position", Logic.POSITIONS[i]);
                    }
                }
            }
            SettingRow {
                iconName: "draw-rectangle"
                settingId: "shape"
                label: "Shape"
                highlight: page.highlight
                UqComboBox {
                    model: Logic.SHAPE_LABELS
                    enabled: page.values !== null
                    currentIndex: page.values && page.values["window.shape"] === "sheet" ? 1 : 0
                    onActivated: function (i) {
                        page.set("window.shape", Logic.SHAPES[i]);
                    }
                }
            }
            ValueSlider {
                iconName: "zoom-fit-width"
                settingId: "size"
                label: "Width"
                from: 20
                to: 100
                stepSize: 1
                lowLabel: "20%"
                highLabel: "100%"
                enabled: page.values !== null
                value: page.values ? page.values[page.sizeKeys[0]] : 88
                onChosen: function (v) {
                    page.set(page.sizeKeys[0], Math.round(v));
                }
            }
            ValueSlider {
                iconName: "zoom-fit-height"
                settingId: "height"
                label: "Height"
                highlight: page.highlight
                from: 20
                to: 100
                stepSize: 1
                lowLabel: "20%"
                highLabel: "100%"
                enabled: page.values !== null
                value: page.values ? page.values[page.sizeKeys[1]] : 45
                onChosen: function (v) {
                    page.set(page.sizeKeys[1], Math.round(v));
                }
            }
            UqLabel {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                opacity: 0.7
                text: "Each position keeps its own size. You can also drag the drop-down's edge."
            }
        }

        SettingsCard {
            title: "Behaviour"
            iconName: "preferences-desktop"

            ValueSlider {
                iconName: "contrast"
                settingId: "dim"
                label: "Dim the screen behind"
                from: 0
                to: 80
                stepSize: 5
                lowLabel: "Off"
                highLabel: "80%"
                enabled: page.values !== null
                value: page.values ? page.values["window.dim_pct"] : 40
                onChosen: function (v) {
                    page.set("window.dim_pct", Math.round(v));
                }
            }
            SwitchRow {
                iconName: "window-minimize"
                settingId: "behaviour"
                label: "Hide when it loses focus"
                highlight: page.highlight
                enabled: page.values !== null
                value: page.values ? page.values["window.hide_on_focus_loss"] === true : true
                onChosen: function (v) {
                    page.set("window.hide_on_focus_loss", v);
                }
            }
            SwitchRow {
                iconName: "view-fullscreen"
                settingId: "fullscreen"
                label: "Show over full-screen windows"
                highlight: page.highlight
                enabled: page.values !== null
                value: page.values ? page.values["window.above_fullscreen"] === true : true
                onChosen: function (v) {
                    page.set("window.above_fullscreen", v);
                }
            }
            SwitchRow {
                iconName: "media-playback-start"
                settingId: "animations"
                label: "Slide in and out"
                highlight: page.highlight
                enabled: page.values !== null
                value: page.values ? page.values["window.animations"] === true : true
                onChosen: function (v) {
                    page.set("window.animations", v);
                }
            }
        }
    }

    SettingsTab {
        title: "Plugins"
        iconName: "plugins"

        SettingsCard {
            title: "Shell plugins from any shell"
            iconName: "plugins"
            help: "Favourites from oh-my-zsh, zsh, Fisher and bash-it, loaded in every kyko tab. In your other shells kyko carries over their aliases, settings and commands."

            Repeater {
                model: page.plugins ? page.plugins.plugins : []
                delegate: SettingRow {
                    iconName: "plugins"
                    required property var modelData
                    settingId: "plugins"
                    label: modelData.name
                    highlight: page.highlight
                    UqLabel {
                        text: Logic.pluginLine(modelData, page.plugins.shell)
                        opacity: 0.8
                    }
                }
            }
            UqLabel {
                visible: page.plugins !== null && page.plugins.plugins.length === 0
                text: "No plugins yet."
                opacity: 0.8
            }
            QQC2.Button {
                text: "Choose plugins in kyko"
                onClicked: page.ctx.openApp("org.kyko.Kyko.Plugins.desktop")
            }
        }
    }
}
