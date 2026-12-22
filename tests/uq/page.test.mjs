// Tests for kyko's uQ Settings page (uq/pages/kyko): logic.js, and that page.toml and Page.qml
// agree with each other.
//   node --test 'tests/uq/*.test.mjs'
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { loadLogic } from "./load-logic.mjs";
import { parseToml } from "./toml-lite.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const pageDir = join(here, "..", "..", "uq", "pages", "kyko");
const L = loadLogic(join(pageDir, "logic.js"));
const manifest = parseToml(readFileSync(join(pageDir, "page.toml"), "utf8"));
const qml = readFileSync(join(pageDir, "Page.qml"), "utf8");
const command = (id) => manifest.command.find((c) => c.id === id);
const setArg = (name) => new RegExp(command("set").args.find((a) => a.name === name).pattern);

test("every position has a label, and set accepts it", () => {
  assert.equal(L.POSITIONS.length, L.POSITION_LABELS.length);
  for (const p of L.POSITIONS) assert.match(p, setArg("value"));
});

test("each position's size keys are ones set accepts", () => {
  assert.deepEqual(L.sizeKeys("top"), ["window.width_pct", "window.height_pct"]);
  assert.deepEqual(L.sizeKeys("bottom"), L.sizeKeys("top"));
  assert.deepEqual(L.sizeKeys("left"), ["window.side_width_pct", "window.side_height_pct"]);
  assert.deepEqual(L.sizeKeys("right"), L.sizeKeys("left"));
  assert.deepEqual(L.sizeKeys("center"), ["window.center_width_pct", "window.center_height_pct"]);
  for (const p of L.POSITIONS) for (const k of L.sizeKeys(p)) assert.match(k, setArg("key"));
});

test("every key the page sets is one set accepts", () => {
  const keys = [...qml.matchAll(/page\.set\("([^"]+)"/g)].map((m) => m[1]);
  assert.ok(keys.length > 0);
  for (const k of keys) assert.match(k, setArg("key"));
});

test("the page runs and watches only commands page.toml declares", () => {
  const used = [...qml.matchAll(/ctx\.command\.(?:run|watch)\("([^"]+)"/g)].map((m) => m[1]);
  assert.ok(used.length > 0);
  for (const id of used) assert.ok(command(id), `${id} is not in page.toml`);
});

test("every settingId in Page.qml is a setting in page.toml", () => {
  const declared = manifest.setting.map((s) => s.id);
  for (const [, id] of qml.matchAll(/settingId:\s*"([^"]+)"/g)) assert.ok(declared.includes(id), id);
});

test("Page.qml imports QtQuick.Controls for the Controls items it uses", () => {
  // org.uq.settings doesn't re-export QtQuick.Controls: a Button without the import fails to load.
  if (/\b(?:Button|CheckBox|SpinBox|TextField)\s*\{/.test(qml))
    assert.match(qml, /^import QtQuick\.Controls\b/m);
});

test("valuesOf takes a good answer and refuses the rest", () => {
  const values = { "window.position": "left" };
  assert.deepEqual(L.valuesOf({ code: 0, output: { values, error: "" } }), values);
  assert.equal(L.valuesOf(null), null);
  assert.equal(L.valuesOf({ code: 1, output: { values } }), null);
  assert.equal(L.valuesOf({ code: 0, output: {} }), null);
  assert.equal(L.valuesOf({ error: "timed out" }), null);
});

test("problemOf says what went wrong in one line", () => {
  assert.equal(L.problemOf({ code: 0, output: { values: {}, error: "" } }), "");
  assert.equal(L.problemOf(null), "kyko did not answer.");
  assert.equal(L.problemOf({ code: 0, output: { ok: false, error: "no such key" } }), "no such key");
  assert.equal(L.problemOf({ code: 0, output: { ok: false } }), "kyko refused the change.");
  assert.equal(L.problemOf({ code: 0, output: { values: {}, error: "bad config.toml" } }), "bad config.toml");
  assert.equal(L.problemOf({ error: "timed out" }), "timed out");
  assert.equal(L.problemOf({ code: 2, output: null }), "kyko failed.");
});

test("pluginsOf and pluginLine", () => {
  const out = {
    shell: "zsh",
    plugins: [
      { name: "git", enabled: true, shells: { zsh: { how: "native", text: "Loaded" }, bash: { how: "carried", text: "Aliases" } } },
      { name: "z", enabled: false, shells: {} },
    ],
  };
  assert.equal(L.pluginsOf({ code: 0, output: out }), out);
  assert.equal(L.pluginsOf({ code: 0, output: { plugins: null } }), null);
  assert.equal(L.pluginsOf({ code: 1, output: out }), null);
  assert.equal(L.pluginLine(out.plugins[0], "zsh"), "Loaded");
  assert.equal(L.pluginLine(out.plugins[0], ""), "Aliases");
  assert.equal(L.pluginLine(out.plugins[0], "fish"), "");
  assert.equal(L.pluginLine(out.plugins[1], "zsh"), "Off");
});

test("changedRows: the rows that aren't at kyko's default, sizes for the position in use", () => {
  const defaults = { "window.position": "top", "window.shape": "island", "window.width_pct": 88, "window.height_pct": 45, "window.side_width_pct": 40, "window.side_height_pct": 100, "window.dim_pct": 40, "window.hide_on_focus_loss": true };
  assert.deepEqual(L.changedRows(defaults, defaults), {});
  assert.deepEqual(L.changedRows({ ...defaults, "window.side_width_pct": 50, "window.dim_pct": 0, "window.hide_on_focus_loss": false }, defaults), { dim: "40%", behaviour: "On" });
  assert.deepEqual(L.changedRows({ ...defaults, "window.position": "left", "window.side_width_pct": 50 }, defaults), { position: "Top, below the bar", size: "40%" });
  assert.deepEqual(L.changedRows({ ...defaults, "window.dim_pct": 0 }, L.defaultsOf({ code: 0, output: { values: {} } })), {}, "an older kyko doesn't tell its defaults");
  assert.deepEqual(L.changedRows(null, {}), {});
  const ids = manifest.setting.map((s) => s.id);
  for (const id of Object.keys(L.rowKeys("top"))) assert.ok(ids.includes(id), id);
});
