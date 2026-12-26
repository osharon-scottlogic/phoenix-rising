shader_type spatial;
// Realistic ground: blends grass, dry earth, rock, sand and snow by height
// and slope, with triplanar detail from tiling noise textures so steep cliffs
// don't stretch. Detail normals and macro colour variation break up tiling.

uniform float amplitude = 260.0;
uniform float water_height = -10000.0;
uniform sampler2D detail_albedo : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D detail_normal : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D macro_noise : filter_linear_mipmap, repeat_enable;
uniform float detail_scale = 0.06;
uniform float macro_scale = 0.0012;
uniform float normal_strength = 1.0;

uniform vec3 grass_a : source_color = vec3(0.20, 0.27, 0.10);
uniform vec3 grass_b : source_color = vec3(0.33, 0.36, 0.17);
uniform vec3 earth : source_color = vec3(0.36, 0.29, 0.21);
uniform vec3 rock_a : source_color = vec3(0.40, 0.38, 0.36);
uniform vec3 rock_b : source_color = vec3(0.27, 0.26, 0.25);
uniform vec3 sand : source_color = vec3(0.62, 0.56, 0.42);
uniform vec3 acid_shore : source_color = vec3(0.45, 0.47, 0.22);
uniform vec3 snow : source_color = vec3(0.92, 0.94, 0.97);
uniform float acidity = 0.0;

varying vec3 world_pos;
varying vec3 world_normal;

void vertex() {
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	world_normal = normalize((MODEL_MATRIX * vec4(NORMAL, 0.0)).xyz);
}

vec3 triplanar_weights(vec3 n) {
	vec3 w = pow(abs(n), vec3(4.0));
	return w / (w.x + w.y + w.z);
}

vec4 triplanar(sampler2D tex, vec3 p, vec3 w) {
	return texture(tex, p.zy) * w.x + texture(tex, p.xz) * w.y + texture(tex, p.xy) * w.z;
}

void fragment() {
	vec3 n = normalize(world_normal);
	vec3 w = triplanar_weights(n);
	vec3 p = world_pos * detail_scale;
	float detail = triplanar(detail_albedo, p, w).r;
	float detail_far = triplanar(detail_albedo, p * 0.23, w).r;
	float macro = texture(macro_noise, world_pos.xz * macro_scale).r;
	float macro2 = texture(macro_noise, world_pos.xz * macro_scale * 4.7 + 0.37).r;

	float slope = 1.0 - n.y; // 0 flat, 1 vertical
	float h = world_pos.y / max(amplitude, 1.0);

	vec3 grass = mix(grass_a, grass_b, smoothstep(0.3, 0.7, macro));
	grass = mix(grass, earth, smoothstep(0.55, 0.8, macro2) * 0.6);
	vec3 rock = mix(rock_b, rock_a, detail_far);
	vec3 col = grass;
	// Rock on steep ground; the threshold wanders so edges look natural.
	float rock_t = smoothstep(0.18, 0.32, slope + (macro2 - 0.5) * 0.12);
	col = mix(col, rock, rock_t);
	// Snow on high, flatter ground.
	float snow_t = smoothstep(0.80, 0.88, h + (macro - 0.5) * 0.12) * (1.0 - smoothstep(0.35, 0.55, slope));
	col = mix(col, snow, snow_t);
	// Sand (or acid-stained mud) along the shore.
	float shore = 1.0 - smoothstep(0.0, 6.0 + macro * 5.0, world_pos.y - water_height);
	col = mix(col, mix(sand, acid_shore, acidity), shore * (1.0 - rock_t * 0.5));
	// Fine detail brightness.
	col *= 0.78 + 0.44 * detail;

	ALBEDO = col;
	ROUGHNESS = mix(0.92, 0.75, rock_t) - snow_t * 0.25 - shore * 0.2;
	SPECULAR = 0.35;

	// Detail normal, blended into the view-space normal.
	vec3 dn = triplanar(detail_normal, p, w).xyz * 2.0 - 1.0;
	vec3 dn_far = triplanar(detail_normal, p * 0.23, w).xyz * 2.0 - 1.0;
	vec3 tn = normalize(vec3((dn.xy + dn_far.xy) * normal_strength * (0.5 + rock_t), 1.0));
	NORMAL_MAP = tn * 0.5 + 0.5;
	NORMAL_MAP_DEPTH = 1.0;
}
