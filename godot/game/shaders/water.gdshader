shader_type spatial;
render_mode cull_disabled, depth_draw_always, specular_schlick_ggx;
// Lake water: two drifting detail normal maps, Fresnel reflection, colour
// that deepens with depth (how quickly depends on the map's transparency),
// screen-space refraction of what lies below, and foam where it meets the
// shore. Acid tints it a sickly green and adds a slow churn.

uniform vec3 shallow_color : source_color = vec3(0.10, 0.32, 0.36);
uniform vec3 deep_color : source_color = vec3(0.02, 0.08, 0.12);
uniform vec3 acid_shallow : source_color = vec3(0.42, 0.58, 0.10);
uniform vec3 acid_deep : source_color = vec3(0.10, 0.20, 0.03);
uniform float acidity : hint_range(0.0, 1.0) = 0.0;
uniform float transparency : hint_range(0.0, 1.0) = 0.5;
uniform sampler2D wave_a : hint_normal, filter_linear_mipmap, repeat_enable;
uniform sampler2D wave_b : hint_normal, filter_linear_mipmap, repeat_enable;
uniform sampler2D screen_tex : hint_screen_texture, filter_linear_mipmap;
uniform sampler2D depth_tex : hint_depth_texture, filter_linear;
uniform bool refraction = true;
uniform float wave_scale = 0.012;

varying vec3 world_pos;

void vertex() {
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 uv = world_pos.xz * wave_scale;
	float churn = 1.0 + acidity * 0.6;
	vec3 na = texture(wave_a, uv + TIME * vec2(0.010, 0.006) * churn).xyz;
	vec3 nb = texture(wave_b, uv * 2.3 - TIME * vec2(0.008, -0.011) * churn).xyz;
	vec3 n = normalize((na + nb) - 1.0);
	NORMAL_MAP = n * 0.5 + 0.5;
	NORMAL_MAP_DEPTH = 0.6;

	// Depth of water behind this pixel.
	float depth_raw = texture(depth_tex, SCREEN_UV).r;
	vec4 behind = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, depth_raw, 1.0);
	behind.xyz /= behind.w;
	float water_depth = max(-behind.z + VERTEX.z, 0.0);
	float clarity = mix(2.0, 40.0, transparency);
	float deep_t = 1.0 - exp(-water_depth / clarity);

	vec3 shallow = mix(shallow_color, acid_shallow, acidity);
	vec3 deep = mix(deep_color, acid_deep, acidity);
	vec3 body = mix(shallow, deep, deep_t);

	vec3 col = body;
	if (refraction) {
		vec2 offset = (n.xy - 0.0) * 0.02 * clamp(water_depth / 5.0, 0.0, 1.0);
		vec3 under = textureLod(screen_tex, SCREEN_UV + offset, 0.0).rgb;
		col = mix(under * shallow * 2.2, body, deep_t);
	}
	// Foam at the shoreline.
	float foam = 1.0 - smoothstep(0.0, 1.2, water_depth);
	foam *= 0.5 + 0.5 * sin(TIME * 1.3 + world_pos.x * 0.3 + na.x * 6.0);
	col = mix(col, vec3(0.85, 0.9, 0.82), foam * 0.6);

	ALBEDO = col;
	ROUGHNESS = 0.04 + foam * 0.5;
	METALLIC = 0.0;
	SPECULAR = 0.6;
	// Fully opaque far out; let the refraction do the see-through work.
	ALPHA = 1.0;
}
