#version 450
#extension GL_ARB_shading_language_420pack: enable

layout(location = 0) in vec2 vUV;
layout(location = 0) out vec4 FragColor;
layout(binding = 0) uniform sampler2D uScene;
layout(std140, binding = 0) uniform LobbyUniforms {
    vec4 uLobby;
    vec4 uClock;
};

void main() {
    vec2 res = max(uLobby.xy, vec2(1.0));
    float strength = clamp(uLobby.z, 0.0, 1.0);
    float wave = sin(vUV.y * 140.0 + uClock.x * 7.5) * (0.25 / res.x) * strength;
    vec2 uv = clamp(vec2(vUV.x + wave, vUV.y), vec2(0.0), vec2(1.0));
    float offset = (1.5 / res.x) * strength;
    vec3 center = texture(uScene, uv).rgb;
    vec3 leftTap = texture(uScene, clamp(uv - vec2(offset, 0.0), vec2(0.0), vec2(1.0))).rgb;
    vec3 rightTap = texture(uScene, clamp(uv + vec2(offset, 0.0), vec2(0.0), vec2(1.0))).rgb;
    float yCenter = dot(center, vec3(0.299, 0.587, 0.114));
    vec3 avgTap = 0.5 * (leftTap + rightTap);
    float yAvg = dot(avgTap, vec3(0.299, 0.587, 0.114));
    vec3 chromaSmoothed = center + (avgTap - vec3(yAvg)) * (0.45 * strength) - (center - vec3(yCenter)) * (0.25 * strength);
    FragColor = vec4(clamp(mix(center, chromaSmoothed, strength), 0.0, 1.0), 1.0);
}
