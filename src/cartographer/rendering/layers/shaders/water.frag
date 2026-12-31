// tweaked from https://thebookofshaders.com//13/
// by http://patriciogonzalezvivo.com
#version 100
precision highp float;
varying vec2 pix;
uniform vec2 Origin;
uniform float Size;
uniform float Radius;
uniform vec2 WindA;
uniform vec2 WindB;
uniform float Blend;
uniform float Travel;
uniform float Time;

// Wave tuning (distances are in hex sizes)
#define NUM_OCTAVES 4
#define STRETCH 0.35
#define NOISE_SCALE 0.9
#define SWELL_FREQ 0.3
#define SWELL_MIX 0.25

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f *(3.0 - 2.0 * f);

    return mix(
        mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x),
        f.y
    );
}

float fbm(vec2 p, float t) {
    float v = 0.0;
    float a = 0.5;
    float sp = 1.0;

    for (int i = 0; i < NUM_OCTAVES; ++i) {
        v += a * noise(p - vec2(t * sp, 0.0));
        p = p * 2.0 + vec2(37.31, 11.77);
        a *= 0.5;
        sp *= 1.41421;
    }

    return v;
}

// One layer of waves travelling along dir.
float waves(vec2 w, vec2 dir) {
    vec2 side = vec2(-dir.y, dir.x);

    vec2 uv = vec2(
        dot(w, dir),
        dot(w, side) * STRETCH
    ) * NOISE_SCALE;

    float t = Travel * NOISE_SCALE;

    vec2 q = vec2(
        fbm(uv, t),
        fbm(uv + vec2(1.0), t)
    );

    vec2 r = vec2(
        fbm(uv + q + vec2(1.7, 9.2) + vec2(0.0, 0.15 * t), t),
        fbm(uv + q + vec2(8.3, 2.8) + vec2(0.0, 0.126 * t), t)
    );

    float f = fbm(uv + r, t);
    float phase = SWELL_FREQ *(dot(w, dir) - Travel) + 12.0 * f;
    float s = 0.5 + 0.5 * sin(phase);
    float crest = s * s * s;

    return mix(f, crest, SWELL_MIX);
}

// Distance in cells from the origin cell, for a point in hex-size units.
float hexDist(vec2 w) {
    float q = 0.57735027 * w.x - w.y / 3.0;
    float r = 2.0 / 3.0 * w.y;
    float s = -q - r;

    float rq = floor(q + 0.5);
    float rr = floor(r + 0.5);
    float rs = floor(s + 0.5);

    float dq = abs(rq - q);
    float dr = abs(rr - r);
    float ds = abs(rs - s);

    if (dq > dr && dq > ds) {
        rq = -rr - rs;
    }
    else if (dr > ds) {
        rr = -rq - rs;
    }
    else {
        rs = -rq - rr;
    }

    return max(abs(rq), max(abs(rr), abs(rs)));
}

void main() {
    vec2 w =(pix - Origin) / Size;

    if (hexDist(w) > Radius) {
        discard;
    }

    float oldWaves = waves(w, WindA);
    float h = oldWaves;

    if (Blend > 0.0) {
        float newWaves = waves(w, WindB);
        h = mix(oldWaves, newWaves, Blend);
    }

    // Water colors
    vec3 deep = vec3(0.1, 0.34, 0.60);
    vec3 shallow = vec3(0.22, 0.55, 0.78);

    float depth = smoothstep(0.2, 0.8, h);
    vec3 col = mix(deep, shallow, depth) *(0.65 + 0.7 * h);

    gl_FragColor = vec4(col, 1.0);
}