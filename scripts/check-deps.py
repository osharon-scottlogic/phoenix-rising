#!/usr/bin/env python3
"""Enforce the dependency rules from ARCHITECTURE.md section 4.

1. flight-model, terrain-gen and protocol must not depend (even indirectly)
   on Bevy, wasm-bindgen, web-sys, js-sys or any I/O crate.
2. Only crates/web may depend directly on wasm-bindgen / web-sys / js-sys.
3. server must not depend (even indirectly) on game.

Dev-dependencies are ignored: tests may use whatever they need. Indirect
dependencies are resolved per crate for every target platform.
Exit code 1 on any violation.
"""

import json
import subprocess
import sys

PURE = {"phoenix-flight-model", "phoenix-terrain-gen", "phoenix-protocol"}
JS_CRATES = {"wasm-bindgen", "web-sys", "js-sys"}
JS_ALLOWED = {"phoenix-web"}
IO_PREFIXES = (
    "bevy", "tokio", "tungstenite", "mio", "hyper", "reqwest", "async-std", "smol",
    "ureq", "async-io", "socket2", "winit", "wgpu",
)


def main() -> int:
    meta = json.loads(
        subprocess.check_output(["cargo", "metadata", "--format-version", "1"])
    )
    names = {p["id"]: p["name"] for p in meta["packages"]}
    members = {names[i] for i in meta["workspace_members"]}

    graph: dict[str, set[str]] = {}
    for node in meta["resolve"]["nodes"]:
        deps = set()
        for dep in node["deps"]:
            kinds = {k["kind"] for k in dep["dep_kinds"]}
            if kinds - {"dev"}:
                deps.add(names[dep["pkg"]])
        graph.setdefault(names[node["id"]], set()).update(deps)

    def closure(root: str) -> set[str]:
        # `cargo tree -p` resolves features as if building just this crate,
        # unlike `cargo metadata`, which unifies features across the workspace.
        out = subprocess.check_output(
            ["cargo", "tree", "-p", root, "-e", "normal,build", "--prefix", "none",
             "--format", "{p}", "--target", "all"],
            text=True,
        )
        deps = {line.split()[0] for line in out.splitlines() if line.strip()}
        deps.discard(root)
        return deps

    errors = []
    for crate in sorted(PURE & members):
        for dep in sorted(closure(crate)):
            if dep in JS_CRATES or dep.startswith(IO_PREFIXES):
                errors.append(f"{crate} must stay pure but depends on {dep}")

    for crate in sorted(members - JS_ALLOWED):
        for dep in sorted(graph.get(crate, set()) & JS_CRATES):
            errors.append(f"only crates/web may use {dep}, but {crate} depends on it directly")

    if "phoenix-game" in closure("phoenix-server"):
        errors.append("server must not depend on game (no rendering on the server)")

    if errors:
        print("Dependency rule violations (see ARCHITECTURE.md section 4):")
        for e in errors:
            print(f"  - {e}")
        return 1
    print(f"Dependency rules hold for {len(members)} workspace crates.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
