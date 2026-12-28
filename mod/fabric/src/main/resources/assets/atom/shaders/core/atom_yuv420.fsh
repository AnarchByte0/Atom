#version 150

uniform sampler2D SamplerY;
uniform sampler2D SamplerU;
uniform sampler2D SamplerV;
uniform vec4 ColorModulator;

in vec2 texCoord0;
in vec4 vertexColor;

out vec4 fragColor;

// GPU BT.601 YUV420p -> RGBA conversion (zero CPU color-space conversion).
void main() {
    float y = max(0.0, texture(SamplerY, texCoord0).r - (16.0 / 255.0)) * 1.164383;
    float u = texture(SamplerU, texCoord0).r - 0.5;
    float v = texture(SamplerV, texCoord0).r - 0.5;

    float r = clamp(y + 1.596027 * v, 0.0, 1.0);
    float g = clamp(y - 0.391762 * u - 0.812968 * v, 0.0, 1.0);
    float b = clamp(y + 2.017232 * u, 0.0, 1.0);

    vec4 color = vec4(r, g, b, 1.0) * vertexColor * ColorModulator;
    if (color.a < 0.01) {
        discard;
    }
    fragColor = color;
}
