"""Build the Pixie "Dragonfly" and export it to godot/assets/ships/pixie.glb.

Run from the repository root with Blender 5 as a Python module (the official
`bpy` wheel from PyPI, which needs Python 3.11):

    uv venv -p 3.11 .bpy && VIRTUAL_ENV=.bpy uv pip install bpy
    .bpy/bin/python tools/blender/build_pixie.py

or inside a full Blender 5 install:

    blender -b --factory-startup -P tools/blender/build_pixie.py

The model keeps the silhouette of the Bevy version (bubble cockpit, slim
body, two pairs of thin swept wings, twin engine pods, long tail boom, about
8 m long) and adds detail for the realistic look: smooth subdivided hulls,
airfoil wings with control surfaces, intakes, nozzles, antennae and vents.
Panel lines, rivets, wear and grime come from procedural materials baked by
Cycles into one PBR texture set (base colour, roughness, normal), shared by
the `hull` and `paint` materials (SHIPS.md section 8).

Conventions: 1 unit = 1 m, +Y up and nose along -Z in Godot. Blender is
Z-up, and the glTF exporter maps Blender +Y to glTF -Z, so the nose points
along Blender +Y. `g(x, y, z)` converts game coordinates to Blender ones.
"""

import math
import os
import sys

import bpy  # noqa: I001  (bpy must load before bmesh)
import bmesh
from mathutils import Vector

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
OUT = os.path.join(ROOT, "godot", "assets", "ships", "pixie.glb")
TEX = int(os.environ.get("PIXIE_TEX", "2048"))
SAMPLES = int(os.environ.get("PIXIE_SAMPLES", "16"))


def g(x, y, z):
    """Game coordinates (x right, y up, z back) to Blender (x, -z, y)."""
    return Vector((x, -z, y))


# ---------------------------------------------------------------- scene

def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = SAMPLES
    scene.unit_settings.scale_length = 1.0


def new_object(name, bm, material_slots):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    for m in material_slots:
        obj.data.materials.append(m)
    return obj


def smooth(obj, levels=2, angle=50):
    for p in obj.data.polygons:
        p.use_smooth = True
    if levels:
        mod = obj.modifiers.new("subsurf", "SUBSURF")
        mod.levels = levels
        mod.render_levels = levels
    wn = obj.modifiers.new("weighted", "WEIGHTED_NORMAL")
    wn.keep_sharp = True
    if hasattr(obj.data, "set_sharp_from_angle"):  # Blender 4.1+
        obj.data.set_sharp_from_angle(angle=math.radians(angle))
    else:
        obj.data.use_auto_smooth = True
        obj.data.auto_smooth_angle = math.radians(angle)


def apply_modifiers(obj):
    bpy.context.view_layer.objects.active = obj
    for mod in list(obj.modifiers):
        bpy.ops.object.modifier_apply(modifier=mod.name)


# ---------------------------------------------------------------- shapes

def superellipse(cx, cy, w, h, n, sides):
    """Points on a rounded-rectangle-ish section in the game XY plane."""
    pts = []
    for i in range(sides):
        a = 2 * math.pi * (i + 0.5) / sides
        c, s = math.cos(a), math.sin(a)
        x = math.copysign(abs(c) ** (2 / n), c) * w
        y = math.copysign(abs(s) ** (2 / n), s) * h
        pts.append((cx + x, cy + y))
    return pts


