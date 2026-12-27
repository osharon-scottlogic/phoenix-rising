"""Build the Hornet "Striker" and export it to godot/assets/ships/hornet.glb.

Run from the repository root the same way as build_pixie.py:

    .bpy/bin/python tools/blender/build_hornet.py

The shape is sketch 2 from sketch_hornet.py, picked by the team: a 12 m
fighter with forward-swept wings, canards, canted twin fins, side intakes, a
long blended canopy and twin nozzles. Engine 1 (lift) is a pair of fans in the
wing roots, grilled on top and glowing underneath (`glow_lift` material and
`lift_*` nodes); engine 2 (forward) is the twin nozzles (`glow` material and
`engine_*` nodes). An empty extension port sits on the belly (`port_main`),
with nothing attached (SHIPS.md section 8).

Panel lines, rivets, wear and grime are baked into one PBR texture set shared
by `hull` and `paint`, exactly as for the Pixie. Conventions as in
build_pixie.py: 1 unit = 1 m, +Y up, nose along -Z in Godot, `g(x, y, z)`
converts game coordinates to Blender ones.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))

import bpy  # noqa: E402,I001
import bmesh  # noqa: E402
from mathutils import Vector  # noqa: E402

from build_pixie import (  # noqa: E402
    ROOT, g, reset, new_object, smooth, loft, airfoil_wing, mirror_x, box, cylinder,
    empty, panel_material, simple_material, join, unwrap, bake,
)

OUT = os.path.join(ROOT, "godot", "assets", "ships", "hornet.glb")

# Wing geometry shared by the wing, its fairings, tip pods and lights.
WING_PLAN = [(-0.9, 1.0), (-5.0, -1.0), (-5.0, -0.1), (-0.9, 3.5)]
WING_Y = 0.0
WING_DIHEDRAL = math.radians(-3)
TIP_Y = WING_Y + (5.0 - 0.9) * math.tan(WING_DIHEDRAL)
LIFT_X, LIFT_Z, LIFT_R = 2.05, 1.75, 0.62


# ---------------------------------------------------------------- shapes

def plate(name, quad, thickness, mats, bevel=0.02):
    """A flat slab through four game-space corners, for fins and splitters."""
    pts = [Vector(p) for p in quad]
    n = (pts[1] - pts[0]).cross(pts[3] - pts[0]).normalized() * (thickness / 2)
    bm = bmesh.new()
    top = [bm.verts.new(g(*(p + n))) for p in pts]
    bot = [bm.verts.new(g(*(p - n))) for p in pts]
    bm.faces.new(top)
    bm.faces.new(list(reversed(bot)))
    for i in range(4):
        j = (i + 1) % 4
        bm.faces.new((top[i], bot[i], bot[j], top[j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    obj = new_object(name, bm, mats)
    if bevel:
        b = obj.modifiers.new("bevel", "BEVEL")
        b.width = bevel
        b.segments = 2
    return obj


def fin_profile(name, root, tip_dir, chord_root, chord_tip, height, sweep, thickness, mats):
    """A tapered fin from a root line along +z, rising along tip_dir, with an
    airfoil-ish lens section (thick middle, thin edges)."""
    rx, ry, rz = root
    d = Vector(tip_dir).normalized()
    side = Vector((d.y, -d.x, 0)) if abs(d.z) < 0.99 else Vector((1, 0, 0))
    bm = bmesh.new()
    rows = []
    steps = 6
    for si in range(2):
        h = height * si
        c = chord_root if si == 0 else chord_tip
        z0 = rz + sweep * si
        base = Vector((rx, ry, 0)) + d * h
        t = thickness * (1.0 if si == 0 else 0.6)
        top, bot = [], []
        for ci in range(steps + 1):
            u = ci / steps
            half = max(t * 2.0 * math.sqrt(max(u, 1e-6)) * (1 - u), 0.003)
            p = Vector((base.x, base.y, z0 + c * u))
            top.append(bm.verts.new(g(*(p + side * half))))
            bot.append(bm.verts.new(g(*(p - side * half))))
        rows.append((top, bot))
    (t0, b0), (t1, b1) = rows
    for ci in range(steps):
        bm.faces.new((t0[ci], t0[ci + 1], t1[ci + 1], t1[ci]))
        bm.faces.new((b1[ci], b1[ci + 1], b0[ci + 1], b0[ci]))
    for top, bot in rows:
        for ci in range(steps):
            bm.faces.new((top[ci], bot[ci], bot[ci + 1], top[ci + 1]))
    for i in (0, steps):
        bm.faces.new((t0[i], b0[i], b1[i], t1[i]))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return new_object(name, bm, mats)


def ycyl(name, at, radius, depth, mats, verts=24):
    """A cylinder with its axis along game y (up)."""
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=verts, radius1=radius, radius2=radius, depth=depth)
    obj = new_object(name, bm, mats)
    obj.location = g(*at)
    return obj


def ring_y(name, at, r_out, r_in, depth, mats, verts=32):
    """A flat ring (washer) with its axis along game y."""
    bm = bmesh.new()
    outer = bmesh.ops.create_circle(bm, segments=verts, radius=r_out)["verts"]
    inner = bmesh.ops.create_circle(bm, segments=verts, radius=r_in)["verts"]
    for i in range(verts):
        j = (i + 1) % verts
        bm.faces.new((outer[i], outer[j], inner[j], inner[i]))
    bmesh.ops.solidify(bm, geom=bm.faces[:], thickness=depth)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    obj = new_object(name, bm, mats)
    obj.location = g(*at)
    return obj


def rod(name, a, b, r, mats, sides=8):
    return loft(name, [(a[2], a[0], a[1], r, r), (b[2], b[0], b[1], r, r)], sides, mats, n=2.0)


# ---------------------------------------------------------------- the ship

def build():
    hull = panel_material("hull", (0.33, 0.34, 0.36), 0.75, 0.42, 0.25, scale=1.1)
    paint = panel_material("paint", (0.78, 0.78, 0.78), 0.25, 0.38, 0.45, scale=1.1)
    trim = simple_material("trim", (0.05, 0.05, 0.055), 0.6, 0.55)
    glass = simple_material("glass", (0.02, 0.04, 0.06), 0.0, 0.03, alpha=0.55)
    glow = simple_material("glow", (0.1, 0.12, 0.2), 0.0, 0.4, emission=(0.45, 0.7, 1.0), strength=6.0)
    glow_lift = simple_material("glow_lift", (0.1, 0.12, 0.2), 0.0, 0.4, emission=(0.45, 0.7, 1.0), strength=6.0)
    lights = simple_material("lights", (0.9, 0.9, 0.9), 0.0, 0.2, emission=(1.0, 1.0, 1.0), strength=4.0)

    parts = []
    textured = []

    def add(obj, tex=True):
        parts.append(obj)
        if tex:
            textured.append(obj)
        return obj

    # Fuselage: pointed nose, slab sides, widest over the wing roots.
    body = add(loft("body", [
        (-6.0, 0, -0.05, 0.0, 0.0),
        (-5.8, 0, -0.04, 0.12, 0.1),
        (-5.5, 0, -0.02, 0.28, 0.22),
        (-5.0, 0, 0.02, 0.45, 0.36),
        (-4.5, 0, 0.05, 0.6, 0.48),
        (-3.8, 0, 0.08, 0.74, 0.6),
        (-3.0, 0, 0.1, 0.85, 0.68),
        (-2.0, 0, 0.1, 0.94, 0.71),
        (-1.0, 0, 0.1, 1.0, 0.72),
        (0.3, 0, 0.08, 1.04, 0.7),
        (1.5, 0, 0.05, 1.05, 0.68),
        (2.8, 0, 0.02, 1.0, 0.63),
        (4.0, 0, 0.0, 0.95, 0.58),
        (5.0, 0, 0.0, 0.9, 0.53),
        (5.45, 0, 0.0, 0.86, 0.5),
    ], 24, [hull], n=2.7))
    smooth(body, 2, angle=60)

    # Long canopy blended into the nose, with a frame and a pilot seat.
    canopy_rings = [
        (-4.8, 0, 0.42, 0.0, 0.0),
        (-4.55, 0, 0.45, 0.22, 0.17),
        (-4.2, 0, 0.5, 0.35, 0.28),
        (-3.7, 0, 0.55, 0.45, 0.37),
        (-3.2, 0, 0.58, 0.5, 0.42),
        (-2.7, 0, 0.59, 0.49, 0.41),
        (-2.2, 0, 0.58, 0.45, 0.38),
        (-1.8, 0, 0.54, 0.32, 0.27),
        (-1.4, 0, 0.5, 0.0, 0.0),
    ]
    canopy = add(loft("canopy", canopy_rings, 32, [glass], n=2.0), tex=False)
    smooth(canopy, 1)
    for z, w, h, cy in ((-3.95, 0.42, 0.34, 0.53), (-2.45, 0.49, 0.41, 0.6)):
        frame = add(loft("canopy_frame", [(z - 0.04, 0, cy, w + 0.025, h + 0.025),
                                           (z + 0.04, 0, cy, w + 0.025, h + 0.025)],
                         32, [trim], n=2.0, cap_start=False, cap_end=False), tex=False)
        frame.modifiers.new("solid", "SOLIDIFY").thickness = 0.03
    sill = add(loft("canopy_sill", [(-4.75, 0, 0.42, 0.06, 0.03), (-4.2, 0, 0.45, 0.4, 0.05),
                                    (-2.7, 0, 0.5, 0.55, 0.05), (-1.5, 0, 0.5, 0.12, 0.03)],
                    24, [trim], n=3.0), tex=False)
    smooth(sill, 1)
    add(box("seat", (0, 0.5, -2.7), (0.22, 0.32, 0.18), [trim], 0.04), tex=False)
    add(box("headrest", (0, 0.88, -2.58), (0.14, 0.1, 0.06), [trim], 0.03), tex=False)
    add(box("console", (0, 0.55, -3.7), (0.28, 0.08, 0.16), [trim], 0.03), tex=False)

    # Dorsal spine in paint, from behind the canopy to the tail.
    spine = add(loft("spine", [
        (-1.7, 0, 0.6, 0.0, 0.0),
        (-1.2, 0, 0.68, 0.24, 0.1),
        (-0.4, 0, 0.74, 0.32, 0.13),
        (2.0, 0, 0.72, 0.36, 0.12),
        (4.0, 0, 0.62, 0.34, 0.1),
        (5.4, 0, 0.47, 0.22, 0.06),
    ], 16, [paint], n=2.4))
    smooth(spine, 1)

    # Side intakes with boundary-layer splitters and compressor faces.
    for s in (-1, 1):
        intake = add(loft("intake", [
            (-2.7, s * 1.18, -0.15, 0.3, 0.4),
            (-2.2, s * 1.22, -0.13, 0.36, 0.46),
            (-1.0, s * 1.24, -0.1, 0.38, 0.48),
            (0.4, s * 1.18, -0.07, 0.34, 0.44),
            (1.4, s * 1.02, -0.05, 0.24, 0.34),
        ], 20, [hull], n=3.0))
        smooth(intake, 1)
        lip = add(loft("intake_lip", [(-2.76, s * 1.18, -0.15, 0.31, 0.41), (-2.62, s * 1.18, -0.15, 0.31, 0.41)],
                       20, [trim], n=3.0, cap_start=False, cap_end=False), tex=False)
        lip.modifiers.new("solid", "SOLIDIFY").thickness = 0.03
        add(box("intake_mouth", (s * 1.18, -0.15, -2.6), (0.27, 0.37, 0.02), [trim], 0.0), tex=False)
        add(cylinder("compressor", (s * 1.18, -0.15, -2.57), 0.2, 0.02, [hull], 20), tex=False)
        add(plate("splitter", [(s * 0.86, -0.5, -2.85), (s * 0.86, 0.22, -2.85),
                               (s * 0.86, 0.25, -2.0), (s * 0.86, -0.5, -2.0)], 0.03, [hull], bevel=0.01))
        # Spill vents on top of each intake.
        for k in range(4):
            add(box("vent", (s * 1.2, 0.36, -1.6 + k * 0.18), (0.14, 0.02, 0.05), [trim], 0.008), tex=False)

    # Forward-swept wings, root fairings and wingtip pods.
    w = airfoil_wing("wing", WING_PLAN, WING_Y, 0.1, WING_DIHEDRAL, [paint], chord_steps=10, span_steps=8)
    mirror_x(w)
    smooth(w, 1, angle=35)
    add(w)
    for s in (-1, 1):
        fair = add(loft("wing_fairing", [
            (0.4, s * 0.92, 0.0, 0.0, 0.0),
            (1.0, s * 0.98, 0.0, 0.22, 0.16),
            (2.6, s * 0.98, 0.0, 0.26, 0.18),
            (3.8, s * 0.95, 0.0, 0.14, 0.1),
            (4.2, s * 0.92, 0.0, 0.0, 0.0),
        ], 16, [hull], n=2.2))
        smooth(fair, 1)
        tip_front, tip_back = WING_PLAN[1][1], WING_PLAN[2][1]
        pod = add(loft("tip_pod", [
            (tip_front - 0.35, s * 5.02, TIP_Y, 0.0, 0.0),
            (tip_front - 0.2, s * 5.02, TIP_Y, 0.06, 0.06),
            (tip_back + 0.2, s * 5.02, TIP_Y, 0.08, 0.08),
            (tip_back + 0.45, s * 5.02, TIP_Y, 0.04, 0.04),
            (tip_back + 0.5, s * 5.02, TIP_Y, 0.0, 0.0),
        ], 12, [hull], n=2.0))
        smooth(pod, 1)
        # Trailing-edge flaperon hinge strip.
        root_back, tip_back_pt = Vector(WING_PLAN[3]), Vector(WING_PLAN[2])
        for k in range(2):
            a = root_back.lerp(tip_back_pt, 0.12 + k * 0.42)
            b = root_back.lerp(tip_back_pt, 0.5 + k * 0.42)
            ya = WING_Y + (abs(a.x) - 0.9) * math.tan(WING_DIHEDRAL) + 0.035
            yb = WING_Y + (abs(b.x) - 0.9) * math.tan(WING_DIHEDRAL) + 0.035
            add(rod("hinge", (s * abs(a.x), ya, a.y - 0.42), (s * abs(b.x), yb, b.y - 0.42), 0.018, [trim]),
                tex=False)

    # Lift engine (engine 1): a fan in each wing root, grilled on top and
    # glowing underneath.
    for s in (-1, 1):
        x = s * LIFT_X
        pod = add(loft("lift_pod", [
            (LIFT_Z - 1.15, x, -0.04, 0.0, 0.0),
            (LIFT_Z - 0.75, x, -0.04, 0.62, 0.12),
            (LIFT_Z, x, -0.04, LIFT_R + 0.16, 0.16),
            (LIFT_Z + 0.75, x, -0.04, 0.62, 0.12),
            (LIFT_Z + 1.15, x, -0.04, 0.0, 0.0),
        ], 24, [paint], n=2.2))
        smooth(pod, 1)
        add(ring_y("lift_ring", (x, 0.11, LIFT_Z), LIFT_R + 0.06, LIFT_R, 0.03, [hull]))
        add(ring_y("lift_ring_low", (x, -0.19, LIFT_Z), LIFT_R + 0.06, LIFT_R, 0.03, [hull]))
        add(ycyl("lift_well", (x, -0.04, LIFT_Z), LIFT_R, 0.3, [trim], 32), tex=False)
        add(ycyl("lift_hub", (x, 0.08, LIFT_Z), 0.16, 0.08, [hull], 16))
        for k in range(-4, 5):
            dz = k * LIFT_R / 4.6
            half = math.sqrt(max(LIFT_R ** 2 - dz ** 2, 0.0)) - 0.02
            if half > 0.05:
                add(box("louvre", (x, 0.12, LIFT_Z + dz), (half, 0.015, 0.035), [trim], 0.005), tex=False)
        add(ycyl("lift_glow", (x, -0.2, LIFT_Z), LIFT_R - 0.04, 0.02, [glow_lift], 32), tex=False)
        empty(f"lift_{'L' if s < 0 else 'R'}", (x, -0.25, LIFT_Z))

    # Canards just ahead of the intakes.
    can = airfoil_wing("canard", [(-0.85, -4.05), (-2.3, -3.35), (-2.3, -2.85), (-0.85, -3.0)],
                       0.32, 0.08, 0.0, [hull], chord_steps=6, span_steps=4)
    mirror_x(can)
    smooth(can, 1, angle=35)
    add(can)

    # Twin fins canted outwards, with rudders and tip lights.
    cant = math.radians(22)
    for s in (-1, 1):
        d = (s * math.sin(cant), math.cos(cant), 0.0)
        fin = add(fin_profile("fin", (s * 0.66, 0.5, 3.0), d, 2.5, 0.85, 1.75, 1.65, 0.07, [paint]))
        smooth(fin, 1, angle=35)
        top = Vector((s * 0.66, 0.5, 0)) + Vector(d) * 1.75
        add(rod("rudder_hinge", (s * 0.66 + d[0] * 0.25, 0.5 + d[1] * 0.25, 5.0),
                (top.x - d[0] * 0.1, top.y - d[1] * 0.1, 5.05), 0.02, [trim]), tex=False)
        add(cylinder("fin_light", (top.x, top.y - 0.03, 5.3), 0.035, 0.12, [lights], 8), tex=False)

    # Twin nozzles (engine 2) with turbine faces and glowing cores.
    for s in (-1, 1):
        x = s * 0.45
        shell = add(loft("nozzle", [
            (5.2, x, 0.0, 0.44, 0.44),
            (5.5, x, 0.0, 0.43, 0.43),
            (6.0, x, 0.0, 0.37, 0.37),
        ], 24, [trim], n=2.0, cap_start=False, cap_end=False), tex=False)
        shell.modifiers.new("solid", "SOLIDIFY").thickness = 0.03
        for k in range(12):  # nozzle petals
            a = 2 * math.pi * k / 12
            add(box("petal", (x + math.cos(a) * 0.4, math.sin(a) * 0.4, 5.75), (0.05, 0.012, 0.22), [hull], 0.004),
                tex=False)
            parts[-1].rotation_euler = (0, math.pi / 2 - a, 0)
        add(cylinder("turbine", (x, 0.0, 5.55), 0.36, 0.04, [trim], 24), tex=False)
        add(cylinder("nozzle_glow", (x, 0.0, 5.62), 0.3, 0.03, [glow], 24), tex=False)
        empty(f"engine_{'L' if s < 0 else 'R'}", (x, 0.0, 6.0))

    # Empty extension port on the belly: a recessed socket with locking lugs.
    port_rim = add(box("port_rim", (0, -0.71, 0.2), (0.42, 0.04, 0.78), [hull], 0.02))
    add(box("port_socket", (0, -0.74, 0.2), (0.34, 0.03, 0.7), [trim], 0.01), tex=False)
    for sx in (-1, 1):
        for sz in (-1, 1):
            add(cylinder("port_lug", (sx * 0.24, -0.77, 0.2 + sz * 0.5), 0.05, 0.04, [hull], 10, axis="y"), tex=False)
    add(box("port_connector", (0, -0.77, 0.2), (0.12, 0.015, 0.08), [hull], 0.005), tex=False)
    del port_rim
    empty("port_main", (0, -0.78, 0.2))

    # Small details: pitot probe, nose sensor, antenna, tail light.
    add(rod("pitot", (0, -0.05, -6.6), (0, -0.05, -5.9), 0.018, [trim]), tex=False)
    sensor = add(loft("sensor", [(-5.0, 0, -0.38, 0.0, 0.0), (-4.8, 0, -0.38, 0.12, 0.07),
                                 (-4.2, 0, -0.36, 0.12, 0.07), (-4.0, 0, -0.34, 0.0, 0.0)],
                      12, [trim], n=2.0), tex=False)
    smooth(sensor, 1)
    antenna = add(cylinder("antenna", (0.0, 1.0, 1.2), 0.014, 0.55, [trim], 6, axis="y"), tex=False)
    antenna.rotation_euler = (math.radians(-20), 0, 0)
    add(cylinder("tail_light", (0, 0.45, 5.45), 0.05, 0.08, [lights], 12), tex=False)

    # Anchors the game uses for lights.
    tip_light_z = WING_PLAN[1][1] - 0.3
    empty("light_red", (-5.02, TIP_Y, tip_light_z))
    empty("light_green", (5.02, TIP_Y, tip_light_z))
    empty("light_white", (0, 0.5, 5.5))
    empty("headlight", (0, -0.35, -5.2))
    return parts, textured, (hull, paint)


def main():
    reset()
    parts, textured, mats = build()
    ship = join(parts, "hornet")
    unwrap(ship)
    if not os.environ.get("HORNET_NO_BAKE"):
        bake(ship, list(mats), prefix="hornet")
    tris = sum(len(p.vertices) - 2 for p in ship.data.polygons)
    print(f"hornet: {tris} triangles", flush=True)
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
