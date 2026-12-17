#version 450
#extension GL_ARB_shading_language_420pack: enable

layout(location = 0) in vec2 vUV;
layout(location = 0) out vec4 FragColor;
layout(std140, binding = 0) uniform SkyUniforms {
    vec4 uRight;
    vec4 uUp;
    vec4 uForward;
    vec4 uSkyParams;
    vec4 uSun;
};

float hash21(vec2 p) {
    vec2 q = fract(p * vec2(127.1, 311.7));
    q += dot(q, q + 34.23);
    return fract(q.x * q.y);
}

float valueNoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

vec3 acesTonemap(vec3 color) {
    const float exposure_bias = 1.8;
    const float A = 0.0245786;
    const float B = 0.000090537;
    const float C = 0.983729;
    const float D = 0.432951;
    const float E = 0.238081;
    const mat3 rgb_to_rrt = mat3(
        vec3(0.59719 * exposure_bias, 0.35458 * exposure_bias, 0.04823 * exposure_bias),
        vec3(0.07600 * exposure_bias, 0.90834 * exposure_bias, 0.01566 * exposure_bias),
        vec3(0.02840 * exposure_bias, 0.13383 * exposure_bias, 0.83777 * exposure_bias));
    const mat3 odt_to_rgb = mat3(
        vec3( 1.60475, -0.53108, -0.07367),
        vec3(-0.10208,  1.10813, -0.00605),
        vec3(-0.00327, -0.07276,  1.07602));
    color *= rgb_to_rrt;
    vec3 ct = (color * (color + A) - B) / (color * (C * color + D) + E);
    ct *= odt_to_rgb;
    const float white = exposure_bias;
    const float invWt = (white * (C * white + D) + E) / (white * (white + A) - B);
    return clamp(ct * invWt, 0.0, 1.0);
}

void main() {
    vec3 ray = normalize(uForward.xyz + uRight.xyz * (2.0 * vUV.x - 1.0) + uUp.xyz * (1.0 - 2.0 * vUV.y));
    float elev = clamp(ray.y, -1.0, 1.0);
    float upMask = smoothstep(-0.08, 0.55, elev);
    float horizonMask = exp(-abs(elev) * 4.5);

    vec3 zenithCol = vec3(0.008, 0.016, 0.022);
    vec3 horizonCol = vec3(0.032, 0.048, 0.056);
    vec3 groundCol = vec3(0.004, 0.006, 0.008);
    vec3 skyCol = mix(groundCol, horizonCol, smoothstep(-0.35, 0.02, elev));
    skyCol = mix(skyCol, zenithCol, upMask);

    vec3 sunDir = normalize(uSun.xyz);
    float sunDot = max(dot(ray, sunDir), 0.0);
    skyCol += vec3(0.045, 0.055, 0.062) * (pow(sunDot, 12.0) + 0.35 * horizonMask);

    vec2 domeUV = ray.xz / max(abs(ray.y) + 0.18, 0.18) * 1.15;
    vec2 drift = vec2(uSkyParams.z * 0.014, uSkyParams.z * 0.009);
    float fbm = 0.0;
    fbm += 0.5000 * valueNoise(domeUV * 1.0 + drift);
    fbm += 0.2500 * valueNoise(domeUV * 2.03 + drift * 1.4);
    fbm += 0.1250 * valueNoise(domeUV * 4.11 - drift * 0.8);
    fbm += 0.0625 * valueNoise(domeUV * 8.27 + drift * 1.9);
    float cloudMask = smoothstep(0.46, 0.82, fbm) * smoothstep(0.02, 0.28, elev);
    vec3 cloudLit = mix(vec3(0.018, 0.025, 0.032), vec3(0.055, 0.072, 0.082), pow(sunDot, 4.0) * 0.6 + 0.2);
    skyCol = mix(skyCol, cloudLit, cloudMask * 0.55);

    vec3 mapped = acesTonemap(skyCol * uSkyParams.x * uSkyParams.y);
    vec3 srgb = mix(mapped * 12.92, 1.055 * pow(max(mapped, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), mapped));
    FragColor = vec4(srgb, 1.0);
}