def loft(name, rings, sides, mats, n=2.4, cap_start=True, cap_end=True, mat_index=0):
    """A tube through sections (z, cx, cy, half_w, half_h). A section of
    zero size closes the tube to a point."""
    bm = bmesh.new()
    loops = []
    for (z, cx, cy, w, h) in rings:
        if w < 1e-4 and h < 1e-4:
            loops.append([bm.verts.new(g(cx, cy, z))])
        else:
            loops.append([bm.verts.new(g(x, y, z)) for (x, y) in superellipse(cx, cy, w, h, n, sides)])
    for a, b in zip(loops, loops[1:]):
        if len(a) == 1:
            for i in range(sides):
                bm.faces.new((a[0], b[(i + 1) % sides], b[i]))
        elif len(b) == 1:
            for i in range(sides):
                bm.faces.new((a[i], a[(i + 1) % sides], b[0]))
        else:
            for i in range(sides):
                j = (i + 1) % sides
                bm.faces.new((a[i], a[j], b[j], b[i]))
    if cap_start and len(loops[0]) > 1:
        bm.faces.new(list(reversed(loops[0])))
    if cap_end and len(loops[-1]) > 1:
        bm.faces.new(loops[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    for f in bm.faces:
        f.material_index = mat_index
    return new_object(name, bm, mats)


def airfoil_wing(name, plan, y, thickness, dihedral, mats, chord_steps=8, span_steps=6):
    """A wing from its left-side planform [root_front, tip_front, tip_back,
    root_back] in game (x, z), with an airfoil section of the given relative
    thickness, rising with dihedral (radians)."""
    rf, tf, tb, rb = [Vector(p) for p in plan]
    root_x = abs(rf.x)
    bm = bmesh.new()
    grid_top, grid_bot = [], []
    for si in range(span_steps + 1):
        s = si / span_steps
        front = rf.lerp(tf, s)
        back = rb.lerp(tb, s)
        chord = (back - front).length
        lift = y + (abs(front.x) - root_x) * math.tan(dihedral)
        # Thinner towards the tip.
        t = thickness * (1.0 - 0.45 * s)
        top_row, bot_row = [], []
        for ci in range(chord_steps + 1):
            u = ci / chord_steps
            p = front.lerp(back, u)
            # NACA-like half thickness: blunt front, sharp back.
            half = 5 * t * chord * (0.2969 * math.sqrt(max(u, 1e-6)) - 0.126 * u - 0.3516 * u ** 2
                                    + 0.2843 * u ** 3 - 0.1036 * u ** 4)
            half = max(half, 0.004)
            top_row.append(bm.verts.new(g(p.x, lift + half, p.y)))
            bot_row.append(bm.verts.new(g(p.x, lift - half * 0.6, p.y)))
        grid_top.append(top_row)
        grid_bot.append(bot_row)
    for si in range(span_steps):
        for ci in range(chord_steps):
            a, b = grid_top[si][ci], grid_top[si][ci + 1]
            c, d = grid_top[si + 1][ci + 1], grid_top[si + 1][ci]
            bm.faces.new((a, b, c, d))
            a, b = grid_bot[si][ci], grid_bot[si][ci + 1]
            c, d = grid_bot[si + 1][ci + 1], grid_bot[si + 1][ci]
            bm.faces.new((d, c, b, a))
    # Leading and trailing edges, root and tip.
    for si in range(span_steps):
        for row in (0, chord_steps):
            bm.faces.new((grid_top[si][row], grid_top[si + 1][row], grid_bot[si + 1][row], grid_bot[si][row]))
    for si in (0, span_steps):
        for ci in range(chord_steps):
            bm.faces.new((grid_top[si][ci], grid_bot[si][ci], grid_bot[si][ci + 1], grid_top[si][ci + 1]))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return new_object(name, bm, mats)


def mirror_x(obj):
    mod = obj.modifiers.new("mirror", "MIRROR")
    mod.use_axis = (True, False, False)
    mod.use_clip = True
    return obj


def box(name, centre, half, mats, bevel=0.01):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    for v in bm.verts:
        v.co = Vector((v.co.x * 2 * half[0], v.co.y * 2 * half[2], v.co.z * 2 * half[1]))
    obj = new_object(name, bm, mats)
    obj.location = g(*centre)
    if bevel:
        b = obj.modifiers.new("bevel", "BEVEL")
        b.width = bevel
        b.segments = 2
    return obj


def cylinder(name, centre, radius, length, mats, verts=16, axis="z"):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=verts, radius1=radius, radius2=radius, depth=length)
    obj = new_object(name, bm, mats)
    obj.location = g(*centre)
    if axis == "z":
        obj.rotation_euler = (math.pi / 2, 0, 0)
    elif axis == "x":
        obj.rotation_euler = (0, math.pi / 2, 0)
    return obj


def empty(name, at):
    e = bpy.data.objects.new(name, None)
    e.location = g(*at)
    bpy.context.collection.objects.link(e)
    return e


# ---------------------------------------------------------------- materials

def node(nt, kind, loc, **props):
    n = nt.nodes.new(kind)
    n.location = loc
    for k, v in props.items():
        setattr(n, k, v)
    return n


def panel_material(name, base_rgb, metallic, rough, wear, scale=2.0):
    """Painted metal with panel lines, rivets, wear on edges and grime, made of
    procedural nodes (baked to textures later)."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    out = node(nt, "ShaderNodeOutputMaterial", (900, 0))
    bsdf = node(nt, "ShaderNodeBsdfPrincipled", (600, 0))
    nt.links.new(bsdf.outputs[0], out.inputs[0])
    coord = node(nt, "ShaderNodeTexCoord", (-1200, 0))
    # Panels: large bricks give rectangular plates.
    bricks = node(nt, "ShaderNodeTexBrick", (-900, 200))
    bricks.inputs["Scale"].default_value = scale
    bricks.inputs["Mortar Size"].default_value = 0.012
    bricks.inputs["Mortar Smooth"].default_value = 0.2
    bricks.offset = 0.5
    bricks.squash = 1.8
    nt.links.new(coord.outputs["Object"], bricks.inputs["Vector"])
    # Plate-to-plate tone variation.
    tone = node(nt, "ShaderNodeTexNoise", (-900, -50))
    tone.inputs["Scale"].default_value = 2.0
    tone.inputs["Detail"].default_value = 8.0
    nt.links.new(coord.outputs["Object"], tone.inputs["Vector"])
    # Grime and wear.
    grime = node(nt, "ShaderNodeTexNoise", (-900, -300))
    grime.inputs["Scale"].default_value = 14.0
    grime.inputs["Detail"].default_value = 12.0
    grime.inputs["Roughness"].default_value = 0.65
    nt.links.new(coord.outputs["Object"], grime.inputs["Vector"])
    # Rivets: small dots on a voronoi grid.
    rivets = node(nt, "ShaderNodeTexVoronoi", (-900, -550))
    rivets.inputs["Scale"].default_value = 28.0
    rivets.feature = "F1"
    nt.links.new(coord.outputs["Object"], rivets.inputs["Vector"])
    rivet_mask = node(nt, "ShaderNodeMath", (-650, -550), operation="LESS_THAN")
    rivet_mask.inputs[1].default_value = 0.05
    nt.links.new(rivets.outputs["Distance"], rivet_mask.inputs[0])

    base = node(nt, "ShaderNodeRGB", (-650, 300))
    base.outputs[0].default_value = (*base_rgb, 1.0)
    dark = node(nt, "ShaderNodeMix", (-400, 250), data_type="RGBA", blend_type="MULTIPLY")
    dark.inputs["Factor"].default_value = 0.35
    nt.links.new(base.outputs[0], dark.inputs[6])
    nt.links.new(tone.outputs["Color"], dark.inputs[7])
    # Bare metal where the paint is worn.
    wear_ramp = node(nt, "ShaderNodeValToRGB", (-650, -250))
    wear_ramp.color_ramp.elements[0].position = 0.62
    wear_ramp.color_ramp.elements[1].position = 0.68
    nt.links.new(grime.outputs["Fac"], wear_ramp.inputs[0])
    wear_amt = node(nt, "ShaderNodeMath", (-400, -250), operation="MULTIPLY")
    wear_amt.inputs[1].default_value = wear
    nt.links.new(wear_ramp.outputs[0], wear_amt.inputs[0])
    metal_col = node(nt, "ShaderNodeRGB", (-400, 50))
    metal_col.outputs[0].default_value = (0.55, 0.56, 0.58, 1.0)
    worn = node(nt, "ShaderNodeMix", (-150, 200), data_type="RGBA")
    nt.links.new(wear_amt.outputs[0], worn.inputs["Factor"])
    nt.links.new(dark.outputs[2], worn.inputs[6])
    nt.links.new(metal_col.outputs[0], worn.inputs[7])
    # Seams darken.
    seams = node(nt, "ShaderNodeMix", (100, 200), data_type="RGBA", blend_type="MULTIPLY")
    nt.links.new(bricks.outputs["Fac"], seams.inputs["Factor"])
    nt.links.new(worn.outputs[2], seams.inputs[6])
    seam_col = node(nt, "ShaderNodeRGB", (-150, 400))
    seam_col.outputs[0].default_value = (0.35, 0.35, 0.35, 1.0)
    nt.links.new(seam_col.outputs[0], seams.inputs[7])
    nt.links.new(seams.outputs[2], bsdf.inputs["Base Color"])

    r = node(nt, "ShaderNodeMath", (100, -150), operation="MULTIPLY_ADD")
    r.inputs[1].default_value = 0.25
    r.inputs[2].default_value = rough
    nt.links.new(grime.outputs["Fac"], r.inputs[0])
    r2 = node(nt, "ShaderNodeMath", (300, -150), operation="SUBTRACT")
    nt.links.new(r.outputs[0], r2.inputs[0])
    wear_r = node(nt, "ShaderNodeMath", (100, -300), operation="MULTIPLY")
    wear_r.inputs[1].default_value = 0.25
    nt.links.new(wear_amt.outputs[0], wear_r.inputs[0])
    nt.links.new(wear_r.outputs[0], r2.inputs[1])
    nt.links.new(r2.outputs[0], bsdf.inputs["Roughness"])
    bsdf.inputs["Metallic"].default_value = metallic

    # Bump: panel lines sink, rivets rise.
    height = node(nt, "ShaderNodeMath", (100, -500), operation="ADD")
    inv = node(nt, "ShaderNodeMath", (-150, -450), operation="SUBTRACT")
    inv.inputs[0].default_value = 1.0
    nt.links.new(bricks.outputs["Fac"], inv.inputs[1])
    nt.links.new(inv.outputs[0], height.inputs[0])
    rv = node(nt, "ShaderNodeMath", (-150, -650), operation="MULTIPLY")
    rv.inputs[1].default_value = 0.4
    nt.links.new(rivet_mask.outputs[0], rv.inputs[0])
    nt.links.new(rv.outputs[0], height.inputs[1])
    bump = node(nt, "ShaderNodeBump", (350, -450))
    bump.inputs["Strength"].default_value = 0.6
    bump.inputs["Distance"].default_value = 0.004
    nt.links.new(height.outputs[0], bump.inputs["Height"])
    nt.links.new(bump.outputs[0], bsdf.inputs["Normal"])
    return m


def simple_material(name, rgb, metallic, rough, emission=None, strength=0.0, alpha=1.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*rgb, 1.0)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = rough
    if emission:
        bsdf.inputs["Emission Color"].default_value = (*emission, 1.0)
        bsdf.inputs["Emission Strength"].default_value = strength
    if alpha < 1.0:
        bsdf.inputs["Alpha"].default_value = alpha
        if hasattr(m, "surface_render_method"):
            m.surface_render_method = "BLENDED"
        else:
            m.blend_method = "BLEND"
    return m


# ---------------------------------------------------------------- the ship

def build():
    hull = panel_material("hull", (0.36, 0.37, 0.39), 0.75, 0.42, 0.25)
    paint = panel_material("paint", (0.78, 0.78, 0.78), 0.25, 0.38, 0.45)
    trim = simple_material("trim", (0.05, 0.05, 0.055), 0.6, 0.55)
    glass = simple_material("glass", (0.02, 0.04, 0.06), 0.0, 0.03, alpha=0.55)
    glow = simple_material("glow", (0.1, 0.12, 0.2), 0.0, 0.4, emission=(0.45, 0.7, 1.0), strength=6.0)
    lights = simple_material("lights", (0.9, 0.9, 0.9), 0.0, 0.2, emission=(1.0, 1.0, 1.0), strength=4.0)

    parts = []
    textured = []

    # Fuselage: from the cockpit ring to the boom root, flattened sides.
    body = loft("body", [
        (-3.15, 0, 0.02, 0.18, 0.2),
        (-2.95, 0, 0.0, 0.36, 0.38),
        (-2.4, 0, 0.0, 0.46, 0.44),
        (-1.4, 0, 0.0, 0.44, 0.42),
        (-0.6, 0, -0.02, 0.38, 0.36),
        (0.1, 0, 0.0, 0.25, 0.27),
        (0.45, 0, 0.03, 0.16, 0.18),
    ], 24, [hull], n=2.6)
    smooth(body, 2)
    parts.append(body)
    textured.append(body)

    # Dorsal spine and intake behind the canopy.
    spine = loft("spine", [
        (-2.7, 0, 0.3, 0.0, 0.0),
        (-2.4, 0, 0.42, 0.12, 0.08),
        (-1.0, 0, 0.42, 0.14, 0.1),
        (0.2, 0, 0.26, 0.06, 0.05),
    ], 12, [paint], n=2.2)
    smooth(spine, 1)
    parts.append(spine)
    textured.append(spine)

    # Bubble canopy over the nose, and its frame.
    canopy = loft("canopy", [
        (-3.95, 0, 0.12, 0.0, 0.0),
        (-3.82, 0, 0.12, 0.38, 0.34),
        (-3.5, 0, 0.13, 0.64, 0.58),
        (-3.15, 0, 0.14, 0.68, 0.62),
        (-2.85, 0, 0.13, 0.52, 0.48),
        (-2.68, 0, 0.12, 0.26, 0.24),
    ], 32, [glass], n=2.0)
    smooth(canopy, 1)
    parts.append(canopy)
    # A pilot seat silhouette inside the bubble.
    seat = box("seat", (0, 0.0, -3.05), (0.18, 0.28, 0.14), [trim], 0.03)
    parts.append(seat)

    # Tail boom in paint, with a fin and a tail light.
    boom = loft("boom", [
        (0.3, 0, 0.04, 0.15, 0.15),
        (2.0, 0, 0.04, 0.11, 0.11),
        (3.7, 0, 0.04, 0.065, 0.065),
        (3.85, 0, 0.04, 0.05, 0.05),
    ], 16, [paint], n=2.0)
    smooth(boom, 1)
    parts.append(boom)
    textured.append(boom)
    fin = loft("fin", [
        (3.0, 0, 0.12, 0.025, 0.02),
        (3.4, 0, 0.36, 0.022, 0.3),
        (3.8, 0, 0.42, 0.015, 0.38),
        (3.88, 0, 0.42, 0.0, 0.0),
    ], 8, [paint], n=2.0)
    smooth(fin, 1)
    parts.append(fin)
    textured.append(fin)

    # Front wings: long, slim, swept back; rear wings shorter, nearly straight.
    front = [(-0.35, -1.95), (-4.2, -2.75), (-4.45, -2.35), (-0.35, -1.15)]
    rear = [(-0.3, -0.7), (-3.4, -0.1), (-3.5, 0.3), (-0.3, -0.15)]
    w1 = mirror_x(airfoil_wing("wing_front", front, 0.12, 0.09, 0.14, [paint]))
    w2 = mirror_x(airfoil_wing("wing_rear", rear, 0.06, 0.09, 0.08, [paint]))
    for w in (w1, w2):
        smooth(w, 1, angle=35)
        parts.append(w)
        textured.append(w)
    # Wing roots fair into the body.
    for z in (-1.6, -0.45):
        root = loft("wing_root", [
            (z - 0.45, 0, 0.05, 0.3, 0.06),
            (z, 0, 0.08, 0.55, 0.1),
            (z + 0.45, 0, 0.05, 0.3, 0.06),
        ], 16, [hull], n=2.0)
        smooth(root, 1)
        parts.append(root)
        textured.append(root)

    # Wingtip pods with navigation lights.
    front_tip_y = 0.12 + (4.3 - 0.35) * math.tan(0.14)
    rear_tip_y = 0.06 + (3.45 - 0.3) * math.tan(0.08)
    for side in (-1, 1):
        for (x, y, z, length) in ((4.36, front_tip_y, -2.55, 0.5), (3.47, rear_tip_y, 0.05, 0.4)):
            pod = loft("tip_pod", [
                (z - length / 2, side * x, y, 0.0, 0.0),
                (z - length / 2 + 0.06, side * x, y, 0.05, 0.05),
                (z + length / 2, side * x, y, 0.06, 0.06),
                (z + length / 2 + 0.03, side * x, y, 0.0, 0.0),
            ], 10, [hull], n=2.0)
            smooth(pod, 1)
            parts.append(pod)
            textured.append(pod)

    # Twin engine pods under the wing roots, with intakes and nozzles.
    for side in (-1, 1):
        x = side * 0.64
        pod = loft("engine_pod", [
            (-1.15, x, -0.2, 0.12, 0.12),
            (-1.0, x, -0.2, 0.2, 0.2),
            (-0.2, x, -0.2, 0.23, 0.23),
            (0.3, x, -0.2, 0.22, 0.22),
            (0.45, x, -0.2, 0.19, 0.19),
        ], 20, [hull], n=2.0, cap_start=False, cap_end=False)
        pod.modifiers.new("solid", "SOLIDIFY").thickness = 0.02
        smooth(pod, 1)
        parts.append(pod)
        textured.append(pod)
        intake = loft("intake", [
            (-1.1, x, -0.2, 0.11, 0.11),
            (-0.9, x, -0.2, 0.05, 0.05),
        ], 16, [trim], n=2.0, cap_start=False)
        parts.append(intake)
        # Compressor face inside the intake.
        fan = cylinder("fan", (x, -0.2, -0.95), 0.1, 0.02, [trim], 24)
        parts.append(fan)
        nozzle = loft("nozzle", [
            (0.42, x, -0.2, 0.19, 0.19),
            (0.62, x, -0.2, 0.16, 0.16),
        ], 20, [trim], n=2.0, cap_start=False, cap_end=False)
        nozzle.modifiers.new("solid", "SOLIDIFY").thickness = 0.015
        parts.append(nozzle)
        core = cylinder("nozzle_glow", (x, -0.2, 0.5), 0.14, 0.03, [glow], 20)
        parts.append(core)
        # Pylon joining pod and wing.
        pylon = box("pylon", (x, -0.02, -0.4), (0.04, 0.12, 0.45), [hull], 0.02)
        parts.append(pylon)
        textured.append(pylon)
        empty(f"engine_{'L' if side < 0 else 'R'}", (x, -0.2, 0.62))

    # Small details: antenna, belly sensor, vents and a tail light.
    antenna = cylinder("antenna", (0.0, 0.75, -1.6), 0.012, 0.6, [trim], 6, axis="y")
    antenna.rotation_euler = (math.radians(-15), 0, 0)
    parts.append(antenna)
    sensor = loft("sensor", [
        (-2.6, 0, -0.42, 0.0, 0.0),
        (-2.45, 0, -0.42, 0.08, 0.05),
        (-2.1, 0, -0.42, 0.08, 0.05),
        (-2.0, 0, -0.42, 0.0, 0.0),
    ], 12, [trim], n=2.0)
    smooth(sensor, 1)
    parts.append(sensor)
    for side in (-1, 1):
        for k in range(4):
            vent = box("vent", (side * 0.42, 0.12, -1.9 + k * 0.14), (0.03, 0.04, 0.05), [trim], 0.008)
            parts.append(vent)
    tail = cylinder("tail_light", (0, 0.04, 3.9), 0.05, 0.08, [lights], 12)
    parts.append(tail)

    # Light anchors used by the game for coloured navigation lights.
    empty("light_red", (-4.36, front_tip_y, -2.82))
    empty("light_green", (4.36, front_tip_y, -2.82))
    empty("light_white", (0, 0.04, 3.95))
    empty("headlight", (0, -0.3, -3.6))
    return parts, textured, (hull, paint)


# ---------------------------------------------------------------- bake

def join(objs, name):
    for o in objs:
        apply_modifiers(o)
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    obj.name = name
    obj.data.name = name
    return obj


def unwrap(obj):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    # Caps are n-gons; glTF tangents need triangles.
    bpy.ops.mesh.quads_convert_to_tris(quad_method="BEAUTY", ngon_method="BEAUTY")
    bpy.ops.uv.smart_project(angle_limit=math.radians(55), island_margin=0.006)
    bpy.ops.object.mode_set(mode="OBJECT")


def bake(obj, materials, prefix="pixie"):
    """Bake base colour, roughness and normal of the procedural materials into
    one texture set, then rewire the materials to use the images."""
    images = {}
    for kind, colorspace in (("color", "sRGB"), ("rough", "Non-Color"), ("normal", "Non-Color")):
        img = bpy.data.images.new(f"{prefix}_{kind}", TEX, TEX, alpha=False, float_buffer=False)
        img.colorspace_settings.name = colorspace
        images[kind] = img
    scene = bpy.context.scene
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    targets = {}
    for m in materials:
        n = m.node_tree.nodes.new("ShaderNodeTexImage")
        n.location = (900, 400)
        targets[m.name] = n
    # Every material on the object needs an active image to bake into; the
    # untextured ones (glass, glow, trim, lights) get a throwaway image.
    scratch = bpy.data.images.new("scratch", 64, 64)
    for slot in obj.material_slots:
        m = slot.material
        if m is not None and m.name not in targets:
            n = m.node_tree.nodes.new("ShaderNodeTexImage")
            n.image = scratch
            m.node_tree.nodes.active = n
    for kind, pass_type in (("color", "DIFFUSE"), ("rough", "ROUGHNESS"), ("normal", "NORMAL")):
        for m in materials:
            t = targets[m.name]
            t.image = images[kind]
            m.node_tree.nodes.active = t
            t.select = True
        settings = scene.render.bake
        settings.margin = 8
        if pass_type == "DIFFUSE":
            settings.use_pass_direct = False
            settings.use_pass_indirect = False
            settings.use_pass_color = True
        print(f"baking {kind} at {TEX}px", flush=True)
        kwargs = {"pass_filter": {"COLOR"}} if pass_type == "DIFFUSE" else {}
        bpy.ops.object.bake(type=pass_type, margin=8, use_clear=True, **kwargs)
        images[kind].pack()
        if os.environ.get("PIXIE_DEBUG"):
            images[kind].filepath_raw = f"/tmp/bake_{prefix}_{kind}.png"
            images[kind].file_format = "PNG"
            images[kind].save()

    # Replace each procedural material with an image-driven one.
    for m in materials:
        nt = m.node_tree
        metallic = nt.nodes["Principled BSDF"].inputs["Metallic"].default_value
        nt.nodes.clear()
        out = node(nt, "ShaderNodeOutputMaterial", (600, 0))
        bsdf = node(nt, "ShaderNodeBsdfPrincipled", (300, 0))
        nt.links.new(bsdf.outputs[0], out.inputs[0])
        col = node(nt, "ShaderNodeTexImage", (-300, 200), image=images["color"])
        rough = node(nt, "ShaderNodeTexImage", (-300, -50), image=images["rough"])
        nrm = node(nt, "ShaderNodeTexImage", (-300, -300), image=images["normal"])
        nmap = node(nt, "ShaderNodeNormalMap", (0, -300))
        nt.links.new(col.outputs[0], bsdf.inputs["Base Color"])
        nt.links.new(rough.outputs[0], bsdf.inputs["Roughness"])
        nt.links.new(nrm.outputs[0], nmap.inputs["Color"])
        nt.links.new(nmap.outputs[0], bsdf.inputs["Normal"])
        bsdf.inputs["Metallic"].default_value = metallic


def main():
    reset()
    parts, textured, mats = build()
    # Mirror and subdivision modifiers are applied before joining.
    ship = join(parts, "pixie")
    unwrap(ship)
    bake(ship, list(mats))
    tris = sum(len(p.vertices) - 2 for p in ship.data.polygons)
    print(f"pixie: {tris} triangles", flush=True)
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=OUT,
        export_format="GLB",
        export_yup=True,
        export_apply=True,
        export_image_format="AUTO",
        export_tangents=True,
        export_extras=False,
    )
    print(f"wrote {OUT}", flush=True)


if __name__ == "__main__":
    try:
        main()
    except Exception:
        import traceback
        traceback.print_exc()
        sys.exit(1)
