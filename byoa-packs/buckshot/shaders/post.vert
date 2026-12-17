#version 450
#extension GL_ARB_shading_language_420pack: enable

layout(location = 0) in vec2 aPosition;
layout(location = 0) out vec2 vUV;

void main() {
    vUV = vec2(aPosition.x * 0.5 + 0.5, 0.5 - aPosition.y * 0.5);
    gl_Position = vec4(aPosition, 0.0, 1.0);
}
