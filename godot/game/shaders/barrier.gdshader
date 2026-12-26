shader_type spatial;
render_mode unshaded, cull_disabled, blend_add, depth_draw_never, shadows_disabled;
// The map edge: a faint hexagonal energy curtain that only shows within a
// few hundred metres, so the wall is felt before it is hit but doesn't spoil
// the view of the land beyond.

uniform vec3 tint : source_color = vec3(0.3, 0.7, 1.0);
uniform float show_within = 260.0;

varying vec3 world_pos;

void vertex() {
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

float hex_edge(vec2 p) {
	p /= 12.0;
	vec2 r = vec2(1.0, 1.732);
	vec2 h = r * 0.5;
	vec2 a = mod(p, r) - h;
	vec2 b = mod(p - h, r) - h;
	vec2 g = dot(a, a) < dot(b, b) ? a : b;
	vec2 q = abs(g);
	float d = max(dot(q, normalize(vec2(1.0, 1.732))), q.x);
	return smoothstep(0.44, 0.5, d);
}

void fragment() {
	float dist = length(world_pos - CAMERA_POSITION_WORLD);
	float near = 1.0 - smoothstep(show_within * 0.3, show_within, dist);
	vec2 p = vec2(world_pos.x + world_pos.z, world_pos.y);
	float pulse = 0.6 + 0.4 * sin(TIME * 2.0 + world_pos.y * 0.05);
	ALBEDO = tint * (hex_edge(p) * 0.8 + 0.06) * near * pulse;
}
