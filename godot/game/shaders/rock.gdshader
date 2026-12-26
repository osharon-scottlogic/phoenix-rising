shader_type spatial;
// Tunnel rock: triplanar layered stone with dark seams, damp sheen in the
// cracks and mineral glints, driven by tiling noise textures.

uniform sampler2D detail_albedo : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D detail_normal : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform vec3 rock_light : source_color = vec3(0.58, 0.53, 0.47);
uniform vec3 rock_dark : source_color = vec3(0.25, 0.23, 0.21);
uniform vec3 mineral : source_color = vec3(0.55, 0.42, 0.25);
uniform float scale = 0.022;
uniform float normal_strength = 1.4;

varying vec3 world_pos;
varying vec3 world_normal;

void vertex() {
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	world_normal = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
}

vec4 tri(sampler2D t, vec3 p, vec3 w) {
	return texture(t, p.zy) * w.x + texture(t, p.xz) * w.y + texture(t, p.xy) * w.z;
}

void fragment() {
	vec3 n = normalize(world_normal);
	vec3 w = pow(abs(n), vec3(4.0));
	w /= w.x + w.y + w.z;
	vec3 p = world_pos * scale;
	float a = tri(detail_albedo, p, w).r;
	float b = tri(detail_albedo, p * 0.31 + 0.5, w).r;
	// Sedimentary layers along y.
	float layers = 0.5 + 0.5 * sin(world_pos.y * 0.9 + b * 6.0);
	vec3 col = mix(rock_dark, rock_light, clamp(a * 0.7 + layers * 0.4, 0.0, 1.0));
	float seam = smoothstep(0.26, 0.2, a) * 0.7;
	float big = tri(detail_albedo, p * 0.09 + 0.2, w).r;
	col *= 0.75 + 0.5 * big;
	col = mix(col, rock_dark * 0.55, seam);
	float glint = smoothstep(0.78, 0.86, b) * smoothstep(0.6, 0.8, a);
	col = mix(col, mineral, glint * 0.7);
	ALBEDO = col;
	ROUGHNESS = mix(0.88, 0.35, seam * 0.8 + glint);
	METALLIC = glint * 0.6;
	vec3 dn = tri(detail_normal, p, w).xyz * 2.0 - 1.0;
	vec3 dn2 = tri(detail_normal, p * 0.31, w).xyz * 2.0 - 1.0;
	NORMAL_MAP = normalize(vec3((dn.xy + dn2.xy) * normal_strength, 1.0)) * 0.5 + 0.5;
}
