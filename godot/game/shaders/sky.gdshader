shader_type sky;
// A physically inspired daytime sky: Rayleigh and Mie scattering around the
// sun (the first directional light), a sun disk, and a layer of drifting fbm
// clouds lit from the sun's side. Cheap enough for every quality level;
// `cloud_quality` sets the number of noise octaves.

uniform vec3 rayleigh_color : source_color = vec3(0.26, 0.45, 0.85);
uniform vec3 horizon_color : source_color = vec3(0.72, 0.80, 0.90);
uniform vec3 ground_color : source_color = vec3(0.30, 0.31, 0.30);
uniform float mie_strength = 0.35;
uniform float sun_disk_size = 0.9995;
uniform float exposure = 1.0;
uniform float cloud_cover : hint_range(0.0, 1.0) = 0.45;
uniform float cloud_height = 2500.0;
uniform vec2 cloud_wind = vec2(6.0, 2.5);
uniform int cloud_quality : hint_range(1, 6) = 4;

float hash(vec2 p) {
	p = fract(p * vec2(123.34, 456.21));
	p += dot(p, p + 45.32);
	return fract(p.x * p.y);
}

float noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 u = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
		mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

float fbm(vec2 p) {
	float v = 0.0;
	float a = 0.5;
	for (int i = 0; i < 6; i++) {
		if (i >= cloud_quality) break;
		v += a * noise(p);
		p = p * 2.03 + vec2(17.0, 9.0);
		a *= 0.5;
	}
	return v;
}

void sky() {
	vec3 dir = EYEDIR;
	vec3 sun = LIGHT0_ENABLED ? LIGHT0_DIRECTION : normalize(vec3(0.3, 0.6, -0.5));
	float sun_energy = LIGHT0_ENABLED ? LIGHT0_ENERGY : 1.0;
	vec3 sun_col = LIGHT0_ENABLED ? LIGHT0_COLOR : vec3(1.0);
	float mu = dot(dir, sun);

	// Rayleigh: deeper blue overhead, paler towards the horizon.
	float up = clamp(dir.y, 0.0, 1.0);
	float horizon = pow(1.0 - up, 6.0);
	vec3 sky_col = mix(rayleigh_color, horizon_color, horizon);
	sky_col *= 0.75 + 0.25 * (1.0 + mu * mu);
	// Mie: a bright halo around the sun.
	float g = 0.76;
	float mie = (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * mu, 1.5);
	sky_col += sun_col * mie * mie_strength * 0.02 * (0.3 + horizon);
	// Lower sun warms the horizon.
	float low_sun = 1.0 - clamp(sun.y * 3.0, 0.0, 1.0);
	sky_col = mix(sky_col, sky_col * vec3(1.25, 0.85, 0.6), low_sun * horizon);

	// Below the horizon: hazy ground colour.
	if (dir.y < 0.0) {
		sky_col = mix(horizon_color * 0.9, ground_color, clamp(-dir.y * 4.0, 0.0, 1.0));
	}

	// Sun disk.
	if (mu > sun_disk_size && dir.y > -0.01) {
		sky_col += sun_col * 40.0;
	}

	// Clouds on a flat layer, faded out near the horizon.
	if (dir.y > 0.01 && cloud_cover > 0.0) {
		vec2 uv = dir.xz / dir.y * cloud_height / 4000.0 + cloud_wind * TIME * 0.0005;
		float n = fbm(uv * 3.0);
		float density = smoothstep(1.0 - cloud_cover, 1.0 - cloud_cover + 0.35, n);
		// Light from the sun's side, darker bases.
		float shade = fbm(uv * 3.0 + sun.xz * 0.05);
		vec3 lit = mix(vec3(0.55, 0.58, 0.64), vec3(1.0), clamp(1.0 - (shade - n) * 4.0, 0.0, 1.0));
		lit *= mix(1.0, 1.3, pow(max(mu, 0.0), 8.0));
		float fade = smoothstep(0.01, 0.15, dir.y);
		sky_col = mix(sky_col, lit * (0.6 + 0.4 * sun_energy), density * fade * 0.95);
	}

	COLOR = sky_col * exposure;
}
