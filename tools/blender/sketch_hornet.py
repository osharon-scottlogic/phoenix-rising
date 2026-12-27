"""Blockout sketches for the Hornet, to choose a direction before building the
real model (SHIPS.md section 8).

Builds five rough designs, about 12 m long, from the same shape helpers as
build_pixie.py and renders each one from four angles into
build/hornet-sketches/ (or the folder in HORNET_SKETCH_OUT). No textures,
no export: these are for choosing, not for the game.

    .bpy/bin/python tools/blender/sketch_hornet.py

Colours: dark grey hull, yellow paint (tinted per player in the game), blue
glass, blue engine glow, orange rim around the empty extension port.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))

import bpy  # noqa: E402,I001
import bmesh  # noqa: E402
from mathutils import Vector  # noqa: E402

from build_pixie import (  # noqa: E402
    ROOT, g, loft, airfoil_wing, mirror_x, box, cylinder, empty, new_object,
    smooth, simple_material,
)

OUT = os.environ.get("HORNET_SKETCH_OUT", os.path.join(ROOT, "build", "hornet-sketches"))
SAMPLES = int(os.environ.get("HORNET_SKETCH_SAMPLES", "24"))


# ---------------------------------------------------------------- helpers

def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = SAMPLES
    scene.cycles.use_denoising = True
    scene.view_settings.view_transform = "Standard"
    world = bpy.data.worlds.new("world")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs["Color"].default_value = (0.62, 0.65, 0.7, 1.0)
    bg.inputs["Strength"].default_value = 0.9
    scene.world = world
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy = 3.0
    sun.angle = math.radians(8)
    sun_obj = bpy.data.objects.new("sun", sun)
    sun_obj.rotation_euler = (math.radians(40), math.radians(-25), math.radians(-35))
    bpy.context.collection.objects.link(sun_obj)


def materials():
    return {
        "hull": simple_material("hull", (0.16, 0.17, 0.19), 0.7, 0.45),
        "paint": simple_material("paint", (0.85, 0.62, 0.05), 0.2, 0.4),
        "trim": simple_material("trim", (0.03, 0.03, 0.035), 0.5, 0.6),
        "glass": simple_material("glass", (0.03, 0.07, 0.12), 0.3, 0.08),
        "glow": simple_material("glow", (0.1, 0.12, 0.2), 0.0, 0.4, emission=(0.45, 0.7, 1.0), strength=8.0),
        "port": simple_material("port", (0.9, 0.35, 0.05), 0.0, 0.5, emission=(1.0, 0.4, 0.05), strength=1.5),
        "red": simple_material("red", (1, 0, 0), 0, 0.3, emission=(1.0, 0.05, 0.05), strength=10.0),
        "green": simple_material("green", (0, 1, 0), 0, 0.3, emission=(0.05, 1.0, 0.1), strength=10.0),
    }


def plate(name, quad, thickness, mats, bevel=0.03):
    """A flat slab through four game-space corners, for fins and stub wings."""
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


def tube(name, a, b, r, mats, sides=10):
    """A thin rod from game point a to b (struts, antennae, skids)."""
    return loft(name, [(a[2], a[0], a[1], r, r), (b[2], b[0], b[1], r, r)], sides, mats, n=2.0)


def disc(name, at, radius, depth, mats, axis="y", verts=24):
    """A cylinder with its axis along game y (up) or z (fore-aft)."""
    if axis == "y":
        bm = bmesh.new()
        bmesh.ops.create_cone(bm, cap_ends=True, segments=verts, radius1=radius, radius2=radius, depth=depth)
        obj = new_object(name, bm, mats)
        obj.location = g(*at)
        return obj
    return cylinder(name, at, radius, depth, mats, verts=verts, axis=axis)


def duct(name, at, radius, height, mats):
    bpy.ops.mesh.primitive_torus_add(major_radius=radius, minor_radius=height / 4,
                                     major_segments=40, minor_segments=12, location=g(*at))
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = (1, 1, 2.0)
    obj.data.materials.append(mats[0])
    for p in obj.data.polygons:
        p.use_smooth = True
    return obj


def lift_nozzle(name, at, radius, m):
    """A downward lift engine: a short housing with a glowing face below."""
    disc(name, at, radius, 0.3, [m["trim"]])
    disc(name + "_glow", (at[0], at[1] - 0.16, at[2]), radius * 0.8, 0.04, [m["glow"]])


def port(at, half_w, half_l, m):
    """The empty extension port on the belly: dark socket in an orange rim."""
    x, y, z = at
    box("port_rim", (x, y + 0.02, z), (half_w + 0.1, 0.04, half_l + 0.1), [m["port"]], 0.01)
    box("port_socket", (x, y - 0.01, z), (half_w, 0.04, half_l), [m["trim"]], 0.01)
    for sx in (-1, 1):
        for sz in (-1, 1):
            disc("port_lug", (x + sx * half_w * 0.7, y - 0.05, z + sz * half_l * 0.7), 0.06, 0.04, [m["hull"]], verts=8)
    empty("port_main", (x, y - 0.05, z))


def nav_lights(left, right, m):
    for at, mat in ((left, m["red"]), (right, m["green"])):
        bpy.ops.mesh.primitive_uv_sphere_add(radius=0.09, location=g(*at), segments=12, ring_count=8)
        bpy.context.active_object.data.materials.append(mat)


def wing(name, plan, y, thickness, dihedral, mat):
    w = airfoil_wing(name, plan, y, thickness, dihedral, [mat])
    mirror_x(w)
    smooth(w, 0, 40)
    return w


# ---------------------------------------------------------------- designs

def wasp(m):
    """1. Yellowjacket: head, thorax, wasp waist and a striped abdomen."""
    head = loft("head", [
        (-6.0, 0, 0.0, 0.0, 0.0), (-5.8, 0, 0.0, 0.45, 0.4), (-5.2, 0, 0.0, 0.85, 0.7),
        (-4.2, 0, 0.0, 0.9, 0.75), (-3.5, 0, 0.0, 0.6, 0.55),
    ], 24, [m["hull"]], n=2.3)
    smooth(head, 2)
    canopy = loft("canopy", [
        (-5.75, 0, 0.3, 0.0, 0.0), (-5.5, 0, 0.32, 0.45, 0.4), (-4.9, 0, 0.36, 0.7, 0.55),
        (-4.2, 0, 0.36, 0.62, 0.5), (-3.8, 0, 0.32, 0.0, 0.0),
    ], 24, [m["glass"]], n=2.0)
    smooth(canopy, 1)
    for s in (-1, 1):  # mandible-like chin guards and antennae
        loft("mandible", [(-5.9, s * 0.35, -0.35, 0.04, 0.05), (-5.2, s * 0.65, -0.45, 0.14, 0.12),
                          (-4.4, s * 0.75, -0.35, 0.1, 0.1)], 10, [m["paint"]], n=2.0)
        tube("antenna", (s * 0.3, 0.75, -4.8), (s * 0.9, 1.5, -6.4), 0.03, [m["trim"]])
    thorax = loft("thorax", [
        (-3.7, 0, 0.05, 0.6, 0.55), (-3.0, 0, 0.1, 1.15, 0.95), (-1.5, 0, 0.12, 1.3, 1.1),
        (0.0, 0, 0.1, 1.1, 0.95), (0.6, 0, 0.05, 0.5, 0.45),
    ], 28, [m["hull"]], n=2.4)
    smooth(thorax, 2)
    loft("spine", [(-3.2, 0, 0.9, 0.0, 0.0), (-2.6, 0, 1.05, 0.35, 0.2), (-0.3, 0, 1.0, 0.3, 0.18),
                   (0.4, 0, 0.6, 0.0, 0.0)], 12, [m["paint"]], n=2.2)
    loft("waist", [(0.4, 0, 0.05, 0.4, 0.38), (1.0, 0, 0.1, 0.3, 0.3), (1.6, 0, 0.15, 0.45, 0.42)],
         16, [m["trim"]], n=2.0)

    def r(z):  # abdomen radius profile
        t = (z - 1.4) / 4.6
        return 0.45 + 1.0 * math.sin(math.pi * min(t * 1.25, 1.0) ** 0.8) * (1 - t) ** 0.4 + 0.12 * (1 - t)

    rings = [(z, 0, 0.25, r(z) * 1.05, r(z) * 0.95) for z in [1.4 + 4.35 * k / 16 for k in range(17)]]
    abdomen = loft("abdomen", rings, 28, [m["hull"]], n=2.2)
    smooth(abdomen, 1)
    for z0, z1 in ((1.75, 2.45), (3.05, 3.75), (4.35, 5.0)):
        band = [(z, 0, 0.25, r(z) * 1.07, r(z) * 0.97) for z in [z0 + (z1 - z0) * k / 4 for k in range(5)]]
        stripe = loft("stripe", band, 28, [m["paint"]], n=2.2, cap_start=False, cap_end=False)
        smooth(stripe, 1)
    loft("nozzle", [(5.7, 0, 0.25, 0.35, 0.35), (6.0, 0, 0.25, 0.3, 0.3)], 20, [m["trim"]], n=2.0)
    disc("main_glow", (0, 0.25, 6.02), 0.24, 0.05, [m["glow"]], axis="z")
    empty("engine_main", (0, 0.25, 6.0))
    # Two pairs of swept-back wings rising from the thorax.
    wing("wing_front", [(-0.9, -2.8), (-5.1, -0.3), (-5.25, 0.7), (-0.9, -1.3)], 0.75, 0.09, math.radians(14), m["hull"])
    wing("wing_rear", [(-0.9, -1.1), (-3.9, 1.4), (-4.0, 2.1), (-0.9, -0.3)], 0.65, 0.09, math.radians(10), m["hull"])
    # Four downward lift nozzles and three pairs of leg-like skids.
    for s in (-1, 1):
        for z in (-2.5, -0.4):
            lift_nozzle("lift", (s * 0.75, -0.95, z), 0.3, m)
        for z in (-3.0, -1.4, 0.2):
            tube("leg", (s * 1.0, -0.4, z), (s * 1.55, -1.45, z + 0.3), 0.06, [m["trim"]])
    port((0, -1.08, -1.45), 0.35, 0.55, m)
    nav_lights((-5.25, 0.75 + 4.3 * math.tan(math.radians(14)), 0.4),
               (5.25, 0.75 + 4.3 * math.tan(math.radians(14)), 0.4), m)


def striker(m):
    """2. Striker: forward-swept fighter with canards and canted twin fins."""
    body = loft("body", [
        (-6.0, 0, -0.05, 0.0, 0.0), (-5.5, 0, -0.02, 0.28, 0.22), (-4.5, 0, 0.05, 0.6, 0.48),
        (-3.0, 0, 0.1, 0.85, 0.68), (-1.0, 0, 0.1, 1.0, 0.72), (1.5, 0, 0.05, 1.05, 0.68),
        (4.0, 0, 0.0, 0.95, 0.58), (5.5, 0, 0.0, 0.85, 0.5),
    ], 28, [m["hull"]], n=2.7)
    smooth(body, 2)
    canopy = loft("canopy", [
        (-4.8, 0, 0.42, 0.0, 0.0), (-4.2, 0, 0.5, 0.35, 0.28), (-3.2, 0, 0.58, 0.5, 0.42),
        (-2.2, 0, 0.58, 0.45, 0.38), (-1.4, 0, 0.5, 0.0, 0.0),
    ], 24, [m["glass"]], n=2.0)
    smooth(canopy, 1)
    loft("spine", [(-1.6, 0, 0.6, 0.0, 0.0), (-0.8, 0, 0.72, 0.3, 0.12), (4.0, 0, 0.6, 0.35, 0.1),
                   (5.4, 0, 0.45, 0.2, 0.06)], 12, [m["paint"]], n=2.2)
    for s in (-1, 1):
        intake = loft("intake", [(-2.6, s * 1.0, -0.15, 0.3, 0.4), (-1.0, s * 1.08, -0.1, 0.38, 0.48),
                                 (1.2, s * 0.95, -0.05, 0.3, 0.4)], 16, [m["hull"]], n=3.0)
        smooth(intake, 1)
        box("intake_mouth", (s * 1.0, -0.15, -2.62), (0.24, 0.32, 0.03), [m["trim"]], 0.02)
        # Fins canted outwards.
        c = math.radians(22)
        root = (s * 0.7, 0.55)
        tip = (s * (0.7 + 1.6 * math.sin(c)), 0.55 + 1.6 * math.cos(c))
        plate("fin", [(root[0], root[1], 3.0), (tip[0], tip[1], 4.6), (tip[0], tip[1], 5.4),
                      (root[0], root[1], 5.5)], 0.08, [m["paint"]])
        loft("nozzle", [(5.3, s * 0.45, 0.0, 0.42, 0.42), (6.0, s * 0.45, 0.0, 0.36, 0.36)], 20, [m["trim"]], n=2.0)
        disc("main_glow", (s * 0.45, 0.0, 6.02), 0.28, 0.05, [m["glow"]], axis="z")
        empty(f"engine_main_{'L' if s < 0 else 'R'}", (s * 0.45, 0, 6.0))
        # Lift fans buried in the wing roots, glowing on the underside.
        disc("lift_fan", (s * 2.0, 0.02, 1.9), 0.62, 0.22, [m["trim"]])
        disc("lift_glow", (s * 2.0, -0.11, 1.9), 0.5, 0.04, [m["glow"]])
    wing("wing", [(-0.9, 1.0), (-5.0, -1.0), (-5.0, -0.1), (-0.9, 3.5)], 0.0, 0.1, math.radians(-3), m["paint"])
    wing("canard", [(-0.9, -4.0), (-2.3, -3.3), (-2.3, -2.8), (-0.9, -3.0)], 0.15, 0.08, 0.0, m["hull"])
    port((0, -0.74, 0.2), 0.35, 0.7, m)
    tip_y = -4.1 * math.tan(math.radians(3))
    nav_lights((-5.0, tip_y, -0.6), (5.0, tip_y, -0.6), m)


def manta(m):
    """3. Manta: flying wing around a central pod, with down-turned tips."""
    wing("wing", [(0.0, -5.4), (-5.0, 2.8), (-4.9, 4.2), (0.0, 2.6)], 0.0, 0.11, math.radians(2), m["hull"])
    pod = loft("pod", [
        (-6.0, 0, 0.05, 0.0, 0.0), (-5.5, 0, 0.08, 0.4, 0.3), (-4.0, 0, 0.12, 0.85, 0.6),
        (-1.0, 0, 0.12, 1.0, 0.72), (2.5, 0, 0.1, 0.95, 0.62), (5.2, 0, 0.05, 0.85, 0.42),
    ], 28, [m["hull"]], n=2.8)
    smooth(pod, 2)
    canopy = loft("canopy", [
        (-4.9, 0, 0.42, 0.0, 0.0), (-4.3, 0, 0.5, 0.4, 0.26), (-3.2, 0, 0.6, 0.5, 0.36),
        (-2.2, 0, 0.58, 0.4, 0.3), (-1.6, 0, 0.5, 0.0, 0.0),
    ], 24, [m["glass"]], n=2.0)
    smooth(canopy, 1)
    loft("spine", [(-1.6, 0, 0.7, 0.0, 0.0), (-0.8, 0, 0.86, 0.5, 0.1), (2.5, 0, 0.74, 0.6, 0.08),
                   (5.2, 0, 0.5, 0.45, 0.05)], 12, [m["paint"]], n=3.0)
    box("exhaust", (0, 0.05, 5.15), (0.9, 0.22, 0.12), [m["trim"]], 0.04)
    box("main_glow", (0, 0.05, 5.28), (0.78, 0.12, 0.02), [m["glow"]], 0.0)
    empty("engine_main", (0, 0.05, 5.3))
    for s in (-1, 1):
        # Leading-edge paint chevrons.
        plate("chevron", [(s * 0.9, 0.42, -3.6), (s * 4.0, 0.2, 1.4), (s * 4.3, 0.2, 2.2),
                          (s * 0.9, 0.42, -2.4)], 0.04, [m["paint"]], bevel=0.0)
        # Down-turned tip fins.
        plate("tip_fin", [(s * 4.95, 0.15, 2.6), (s * 5.4, -1.1, 3.6), (s * 5.4, -1.1, 4.4),
                          (s * 4.9, 0.15, 4.25)], 0.08, [m["paint"]])
        for (x, z, rr) in ((2.0, 0.0, 0.55), (3.3, 2.3, 0.42)):
            disc("lift_fan", (s * x, 0.02, z), rr, 0.3, [m["trim"]])
            disc("lift_glow", (s * x, -0.15, z), rr * 0.8, 0.04, [m["glow"]])
    port((0, -0.62, -3.0), 0.3, 0.6, m)
    nav_lights((-5.4, -1.15, 4.0), (5.4, -1.15, 4.0), m)


def twin_boom(m):
    """4. Twin-boom: bubble-nosed nacelle, pusher engine, lift fans in the booms."""
    nacelle = loft("nacelle", [
        (-5.0, 0, 0.0, 0.7, 0.7), (-4.0, 0, 0.0, 0.95, 0.92), (-1.5, 0, 0.0, 1.0, 0.95),
        (1.0, 0, 0.0, 0.9, 0.85), (2.4, 0, 0.0, 0.7, 0.7),
    ], 28, [m["hull"]], n=2.3)
    smooth(nacelle, 2)
    canopy = loft("canopy", [
        (-6.0, 0, 0.05, 0.0, 0.0), (-5.85, 0, 0.05, 0.45, 0.42), (-5.4, 0, 0.08, 0.72, 0.68),
        (-4.7, 0, 0.12, 0.78, 0.74), (-4.1, 0, 0.15, 0.6, 0.58), (-3.7, 0, 0.18, 0.0, 0.0),
    ], 32, [m["glass"]], n=2.0)
    smooth(canopy, 1)
    loft("collar", [(-5.0, 0, 0.0, 0.78, 0.78), (-4.75, 0, 0.0, 0.82, 0.82)], 28, [m["paint"]], n=2.0)
    loft("spine", [(-3.6, 0, 0.8, 0.0, 0.0), (-2.8, 0, 1.0, 0.35, 0.2), (1.6, 0, 0.8, 0.3, 0.15),
                   (2.4, 0, 0.55, 0.0, 0.0)], 12, [m["paint"]], n=2.2)
    loft("shroud", [(2.2, 0, 0.0, 0.85, 0.85), (2.6, 0, 0.0, 0.95, 0.95), (3.4, 0, 0.0, 0.9, 0.9)],
         28, [m["trim"]], n=2.0, cap_end=False)
    disc("main_glow", (0, 0, 3.3), 0.75, 0.06, [m["glow"]], axis="z")
    empty("engine_main", (0, 0, 3.4))
    wing("wing", [(-0.9, -1.4), (-5.1, -0.9), (-5.1, 0.4), (-0.9, 0.9)], 0.15, 0.13, math.radians(4), m["paint"])
    for s in (-1, 1):
        x = s * 2.5
        boom = loft("boom", [
            (-2.8, x, 0.1, 0.0, 0.0), (-2.4, x, 0.1, 0.3, 0.3), (-1.4, x, 0.0, 0.62, 0.55),
            (0.8, x, 0.0, 0.62, 0.55), (2.0, x, 0.1, 0.32, 0.32), (6.0, x, 0.2, 0.2, 0.22),
        ], 20, [m["hull"]], n=2.2)
        smooth(boom, 1)
        lift_nozzle("lift", (x, -0.5, -0.3), 0.45, m)
        plate("fin", [(x, 0.3, 4.4), (x, 1.6, 5.3), (x, 1.6, 6.0), (x, 0.3, 6.1)], 0.08, [m["paint"]])
    plate("stabiliser", [(-2.5, 1.5, 5.25), (2.5, 1.5, 5.25), (2.5, 1.5, 5.95), (-2.5, 1.5, 5.95)], 0.08, [m["paint"]])
    port((0, -0.93, -1.6), 0.35, 0.6, m)
    tip_y = 0.15 + 4.2 * math.tan(math.radians(4))
    nav_lights((-5.1, tip_y, -0.3), (5.1, tip_y, -0.3), m)


def hover(m):
    """5. Hover gunship: tandem canopy, two big lift ducts on stub wings."""
    body = loft("body", [
        (-6.0, 0, -0.2, 0.0, 0.0), (-5.6, 0, -0.15, 0.4, 0.45), (-4.6, 0, -0.05, 0.65, 0.8),
        (-2.5, 0, 0.05, 0.78, 0.98), (-0.3, 0, 0.1, 0.85, 1.0), (1.5, 0, 0.2, 0.6, 0.72),
        (4.2, 0, 0.4, 0.28, 0.32), (5.8, 0, 0.45, 0.2, 0.24),
    ], 28, [m["hull"]], n=2.5)
    smooth(body, 2)
    for i, (z0, z1, cy, h) in enumerate(((-5.4, -3.4, 0.5, 0.45), (-3.6, -1.4, 0.75, 0.48))):
        c = loft(f"canopy{i}", [
            (z0, 0, cy, 0.0, 0.0), (z0 + 0.4, 0, cy + 0.05, 0.4, h * 0.8),
            ((z0 + z1) / 2, 0, cy + 0.1, 0.5, h), (z1, 0, cy + 0.05, 0.0, 0.0),
        ], 24, [m["glass"]], n=2.0)
        smooth(c, 1)
    hump = loft("engine_hump", [(-1.2, 0, 1.0, 0.0, 0.0), (-0.6, 0, 1.05, 0.48, 0.3),
                                (1.8, 0, 1.05, 0.5, 0.34), (2.8, 0, 0.95, 0.42, 0.3)], 20, [m["paint"]], n=2.4)
    smooth(hump, 1)
    disc("main_glow", (0, 0.95, 2.82), 0.26, 0.05, [m["glow"]], axis="z")
    empty("engine_main", (0, 0.95, 2.85))
    for s in (-1, 1):
        plate("stub_wing", [(s * 0.7, 0.25, -1.2), (s * 2.7, 0.35, -0.9), (s * 2.7, 0.35, 0.3),
                            (s * 0.7, 0.25, 0.6)], 0.22, [m["paint"]])
        x = s * 3.95
        duct("duct", (x, 0.3, -0.3), 1.2, 0.9, [m["hull"]])
        disc("fan", (x, 0.3, -0.3), 1.08, 0.12, [m["trim"]])
        disc("hub", (x, 0.3, -0.3), 0.3, 0.4, [m["hull"]])
        disc("lift_glow", (x, 0.05, -0.3), 1.0, 0.04, [m["glow"]])
        empty(f"lift_{'L' if s < 0 else 'R'}", (x, 0.0, -0.3))
        c = math.radians(38)
        root, tip = (s * 0.15, 0.55), (s * (0.15 + 1.4 * math.sin(c)), 0.55 + 1.4 * math.cos(c))
        plate("v_tail", [(root[0], root[1], 4.3), (tip[0], tip[1], 5.2), (tip[0], tip[1], 5.8),
                         (root[0], root[1], 5.8)], 0.07, [m["paint"]])
        tube("skid", (s * 0.85, -1.45, -3.2), (s * 0.85, -1.45, 1.6), 0.06, [m["trim"]])
        for z in (-2.4, 0.8):
            tube("strut", (s * 0.5, -0.8, z), (s * 0.85, -1.45, z), 0.05, [m["trim"]])
    port((0, -0.98, -3.9), 0.3, 0.45, m)
    nav_lights((-5.35, 0.3, -0.3), (5.35, 0.3, -0.3), m)


DESIGNS = [
    ("1-yellowjacket", wasp),
    ("2-striker", striker),
    ("3-manta", manta),
    ("4-twin-boom", twin_boom),
    ("5-hover-gunship", hover),
]


# ---------------------------------------------------------------- renders

def camera(name, at, ortho=None, rotation=None, lens=50):
    cam = bpy.data.cameras.new(name)
    if ortho:
        cam.type = "ORTHO"
        cam.ortho_scale = ortho
    else:
        cam.lens = lens
    obj = bpy.data.objects.new(name, cam)
    obj.location = g(*at)
    bpy.context.collection.objects.link(obj)
    if rotation is not None:
        obj.rotation_euler = rotation
    else:
        target = bpy.data.objects.get("aim") or empty("aim", (0, 0, 0))
        con = obj.constraints.new("TRACK_TO")
        con.target = target
        con.track_axis = "TRACK_NEGATIVE_Z"
        con.up_axis = "UP_Y"
    return obj


SHOTS = [
    ("front", dict(at=(-15, 11, -9), lens=50), (1600, 1000)),
    ("under", dict(at=(11, -8, 12), lens=50), (1000, 700)),
    ("side", dict(at=(-30, 0, 0), ortho=14.5), (1000, 500)),
    ("top", dict(at=(0, 30, 0), ortho=14.5, rotation=(0, 0, 0)), (1000, 1000)),
]


def main():
    only = os.environ.get("HORNET_SKETCH_ONLY")
    os.makedirs(OUT, exist_ok=True)
    for name, build in DESIGNS:
        if only and only not in name:
            continue
        reset()
        build(materials())
        scene = bpy.context.scene
        for shot, kw, (w, h) in SHOTS:
            scene.camera = camera(shot, **kw)
            scene.render.resolution_x = w
            scene.render.resolution_y = h
            scene.render.filepath = os.path.join(OUT, f"{name}-{shot}.png")
            bpy.ops.render.render(write_still=True)
            print(f"rendered {scene.render.filepath}", flush=True)


if __name__ == "__main__":
    try:
        main()
    except Exception:
        import traceback
        traceback.print_exc()
        sys.exit(1)
