.pragma library
.import "uq-page.js" as UqPage
// Pure logic for kyko's uQ Settings page: no Qt calls, so Node can test it.

var POSITIONS = ["top", "bottom", "left", "right", "center"];
var POSITION_LABELS = ["Top, below the bar", "Bottom", "Left side", "Right side", "Middle of the screen"];

// The config keys that hold the size where the drop-down is now (kyko's Position::size_keys).
function sizeKeys(position) {
    if (position === "left" || position === "right")
        return ["window.side_width_pct", "window.side_height_pct"];
    if (position === "center")
        return ["window.center_width_pct", "window.center_height_pct"];
    return ["window.width_pct", "window.height_pct"];
}

// The settings from `kyko config show --json`, or null when the answer is not usable.
function valuesOf(result) {
    if (!result || result.code !== 0 || !result.output || typeof result.output.values !== "object")
        return null;
    return result.output.values;
}

// What went wrong, as one line; "" when nothing did.
function problemOf(result) {
    if (!result)
        return "kyko did not answer.";
    if (result.output && result.output.ok === false)
        return result.output.error || "kyko refused the change.";
    if (result.output && typeof result.output.error === "string" && result.output.error !== "")
        return result.output.error;
    if (result.code !== 0 || result.error)
        return result.error || "kyko failed.";
    return "";
}

// `kyko plugins list --json`, or null when the answer is not usable.
function pluginsOf(result) {
    if (!result || result.code !== 0 || !result.output || !Array.isArray(result.output.plugins))
        return null;
    return result.output;
}

// One plugin's line: how it runs in the person's own shell.
function pluginLine(plugin, shell) {
    var s = plugin.shells && plugin.shells[shell || "bash"];
    if (!plugin.enabled)
        return "Off";
    return s ? s.text : "";
}

var SHAPES = ["island", "sheet"];
var SHAPE_LABELS = ["Island, with a gap", "Sheet, edge to edge"];

// What kyko starts with (`defaults` of `kyko config show --json`); {} from a kyko that doesn't say.
function defaultsOf(result) {
    var d = result && result.output ? result.output.defaults : null;
    return UqPage.isObject(d) ? d : {};
}

// The setting a row of the page holds; the size rows hold the size of the position in use.
function rowKeys(position) {
    var size = sizeKeys(position);
    return {
        position: "window.position", shape: "window.shape", size: size[0], height: size[1],
        dim: "window.dim_pct", behaviour: "window.hide_on_focus_loss",
        fullscreen: "window.above_fullscreen", animations: "window.animations"
    };
}

// The rows that aren't at their default, {row: the default in words}: Settings marks them.
function changedRows(values, defaults) {
    if (!values)
        return {};
    var keys = rowKeys(values["window.position"]);
    return UqPage.changedSettings(Object.keys(keys).map(function (id) {
        var key = keys[id], d = defaults[key], row = { id: id, value: values[key], "default": d };
        if (id === "position")
            row.words = POSITION_LABELS[POSITIONS.indexOf(d)];
        else if (id === "shape")
            row.words = SHAPE_LABELS[SHAPES.indexOf(d)];
        else if (typeof d === "number")
            row.words = d + "%";
        return row;
    }));
}
