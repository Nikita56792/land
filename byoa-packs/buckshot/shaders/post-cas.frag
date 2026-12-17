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

// CAS_IMPLEMENTATION

void main() {
    vec3 rgb;
    CasFilter(rgb.r, rgb.g, rgb.b, uvec2(vUV * uCasSizes.zw), floatBitsToUint(uCas0), floatBitsToUint(uCas1), false);
    FragColor = cleanColorGradeChain(vec4(sqrt(max(rgb, vec3(0.0))), 1.0));
}
