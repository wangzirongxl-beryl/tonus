import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const WEB_ROOT = path.resolve(HERE, "..");
const REPO_ROOT = path.resolve(WEB_ROOT, "..");

test("Web Tuning Catalog: 109 presets, 10 families, 12-str paired chips, search & custom CRUD", async () => {
  const picker = await import(path.join(WEB_ROOT, "dist", "tuning_picker.js"));
  const seed = JSON.parse(fs.readFileSync(path.join(REPO_ROOT, "contracts", "tunings_seed.json"), "utf8"));
  const en = JSON.parse(fs.readFileSync(path.join(REPO_ROOT, "contracts", "i18n", "en.json"), "utf8"));

  assert.equal(seed.families.length, 10);
  assert.equal(seed.presets.length, 109);

  const t = (sec, key, fb) => (en[sec] && en[sec][key]) || fb;
  const loc = (obj, fb) => (obj && obj.en) || fb;
  const spell = (midi, flat) => {
    const sh = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    const fl = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
    return (flat ? fl : sh)[((midi % 12) + 12) % 12];
  };

  // Variants for guitar
  const guitarVars = picker.variantsForFamily(seed.presets, "guitar");
  assert.deepEqual(guitarVars, ["6-string", "7-string", "8-string", "12-string"]);

  // Search by note+octave & preset name
  const dadgad = picker.searchCatalogPresets(seed.presets, [], "DADGAD", t, loc);
  assert.ok(dadgad.some((p) => p.id === "guitar-dadgad"));
  assert.ok(dadgad.some((p) => p.id === "guitar-12-dadgad"));
  const lowA0 = picker.searchCatalogPresets(seed.presets, [], "A0", t, loc);
  assert.ok(lowA0.some((p) => p.id === "bass-5-drop-a"));

  // Paired courses on 12-string guitar produce 6 groups of 2 items
  const g12 = seed.presets.find((p) => p.id === "guitar-12-standard");
  const groups12 = picker.buildPresetChipGroups(g12, spell);
  assert.equal(groups12.length, 6);
  assert.ok(groups12.every((g) => g.isPaired && g.items.length === 2));
  assert.equal(groups12[0].items[0].text, "E3");
  assert.equal(groups12[0].items[1].text, "E2");

  // DSP profile mapping across new instruments
  assert.equal(picker.resolveDspInstrumentCode(seed.presets.find((p) => p.id === "double-bass-standard")), 1);
  assert.equal(picker.resolveDspInstrumentCode(seed.presets.find((p) => p.id === "violin-standard")), 2);
  assert.equal(picker.resolveDspInstrumentCode(seed.presets.find((p) => p.id === "cello-standard")), 0);
  assert.equal(picker.resolveDspInstrumentCode(seed.presets.find((p) => p.id === "chromatic")), 3);

  // Custom tuning build + validation + persistence quarantine
  const created = picker.buildCustomTuningFromDraft({
    id: null,
    name: "My 12-Str Drop C",
    instrument: "guitar",
    pairedCourses: true,
    strings: [48, 36, 55, 43, 60, 48, 65, 53, 57, 57, 62, 62].map((midi) => ({ midi })),
  }, seed.presets, []);
  assert.equal(created.ok, true);
  assert.equal(created.tuning.headstock_type, "6x6");
  assert.equal(created.tuning.paired_courses, true);
  assert.equal(created.tuning.strings[0].course_id, 6);
  assert.equal(created.tuning.strings[0].course_role, "octave");

  const emptyErr = picker.buildCustomTuningFromDraft({
    id: null,
    name: "   ",
    instrument: "guitar",
    pairedCourses: false,
    strings: [{ midi: 40 }],
  }, seed.presets, []);
  assert.equal(emptyErr.ok, false);

  // Validate persisted custom tuning rejects malformed & built-in collisions
  const builtinIds = new Set(seed.presets.map((p) => p.id));
  assert.equal(picker.validatePersistedCustomTuning({ id: "guitar-standard", name: "Hack", instrument: "guitar", strings: [{ midi: 40 }] }, builtinIds), null);
  assert.equal(picker.validatePersistedCustomTuning({ id: "custom-bad", name: "Bad MIDI", instrument: "guitar", strings: [{ midi: 200 }] }, builtinIds), null);
  assert.ok(picker.validatePersistedCustomTuning(created.tuning, builtinIds));

  // Dialog HTML renders 10 families with zero padlocks
  const html = picker.buildTuningPickerDialogHtml({
    picker: { ...picker.createDefaultPickerState(), open: true },
    families: seed.families,
    builtins: seed.presets,
    customs: [created.tuning],
    activePresetId: "guitar-standard",
    accidentalPref: "auto",
    t,
    loc,
    spellNote: spell,
  });
  assert.ok(html.includes("All instruments &amp; tunings included"));
  assert.ok(html.includes("Violin family"));
  assert.ok(html.includes("Balalaika"));
  assert.equal(html.includes("padlock"), false);
});
