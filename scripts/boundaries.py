"""Enforce the Rust feature graph and the single native bridge."""
import json
import pathlib
import subprocess

meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--no-deps", "--format-version", "1"]
))
allowed = {
    "kuarsa-vault": set(),
    "kuarsa-modal": set(),
    "kuarsa": {"kuarsa-modal", "kuarsa-vault"},
    "kuarsa-bridge": {"kuarsa-modal", "kuarsa-vault"},
}
actual = {
    p["name"]: {d["name"] for d in p["dependencies"] if d.get("path")}
    for p in meta["packages"]
}
if actual != allowed:
    raise SystemExit(f"Unexpected feature dependencies {actual}")
for source in pathlib.Path("core").rglob("*.rs"):
    if "#[path" in source.read_text() or "include!(" in source.read_text():
        raise SystemExit(f"Cross-crate source inclusion in {source}")
for source in pathlib.Path("macos").rglob("*.swift"):
    if source.name != "Core.swift" and "kuarsa_" in source.read_text():
        raise SystemExit(f"Raw bridge call in {source}")
print("Dependency boundaries passed")
