import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "..", "..");

test("All 22 Spina locales pass structural parity, format grammar, RTL, picker, and generated-catalog checks", () => {
  const scriptPath = path.join(REPO_ROOT, "scripts", "check_i18n_parity.py");
  const out = execFileSync("python3", [scriptPath], { cwd: REPO_ROOT, encoding: "utf8" });
  assert.match(out, /OK: 22 locales x \d+ structural keys verified/);
});

test("i18n checker rejects dropped %.2f/%1$@/%ld placeholders, generated drift, empty keys, and dotted-key collisions", () => {
  const probe = `
import json, pathlib, shutil, sys, tempfile
sys.path.insert(0, "scripts")
import check_i18n_parity as p

assert p.parse_placeholders("Fret %d")[0] == ["%d"]
assert p.parse_placeholders("Val %.2f and %1$@")[0] == ["%.2f", "%1$@"]
assert p.parse_placeholders("Fret %d %ld")[0] == ["%d", "%ld"]
assert p.parse_placeholders("Bad %q")[1] != []
_, errs = p.flatten_strict({"nav": {"tuner": "Tuner"}, "nav.tuner": "Flat"})
assert any("dotted key" in e for e in errs) and any("collision" in e for e in errs)
_, empty_errs = p.flatten_strict({"": {"nav": {"tuner": "Tuner"}}})
assert any("empty key segment" in e for e in empty_errs)

real_root = pathlib.Path(".").resolve()
with tempfile.TemporaryDirectory() as td:
    tmp = pathlib.Path(td)
    for item in real_root.iterdir():
        if item.name in ("contracts", "web"):
            continue
        (tmp / item.name).symlink_to(item)
    (tmp / "contracts" / "i18n").mkdir(parents=True)
    for item in (real_root / "contracts").iterdir():
        if item.name != "i18n":
            (tmp / "contracts" / item.name).symlink_to(item)
    for item in (real_root / "contracts" / "i18n").iterdir():
        if item.name in ("en.json", "fr.json"):
            shutil.copy2(item, tmp / "contracts" / "i18n" / item.name)
        else:
            (tmp / "contracts" / "i18n" / item.name).symlink_to(item)
    (tmp / "web" / "generated").mkdir(parents=True)
    for item in (real_root / "web").iterdir():
        if item.name != "generated":
            (tmp / "web" / item.name).symlink_to(item)
    for item in (real_root / "web" / "generated").iterdir():
        if item.name == "i18n.generated.json":
            shutil.copy2(item, tmp / "web" / "generated" / item.name)
        else:
            (tmp / "web" / "generated" / item.name).symlink_to(item)

    en_path = tmp / "contracts" / "i18n" / "en.json"
    en_doc = json.loads(en_path.read_text(encoding="utf-8"))
    en_doc["tuner"]["capoFretValue"] = "Fret %.2f %ld"
    en_path.write_text(json.dumps(en_doc), encoding="utf-8")

    fr_path = tmp / "contracts" / "i18n" / "fr.json"
    fr_doc = json.loads(fr_path.read_text(encoding="utf-8"))
    fr_doc["tuner"]["capoPegA11y"] = "Capo %1$d"
    fr_path.write_text(json.dumps(fr_doc), encoding="utf-8")

    web_gen_path = tmp / "web" / "generated" / "i18n.generated.json"
    web_gen = json.loads(web_gen_path.read_text(encoding="utf-8"))
    web_gen["messages"]["fr"]["tuner.capoPegA11y"] = "Capo %d %1$@ %@"
    web_gen_path.write_text(json.dumps(web_gen), encoding="utf-8")

    mut_errs, _, _ = p.check_contract_and_generated(tmp)
    assert any("fr.tuner.capoFretValue: placeholder mismatch" in e and "%.2f" in e and "%ld" in e for e in mut_errs), mut_errs
    assert any("fr.tuner.capoPegA11y: placeholder mismatch" in e and "%1$d" in e for e in mut_errs), mut_errs
    assert any("web fr.tuner.capoPegA11y: placeholder mismatch" in e and "%1$@" in e for e in mut_errs), mut_errs
print("NEGATIVE_CONTROLS_OK")
`;
  const out = execFileSync("python3", ["-c", probe], { cwd: REPO_ROOT, encoding: "utf8" });
  assert.match(out, /NEGATIVE_CONTROLS_OK/);
});
