#version 450
#extension GL_ARB_shading_language_420pack: enable

layout(location = 0) in vec2 vUV;
layout(location = 0) out vec4 FragColor;
layout(binding = 0) uniform sampler2D uScene;
layout(std140, binding = 0) uniform PostUniforms {
    vec4 uEnvBCS;
    vec4 uVignette;
    vec4 uChannels;
    vec4 uPosterize;
    vec4 uTint;
    vec4 uSourceScale;
    vec4 uCas0;
    vec4 uCas1;
    vec4 uCasSizes;
    mat4 uVignetteMat;
    vec4 uPosterizeInv;
};

vec4 cleanColorGradeChain(vec4 c) {
    float envActive = step(0.5, uEnvBCS.w);
    float envFull = step(1.5, uEnvBCS.w);
    vec3 brightOnly = c.rgb * uEnvBCS.x;
    vec3 contrasted = mix(vec3(0.5), brightOnly, uEnvBCS.y);
    vec3 saturated = mix(vec3(dot(contrasted, vec3(0.3333333))), contrasted, uEnvBCS.z);
    c.rgb = mix(c.rgb, mix(brightOnly, saturated, envFull), envActive);
    c.rgb = floor(clamp(c.rgb, 0.0, 1.0) * 255.0 + 0.5) * (1.0 / 255.0);

    vec3 tinted = mix(c.rgb, c.rgb * uTint.rgb, uVignette.w);
    vec3 graded = mat3(uVignetteMat) * tinted + uVignetteMat[3].rgb;
    graded = floor(clamp(graded, 0.0, 1.0) * 255.0 + 0.5) * (1.0 / 255.0);
    c.rgb = mix(c.rgb, graded, step(0.5, uChannels.w));

    vec3 quantized = floor(c.rgb * uPosterize.xyz) * uPosterizeInv.xyz;
    c.rgb = mix(c.rgb, quantized, step(0.5, uPosterize.w));
    return vec4(c.rgb, 1.0);
}

void main() {
    vec2 uvMin = uSourceScale.zw;
    vec2 uvMax = uSourceScale.xy - uSourceScale.zw;
    vec2 uv = clamp(vUV * uSourceScale.xy, uvMin, uvMax);
    vec2 stepUV = uSourceScale.zw * 2.0;
    vec3 c = texture(uScene, uv).rgb;
    vec3 n = texture(uScene, clamp(uv + vec2(0.0, -stepUV.y), uvMin, uvMax)).rgb;
    vec3 s = texture(uScene, clamp(uv + vec2(0.0,  stepUV.y), uvMin, uvMax)).rgb;
    vec3 w = texture(uScene, clamp(uv + vec2(-stepUV.x, 0.0), uvMin, uvMax)).rgb;
    vec3 e = texture(uScene, clamp(uv + vec2( stepUV.x, 0.0), uvMin, uvMax)).rgb;
    vec3 mn = min(c, min(min(n, s), min(w, e)));
    vec3 mx = max(c, max(max(n, s), max(w, e)));
    float lMin = min(mn.g, min(mn.r, mn.b));
    float lMax = max(mx.g, max(mx.r, mx.b));
    float amp = clamp(min(lMin, 1.0 - lMax) / max(lMax, 1e-4), 0.0, 1.0);
    float wPeak = -0.147 * amp;
    vec3 sharp = (c + (n + s + w + e) * wPeak) / (1.0 + 4.0 * wPeak);
    FragColor = cleanColorGradeChain(vec4(clamp(sharp, 0.0, 1.0), 1.0));
}
