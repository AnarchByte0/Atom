#version 330 core

uniform sampler2D uTexY;
uniform sampler2D uTexU;
uniform sampler2D uTexV;
uniform float uVoiceLevel;   // 0.0..1.0 animated speaker glow
uniform float uAlpha;        // 0.0..1.0 distance opacity
uniform float uCornerRadius; // normalized UV radius (e.g. 0.08)

in vec2 vUv;
out vec4 fragColor;

float roundedBoxSdf(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

void main() {
    vec2 centered = vUv - vec2(0.5);
    float d = roundedBoxSdf(centered, vec2(0.5), uCornerRadius);
    if (d > 0.0) {
        discard;
    }

    float y = texture(uTexY, vUv).r;
    float u = texture(uTexU, vUv).r - 0.5;
    float v = texture(uTexV, vUv).r - 0.5;

    // BT.601 YUV420p -> RGB directly on GPU (2.6x less RAM/bandwidth than RGBA)
    vec3 rgb = vec3(
        y + 1.402 * v,
        y - 0.344136 * u - 0.714136 * v,
        y + 1.772 * u
    );

    float borderMask = smoothstep(-0.045, -0.012, d);
    vec3 glowColor = mix(vec3(0.18, 0.22, 0.28), vec3(0.20, 0.90, 0.45), clamp(uVoiceLevel, 0.0, 1.0));
    rgb = mix(rgb, glowColor, borderMask * (0.35 + 0.55 * uVoiceLevel));

    fragColor = vec4(clamp(rgb, 0.0, 1.0), uAlpha);
}
