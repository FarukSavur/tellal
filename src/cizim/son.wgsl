struct Genel {
    vp: mat4x4f,
    ters: mat4x4f,
    isik_vp: mat4x4f,
    goz: vec4f,
    isik: vec4f,
    renk: vec4f,
    onceki: vec4f,
    ek: vec4f,
    efekt: vec4f,
}
@group(0) @binding(0) var a: texture_2d<f32>;
@group(0) @binding(1) var b: texture_2d<f32>;
@group(0) @binding(2) var c: texture_2d<f32>;
@group(0) @binding(3) var s: sampler;
@group(0) @binding(4) var<uniform> g: Genel;

struct Tam {
    @builtin(position) konum: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn tam_k(@builtin(vertex_index) i: u32) -> Tam {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    var o: Tam;
    o.konum = vec4f(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2f(p.x, 1.0 - p.y);
    return o;
}
@fragment fn kopya_p(t: Tam) -> @location(0) vec4f {
    return textureSampleLevel(a, s, t.uv, 0.0);
}
// Hedef pikselin kapladığı alanın ortalaması.
@fragment fn kucult_p(t: Tam) -> @location(0) vec4f {
    let adim = fwidth(t.uv);
    var r = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        for (var j = 0; j < 4; j++) {
            r += textureSampleLevel(a, s, t.uv + (vec2f(f32(i), f32(j)) - 1.5) * adim * 0.4, 0.0);
        }
    }
    return min(r / 16.0, vec4f(12.0));
}
@fragment fn buyut_p(t: Tam) -> @location(0) vec4f {
    let p = 1.0 / vec2f(textureDimensions(b));
    var r = vec4f(0.0);
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let w = f32((2 - abs(i)) * (2 - abs(j))) / 16.0;
            r += w * textureSampleLevel(b, s, t.uv + vec2f(f32(i), f32(j)) * p, 0.0);
        }
    }
    return mix(textureSampleLevel(a, s, t.uv, 0.0), r, 0.55);
}

// ---- kırılan cam
struct Cam {
    @builtin(position) konum: vec4f,
    @location(0) uv: vec2f,
    @location(1) isik: f32,
    @location(2) kenar: f32,
}
@vertex fn cam_k(@location(0) konum: vec4f, @location(1) ek: vec4f) -> Cam {
    return Cam(konum, ek.xy, ek.z, ek.w);
}
@fragment fn cam_p(k: Cam) -> @location(0) vec4f {
    let r = textureSampleLevel(a, s, k.uv, 0.0).rgb;
    let cizgi = smoothstep(1.0 - fwidth(k.kenar) * 2.0, 1.0, k.kenar) * step(0.01, k.kenar);
    return vec4f(r * (1.0 - 0.35 * k.isik) + vec3f(0.55, 0.65, 0.7) * k.isik * 0.6
        + vec3f(0.8, 0.9, 1.0) * cizgi * 0.8, 0.0);
}

fn rast(p: vec2f) -> f32 {
    var q = fract(vec3f(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn oku(uv: vec2f) -> vec3f {
    let net = textureSampleLevel(a, s, uv, 0.0);
    let yumusak = textureSampleLevel(b, s, uv, 0.0);
    let k = clamp(max(net.a, yumusak.a * 1.6), 0.0, 1.0);
    return mix(net.rgb, yumusak.rgb, smoothstep(0.0, 0.6, k));
}
@fragment fn son_p(t: Tam) -> @location(0) vec4f {
    let m = t.uv - 0.5;
    // Işıksız gösterge (eksi alfa) mercek kusurlarından etkilenmez: küçük yazıları okunur kalır.
    let net = step(textureSampleLevel(a, s, t.uv, 0.0).a, -0.3);
    let kay = (m * dot(m, m) * g.efekt.y * 0.09 + vec2f(g.efekt.y * 0.0015 + g.efekt.w * 0.014, 0.0)) * (1.0 - net);
    // Bozulan yayın gibi: yatay şeritler saniyede on beş kez rastgele kayar.
    var uv = t.uv;
    if g.efekt.w > 0.01 {
        let an = floor(g.ek.w * 15.0);
        let serit = floor(uv.y * mix(9.0, 30.0, rast(vec2f(an, 1.0))));
        let kopuk = step(1.0 - g.efekt.w * 0.75, rast(vec2f(serit + 7.0, an + 3.0)));
        uv.x += (rast(vec2f(serit, an)) - 0.5) * 0.24 * g.efekt.w * kopuk * (1.0 - net);
        uv.x = clamp(uv.x, 0.0, 1.0);
    }
    var r = vec3f(oku(uv + kay).r, oku(uv).g, oku(uv - kay).b);
    r += textureSampleLevel(c, s, t.uv, 0.0).rgb * 0.10;
    let en = g.ek.z;
    let v = m * vec2f(max(en, 1.0), max(1.0 / en, 1.0)) / max(max(en, 1.0 / en) * 0.72, 1.0);
    r *= 1.0 - smoothstep(0.25, 0.95, length(v)) * 0.75 * (1.0 - net);
    r = mix(r, vec3f(1.0), clamp(g.efekt.x, 0.0, 1.0));
    r *= 1.0 - clamp(g.efekt.z, 0.0, 1.0);
    // Yalnız parlak uçlar yumuşatılır, palet renkleri değişmez.
    let x = max(r - 0.75, vec3f(0.0));
    r = min(r, vec3f(0.75)) + 0.25 * (1.0 - exp(-x / 0.25));
    r = pow(max(r, vec3f(0.0)), vec3f(1.0 / 2.2));
    r += (rast(floor(t.uv * vec2f(960.0 * en, 960.0)) + g.ek.w * 61.0) - 0.5) * 0.022;
    return vec4f(clamp(r, vec3f(0.0), vec3f(1.0)), 1.0);
}
