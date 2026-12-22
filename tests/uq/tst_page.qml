// kyko's uQ Settings page, offscreen, with the stub org.uq.settings module and a fake ctx:
//   QML_XHR_ALLOW_FILE_READ=1 QT_QPA_PLATFORM=offscreen qmltestrunner -import tests/uq/stub -input tests/uq
import QtQuick
import QtTest

Item {
    id: root
    width: 800
    height: 600

    readonly property url pageUrl: Qt.resolvedUrl("../../uq/pages/kyko/Page.qml")
    readonly property var values: ({
            "window.position": "left",
            "window.shape": "sheet",
            "window.width_pct": 88,
            "window.height_pct": 45,
            "window.side_width_pct": 30,
            "window.side_height_pct": 90,
            "window.center_width_pct": 60,
            "window.center_height_pct": 60,
            "window.dim_pct": 40,
            "window.hide_on_focus_loss": true,
            "window.above_fullscreen": true,
            "window.animations": true
        })
    readonly property var answers: ({
            config: { code: 0, output: { values: root.values, defaults: Object.assign({}, root.values, { "window.position": "top", "window.shape": "island" }), error: "" } },
            set: { code: 0, output: { ok: true } },
            plugins: {
                code: 0,
                output: {
                    shell: "zsh",
                    error: "",
                    plugins: [{ name: "git", enabled: true, shells: { zsh: { how: "native", text: "Loaded natively" } } }],
                    catalog: []
                }
            }
        })

    FakeContext {
        id: fake
    }

    Loader {
        id: loader
        anchors.fill: parent
    }

    function find(item, test) {
        if (test(item))
            return item;
        for (let i = 0; i < item.children.length; ++i) {
            const hit = find(item.children[i], test);
            if (hit)
                return hit;
        }
        return null;
    }

    function withText(text) {
        return find(loader.item, i => i.text === text);
    }

    TestCase {
        name: "KykoPage"
        when: windowShown

        function open(commands) {
            fake.calls = [];
            fake.watches = ({});
            fake.commands = commands;
            loader.source = "";
            loader.source = root.pageUrl;
            verify(loader.status === Loader.Ready, "the page loads");
            loader.item.ctx = fake.ctx;
        }

        function test_reads_config_and_plugins_on_open() {
            open(root.answers);
            tryVerify(() => loader.item.values !== null);
            compare(loader.item.position, "left");
            compare(loader.item.sizeKeys, ["window.side_width_pct", "window.side_height_pct"]);
            compare(fake.calls[0], ["watch", "config"]);
            tryVerify(() => withText("Loaded natively") !== null);
            verify(withText("Choose plugins in kyko") !== null);
        }

        function test_a_change_is_set_then_read_again() {
            open(root.answers);
            tryVerify(() => loader.item.values !== null);
            fake.calls = [];
            loader.item.set("window.dim_pct", 25);
            compare(fake.calls[0], ["run", "set", ["window.dim_pct", "25"]]);
            tryVerify(() => fake.calls.length === 2);
            compare(fake.calls[1], ["run", "config", []]);
            compare(loader.item.problem, "");
        }

        function test_changed_rows_are_listed_and_go_back_to_the_default() {
            open(root.answers);
            tryVerify(() => Object.keys(loader.item.changedSettings).length === 2);
            compare(loader.item.changedSettings.position, "Top, below the bar");
            compare(loader.item.changedSettings.shape, "Island, with a gap");
            fake.calls = [];
            loader.item.resetSetting("shape");
            compare(fake.calls[0], ["run", "set", ["window.shape", "island"]]);
        }

        function test_a_refused_change_shows_why() {
            const refused = Object.assign({}, root.answers);
            refused.set = { code: 0, output: { ok: false, error: "dim_pct must be 0 to 80" } };
            open(refused);
            tryVerify(() => loader.item.values !== null);
            fake.calls = [];
            loader.item.set("window.dim_pct", 95);
            tryVerify(() => fake.calls.length === 2);
            compare(fake.calls[1], ["run", "config", []]);
            wait(50);
            compare(loader.item.problem, "dim_pct must be 0 to 80");
        }

        function test_a_failed_read_shows_the_error() {
            open({ config: { error: "timed out" }, plugins: root.answers.plugins });
            tryVerify(() => loader.item.problem === "timed out");
            compare(loader.item.values, null);
        }

        function test_plugins_button_opens_kyko() {
            open(root.answers);
            const button = withText("Choose plugins in kyko");
            verify(button !== null);
            button.clicked();
            verify(fake.calls.some(c => c[0] === "openApp" && c[1] === "org.kyko.Kyko.Plugins.desktop"));
        }
    }
}
