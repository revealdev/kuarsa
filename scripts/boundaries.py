"""Enforce the Rust feature graph and keep UI code out of the feature crates."""
import json
import pathlib
import subprocess

meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--no-deps", "--format-version", "1"]
))
allowed = {
    "kuarsa-vault": set(),
    "kuarsa-modal": set(),
    "kuarsa-markdown": set(),
    "kuarsa": {"kuarsa-modal", "kuarsa-vault", "kuarsa-markdown"},
}
actual = {
    p["name"]: {d["name"] for d in p["dependencies"] if d.get("path")}
    for p in meta["packages"]
}
if actual != allowed:
    raise SystemExit(f"Unexpected feature dependencies {actual}")
for package in meta["packages"]:
    if package["name"] != "kuarsa" and any(
        dep["name"].startswith("iced") for dep in package["dependencies"]
    ):
        raise SystemExit("Iced belongs in the app crate")
for source in pathlib.Path("core").rglob("*.rs"):
    if "#[path" in source.read_text() or "include!(" in source.read_text():
        raise SystemExit(f"Cross-crate source inclusion in {source}")
print("Dependency boundaries passed")
