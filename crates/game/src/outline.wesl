// Ink outlines: a dark line wherever depth jumps (silhouettes) or the
// surface turns sharply (creases), read from the main depth buffer and the
// normal prepass. Runs on the main camera before tonemapping. See `toon.rs`.

struct OutlineSettings {
    ink: vec4<f32>,
    // Line width in physical pixels.
    thickness: f32,
    // Camera near plane, to turn reverse-Z depth into distance.
    near: f32,
    // Creases further than this (metres) are left out, so far hills don't
    // turn into a black smudge. Silhouettes are drawn at any distance.
    crease_far: f32,
    _pad: f32,
}

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
// WebGL2 can only read a depth buffer as a plain float texture.
@if(WEBGL2)
@group(0) @binding(1) var depth_texture: texture_2d<f32>;
@if(!WEBGL2)
@group(0) @binding(1) var depth_texture: texture_depth_2d;
@group(0) @binding(2) var normal_texture: texture_2d<f32>;
@group(0) @binding(3) var<uniform> settings: OutlineSettings;
// Nearest-neighbour. WebGL2 treats a depth texture read without a
// non-filtering sampler as incomplete and returns zeros.
@group(0) @binding(4) var nearest: sampler;

// Bevy uses an infinite reverse-Z projection: depth = near / distance.
// The sky has depth 0.
fn raw_depth(p: vec2<i32>) -> f32 {
    @if(WEBGL2)
    return textureSampleLevel(
        depth_texture, nearest, (vec2<f32>(p) + 0.5) / vec2<f32>(textureDimensions(depth_texture)), 0.0
    ).x;
    @else
    return textureLoad(depth_texture, p, 0);
}

fn normal_at(p: vec2<i32>) -> vec3<f32> {
    return textureLoad(normal_texture, p, 0).xyz * 2.0 - vec3(1.0);
}

fn at(here: vec2<i32>, o: vec2<f32>, size: vec2<i32>) -> vec2<i32> {
    return clamp(here + vec2<i32>(round(o)), vec2(0), size - vec2(1));
}

@fragment
fn fragment(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(screen_texture));
    let here = vec2<i32>(frag.xy);
    let colour = textureLoad(screen_texture, here, 0);

    let z = raw_depth(here);
    let d = settings.near / max(z, 1e-7);
    let n = normal_at(here);
    let r = settings.thickness;
    var axes = array<vec2<f32>, 4>(
        vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(0.7, 0.7), vec2(-0.7, 0.7),
    );

    var edge = false;
    for (var i = 0; i < 4; i++) {
        let o = axes[i] * r;
        // Silhouettes. Reverse-Z depth changes linearly across a flat
        // surface on screen, so its second difference is ~0 there, even at
        // grazing angles. A big positive value means something is in front
        // of us on one side: we are the background pixel next to an edge,
        // so the line goes outside the object and thin parts keep their
        // colour.
        let za = raw_depth(at(here, o, size));
        let zb = raw_depth(at(here, -o, size));
        if za + zb - 2.0 * z > 0.25 * z + 1e-6 {
            edge = true;
        }
        // Creases: the surface turns sharply between us and the neighbour
        // on one side only, so the line is one pixel-run wide. Left out far
        // away, where the faces get too small.
        let p = at(here, o * 0.6, size);
        let dp = settings.near / max(raw_depth(p), 1e-7);
        if d < settings.crease_far && abs(dp - d) < 0.05 * d + 1.0 && dot(normal_at(p), n) < 0.6 {
            edge = true;
        }
    }
    return vec4(select(colour.rgb, settings.ink.rgb, edge), colour.a);
}
