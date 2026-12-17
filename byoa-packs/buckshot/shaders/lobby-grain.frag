#version 450
#extension GL_ARB_shading_language_420pack: enable

layout(location = 0) in vec2 vUV;
layout(location = 0) out vec4 FragColor;
layout(binding = 0) uniform sampler2D uScene;
layout(binding = 1) uniform sampler2D uNoise;
layout(std140, binding = 0) uniform LobbyUniforms {
    vec4 uLobby;
    vec4 uClock;
};

void main() {
    float alpha = clamp(uLobby.w, 0.0, 1.0);
    float lineJitter = (texture(uNoise, vec2(0.25, fract(vUV.y * 0.5 + uClock.x * 1.3))).r - 0.5) * 0.0018 * alpha;
    vec2 uv = clamp(vec2(vUV.x + lineJitter, vUV.y), vec2(0.0), vec2(1.0));
    vec3 sceneCol = texture(uScene, uv).rgb;
    vec2 grainUV = vUV * vec2(1.8, 1.8) + vec2(fract(uClock.x * 0.61), fract(uClock.x * 0.89));
    float grain = texture(uNoise, grainUV).r - 0.5;
    float scan = 0.94 + 0.06 * sin(vUV.y * max(uLobby.y, 240.0) * 3.14159265);
    vec2 d = vUV - vec2(0.5);
    float vig = clamp(1.0 - dot(d, d) * 0.65, 0.35, 1.0);
    vec3 vhs = clamp((sceneCol * scan + grain * 0.075) * vig, 0.0, 1.0);
    FragColor = vec4(mix(sceneCol, vhs, alpha), 1.0);
}
