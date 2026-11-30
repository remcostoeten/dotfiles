const vec4 TRAIL_COLOR = vec4(1.0, 0.42, 0.172, 1.0);
const float DURATION = 0.15;
const float MIN_CELLS = 2.0;

float sdfRectangle(in vec2 p, in vec2 xy, in vec2 b) {
    vec2 d = abs(p - xy) - b;
    return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0);
}

float seg(in vec2 p, in vec2 a, in vec2 b, inout float s, float d) {
    vec2 e = b - a;
    vec2 w = p - a;
    vec2 proj = a + e * clamp(dot(w, e) / dot(e, e), 0.0, 1.0);
    d = min(d, dot(p - proj, p - proj));
    float c0 = step(0.0, p.y - a.y);
    float c1 = 1.0 - step(0.0, p.y - b.y);
    float c2 = 1.0 - step(0.0, e.x * w.y - e.y * w.x);
    float allCond = c0 * c1 * c2;
    float noneCond = (1.0 - c0) * (1.0 - c1) * (1.0 - c2);
    s *= mix(1.0, -1.0, step(0.5, allCond + noneCond));
    return d;
}

float sdfParallelogram(in vec2 p, in vec2 v0, in vec2 v1, in vec2 v2, in vec2 v3) {
    float s = 1.0;
    float d = dot(p - v0, p - v0);
    d = seg(p, v0, v3, s, d);
    d = seg(p, v1, v0, s, d);
    d = seg(p, v2, v1, s, d);
    d = seg(p, v3, v2, s, d);
    return s * sqrt(d);
}

vec2 toScreen(vec2 value, float isPosition) {
    return (value * 2.0 - (iResolution.xy * isPosition)) / iResolution.y;
}

float antialias(float dist) {
    return 1.0 - smoothstep(0.0, toScreen(vec2(2.0, 2.0), 0.0).x, dist);
}

float startVertexFactor(vec2 a, vec2 b) {
    float c1 = step(b.x, a.x) * step(a.y, b.y);
    float c2 = step(a.x, b.x) * step(b.y, a.y);
    return 1.0 - max(c1, c2);
}

vec2 rectCenter(vec4 r) {
    return vec2(r.x + r.z / 2.0, r.y - r.w / 2.0);
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    fragColor = texture(iChannel0, fragCoord.xy / iResolution.xy);

    vec2 vu = toScreen(fragCoord, 1.0);
    vec4 cur = vec4(toScreen(iCurrentCursor.xy, 1.0), toScreen(iCurrentCursor.zw, 0.0));
    vec4 prev = vec4(toScreen(iPreviousCursor.xy, 1.0), toScreen(iPreviousCursor.zw, 0.0));

    float vf = startVertexFactor(cur.xy, prev.xy);
    float ivf = 1.0 - vf;

    vec2 v0 = vec2(cur.x + cur.z * vf, cur.y - cur.w);
    vec2 v1 = vec2(cur.x + cur.z * ivf, cur.y);
    vec2 v2 = vec2(prev.x + cur.z * ivf, prev.y);
    vec2 v3 = vec2(prev.x + cur.z * vf, prev.y - prev.w);

    float sdfCursor = sdfRectangle(vu, cur.xy - (cur.zw * vec2(-0.5, 0.5)), cur.zw * 0.5);
    float sdfTrail = sdfParallelogram(vu, v0, v1, v2, v3);

    float progress = clamp((iTime - iTimeCursorChange) / DURATION, 0.0, 1.0);
    float eased = pow(1.0 - progress, 3.0);
    float lineLength = distance(rectCenter(cur), rectCenter(prev));
    float farEnough = step(cur.z * MIN_CELLS, lineLength);

    vec4 trail = mix(fragColor, TRAIL_COLOR, antialias(sdfTrail) * farEnough);
    trail = mix(trail, fragColor, step(sdfCursor, 0.0));
    fragColor = mix(fragColor, trail, step(sdfCursor, eased * lineLength));
}
