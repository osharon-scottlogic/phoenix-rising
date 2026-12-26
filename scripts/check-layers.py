#!/usr/bin/env python3
"""Check the Godot project's layer rules (ARCHITECTURE.md section 3).

Layers, in order: core, sim, net, game, ui, arena. A layer may use the
layers before it, never the ones after it. On top of that:

- core/ and sim/ stay pure: no nodes, scene tree, rendering, input, file or
  network I/O, OS/Time/Engine, or autoloads.
- net/ knows no game rules: it may only use core/.
- arena/ never uses game/ or ui/, and loads no models, textures or shaders.

Class names are found from `class_name` lines, so a script using `SimWorld`
counts as using sim/. Exits 1 and lists every violation.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "godot"
LAYERS = ["core", "sim", "net", "game", "ui", "arena"]
# Folders that any layer may use: data loading and tests are not layers.
NEUTRAL = {"data"}

# What each layer may use, beyond the neutral folders and itself.
ALLOWED = {
    "core": set(),
    "sim": {"core"},
    "net": {"core"},
    "game": {"core", "sim", "net"},
    "ui": {"core", "sim", "net", "game"},
    "arena": {"core", "sim", "net"},
}

PURE_BANNED = [
    r"\bextends\s+(Node|Node2D|Node3D|Control|CanvasItem|Resource)\b",
    r"\bget_tree\s*\(",
    r"\bSceneTree\b",
    r"\bRenderingServer\b",
    r"\bInput\b",
    r"\bFileAccess\b",
    r"\bDirAccess\b",
    r"\bResourceLoader\b",
    r"\bpreload\s*\(",
    r"\bload\s*\(",
    r"\bOS\.",
    r"\bTime\.",
    r"\bEngine\.",
    r"\bHTTPRequest\b",
    r"\bWebSocketPeer\b",
    r"\bWebRTC\w*",
    r"\bMultiplayerPeer\b",
    r"\bget_node\s*\(",
    r"\$[A-Za-z\"]",
]

ARENA_BANNED = [r"\.glb\b", r"\.gltf\b", r"\.png\b", r"\.jpe?g\b", r"\.exr\b", r"\.hdr\b",
                r"\.gdshader\b", r"\bShaderMaterial\b", r"\bStandardMaterial3D\b"]


def layer_of(path: Path) -> str | None:
    rel = path.relative_to(ROOT).parts
    return rel[0] if rel and rel[0] in LAYERS else None


def strip_comments(text: str) -> str:
    out = []
    for line in text.splitlines():
        # Drop comments and doc comments; strings with '#' are rare enough here.
        idx = line.find("#")
        out.append(line if idx < 0 else line[:idx])
    return "\n".join(out)


def main() -> int:
    scripts = [p for p in ROOT.rglob("*.gd") if "addons" not in p.parts and ".godot" not in p.parts]
    owners: dict[str, str] = {}
    for p in scripts:
        layer = layer_of(p)
        top = p.relative_to(ROOT).parts[0]
        m = re.search(r"^class_name\s+(\w+)", p.read_text(encoding="utf-8"), re.M)
        if m and (layer or top in NEUTRAL):
            owners[m.group(1)] = layer or top

    errors: list[str] = []
    for p in scripts:
        layer = layer_of(p)
        if layer is None:
            continue
        rel = p.relative_to(ROOT)
        code = strip_comments(p.read_text(encoding="utf-8"))
        for name, owner in owners.items():
            if owner == layer or owner in ALLOWED[layer] or (owner in NEUTRAL and layer not in ("core", "sim")):
                continue
            if re.search(rf"\b{name}\b", code):
                errors.append(f"{rel}: {layer}/ must not use {name} from {owner}/")
        for m in re.finditer(r"res://(\w+)/", code):
            target = m.group(1)
            if target in LAYERS and target != layer and target not in ALLOWED[layer]:
                errors.append(f"{rel}: {layer}/ must not load from {target}/")
        if layer in ("core", "sim"):
            for pat in PURE_BANNED:
                if re.search(pat, code):
                    errors.append(f"{rel}: {layer}/ must stay pure, found /{pat}/")
        if layer == "arena":
            for pat in ARENA_BANNED:
                if re.search(pat, code):
                    errors.append(f"{rel}: arena/ must not load visuals, found /{pat}/")

    for e in errors:
        print(e)
    if errors:
        print(f"\n{len(errors)} layer violation(s). See ARCHITECTURE.md section 3.")
        return 1
    print(f"Layer rules hold for {len(scripts)} scripts.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
