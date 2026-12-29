struct Genel {
    vp: mat4x4f,
    ters: mat4x4f,
    isik_vp: mat4x4f,
    goz: vec4f,
    isik: vec4f,     // yön, -
    renk: vec4f,     // duvar, geçiş
    onceki: vec4f,   // önceki duvar, desen
    ek: vec4f,       // faz, duvar z, en/boy, an
    efekt: vec4f,    // parlama, renk kayması, karartma, bozulma
    akis: array<vec4f, 4>,  // zemin renkleri, önceki zeminin renkleri
    siren: vec4f,    // kırmızı, mavi
    film: vec4f,     // ilk katman ve önceki zeminin ilk katmanı (-1 yok), kare, harflerin filmi
}
@group(0) @binding(0) var<uniform> g: Genel;
@group(0) @binding(1) var golge_t: texture_depth_2d;
@group(0) @binding(2) var golge_s: sampler_comparison;
@group(0) @binding(3) var foto_t: texture_2d_array<f32>;
@group(0) @binding(4) var foto_s: sampler;
@group(0) @binding(5) var film_t: texture_2d_array<f32>;

fn golge(p: vec3f) -> f32 {
    let q = g.isik_vp * vec4f(p, 1.0);
    let uv = q.xy * vec2f(0.5, -0.5) + 0.5;
    var t = 0.0;
    for (var i = -2; i <= 2; i++) {
        for (var j = -2; j <= 2; j++) {
            let k = vec2f(f32(i), f32(j)) * 1.3 / 2048.0;
            t += textureSampleCompareLevel(golge_t, golge_s, uv + k, q.z - 0.0025);
        }
    }
    let ic = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);
    return mix(1.0, t / 25.0, ic);
}

fn rast(p: vec2f) -> f32 {
    var q = fract(vec3f(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn gurultu(p: vec2f) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2f(0.0), vec2f(1.0), fract(p));
    return mix(
        mix(rast(i), rast(i + vec2f(1.0, 0.0)), f.x),
        mix(rast(i + vec2f(0.0, 1.0)), rast(i + vec2f(1.0, 1.0)), f.x), f.y);
}

// Siren ışıkları görüntünün iki yanında, sahnenin biraz önünde durur.
fn siren(p: vec3f, n: vec3f) -> vec3f {
    let x = 10.0 * min(g.ek.z / 1.5, 1.0);
    let a = vec3f(-x, 2.5, 4.0) - p;
    let b = vec3f(x, 2.5, 4.0) - p;
    let i = max(dot(n, normalize(a)), 0.0) * 70.0 / (14.0 + dot(a, a));
    let j = max(dot(n, normalize(b)), 0.0) * 70.0 / (14.0 + dot(b, b));
    return vec3f(1.0, 0.02, 0.03) * i * g.siren.x + vec3f(0.03, 0.12, 1.0) * j * g.siren.y;
}

// ---- harfler
struct HarfG {
    @location(0) yer: vec3f,
    @location(1) yon: vec3f,
    @location(2) a: vec4f,
    @location(3) b: vec4f,
    @location(4) c: vec4f,
    @location(5) d: vec4f,
    @location(6) renk: vec4f,
    @location(7) ek: vec4f,
}
struct HarfC {
    @builtin(position) konum: vec4f,
    @location(0) dunya: vec3f,
    @location(1) yon: vec3f,
    @location(2) renk: vec4f,
    @location(3) bulanik: f32,
    @location(4) on: f32,
    @location(5) uv: vec2f,
    // Fotoğrafın sırası (0 yok).
    @location(6) @interpolate(flat) foto: f32,
    // Duvara karışma, ışıksız çizim.
    @location(7) @interpolate(flat) ek: vec2f,
}
@vertex fn harf_k(v: HarfG) -> HarfC {
    let m = mat4x4f(v.a, v.b, v.c, v.d);
    let p = m * vec4f(v.yer, 1.0);
    var c: HarfC;
    c.konum = g.vp * p;
    c.dunya = p.xyz;
    // Ölçek eksenlere göre farklı olabilir: yön ters ölçekle taşınır.
    let o = vec3f(dot(v.a.xyz, v.a.xyz), dot(v.b.xyz, v.b.xyz), dot(v.c.xyz, v.c.xyz));
    c.yon = (m * vec4f(v.yon / max(o, vec3f(1e-8)), 0.0)).xyz;
    c.renk = v.renk;
    c.bulanik = v.ek.x;
    c.on = abs(v.yon.z);
    c.uv = vec2f(v.yer.x + 0.5, 0.5 - v.yer.y);
    // Yalnız ön yüz fotoğraflıdır.
    c.foto = select(0.0, v.ek.y, v.yon.z > 0.5);
    c.ek = v.ek.zw;
    return c;
}
@fragment fn harf_p(c: HarfC) -> @location(0) vec4f {
    if c.ek.y > 0.5 { return vec4f(c.renk.rgb * (1.0 + max(c.renk.a, 0.0)), -1.0); }
    var n = normalize(c.yon);
    let bakis = normalize(g.goz.xyz - c.dunya);
    n = select(-n, n, dot(n, bakis) >= 0.0);
    let l = normalize(g.isik.xyz);
    let s = golge(c.dunya + n * 0.03);
    let yay = max(dot(n, l), 0.0) * mix(0.35, 1.0, s);
    // Ön yüz palet rengini korur, yanlar gövdeyi gösterir.
    let on = 0.62 + 0.5 * yay;
    let yan = 0.10 + 0.55 * yay;
    let h = normalize(l + bakis);
    let parlak = pow(max(dot(n, h), 0.0), 60.0) * s * 0.35;
    let kenar = pow(1.0 - max(dot(n, bakis), 0.0), 3.0) * 0.18;
    let isik = max(c.renk.a, 0.0);
    var govde = c.renk.rgb;
    let f = textureSample(foto_t, foto_s, c.uv, u32(max(c.foto - 1.0, 0.0))).rgb;
    if c.foto > 0.5 { govde = f * c.renk.rgb; }
    if c.ek.x < -0.5 && g.film.w > -0.5 && c.on > 0.5 {
        // Film ekranda yerinde durur, harf ona açılan pencere gibidir.
        let p = g.vp * vec4f(c.dunya, 1.0);
        let q = vec2f(p.x, -p.y) / p.w * 0.5 + 0.5;
        let en = min(g.ek.z / (16.0 / 9.0), 1.0);
        let uv = 0.5 + (q - 0.5) * vec2f(en, 1.0) * 0.94;
        let k = floor(g.film.z);
        let a = textureSampleLevel(film_t, foto_s, uv, i32(g.film.w + k), 0.0).rgb;
        let b = textureSampleLevel(film_t, foto_s, uv, i32(g.film.w + min(k + 1.0, 47.0)), 0.0).rgb;
        govde = mix(a, b, g.film.z - k) * 1.7 + 0.07;
    }
    govde = mix(govde, g.renk.rgb, max(c.ek.x, 0.0));
    let r = govde * (mix(yan, on, c.on) + isik) + vec3f(parlak + kenar * (1.0 - c.on))
        + (govde * 0.8 + 0.12) * siren(c.dunya, n);
    return vec4f(r, c.bulanik);
}
@vertex fn golge_k(v: HarfG) -> @builtin(position) vec4f {
    // Işıksız gösterge gölge de düşürmez: görünmez yere taşınır.
    if v.ek.w > 0.5 { return vec4f(2.0, 2.0, 2.0, 1.0); }
    return g.isik_vp * mat4x4f(v.a, v.b, v.c, v.d) * vec4f(v.yer, 1.0);
}

// Bulanık filmi zeminin rengine boyar: yazı her filmde aynı kolaylıkla okunur.
fn filmli(renk: vec3f, taban: f32, uv: vec2f) -> vec3f {
    if taban < -0.5 { return renk; }
    let en = min(g.ek.z / (16.0 / 9.0), 1.0);
    let q = 0.5 + (uv - 0.5) * vec2f(en, 1.0) * 0.94;
    let k = floor(g.film.z);
    let a = textureSampleLevel(film_t, foto_s, q, i32(taban + k), 0.0).rgb;
    let b = textureSampleLevel(film_t, foto_s, q, i32(taban + min(k + 1.0, 47.0)), 0.0).rgb;
    let v = mix(a, b, g.film.z - k);
    let l = sqrt(dot(v, vec3f(0.21, 0.72, 0.07)));
    // Açık zeminde yazı koyudur; film zemini karartmaz.
    let acik = smoothstep(0.04, 0.25, dot(renk, vec3f(0.21, 0.72, 0.07)));
    return mix(renk * mix(0.30 + 1.35 * l, 0.78 + 0.5 * l, acik), v * 0.8, mix(0.38, 0.14, acik));
}

// ---- duvar
struct Tam {
    @builtin(position) konum: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn tam_k(@builtin(vertex_index) i: u32) -> Tam {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    var c: Tam;
    c.konum = vec4f(p * 2.0 - 1.0, 1.0, 1.0);
    c.uv = vec2f(p.x, 1.0 - p.y);
    return c;
}
@fragment fn duvar_p(c: Tam) -> @location(0) vec4f {
    let nd = vec2f(c.uv.x, 1.0 - c.uv.y) * 2.0 - 1.0;
    let q = g.ters * vec4f(nd, 1.0, 1.0);
    let yon = normalize(q.xyz / q.w - g.goz.xyz);
    let t = (g.ek.y - g.goz.z) / min(yon.z, -0.02);
    let p = g.goz.xyz + yon * t;
    let kirik = (gurultu(p.xy * 0.9) - 0.5) * 3.0 + (gurultu(p.xy * 4.0) - 0.5) * 0.8;
    let sinir = g.renk.a * 24.0;
    let yeni = select(0.0, smoothstep(0.0, 0.25, sinir - length(p.xy) - kirik), g.renk.a > 0.0);
    // Yavaşça kıvrılan geniş renk lekeleri.
    let f = g.ek.x;
    let u = p.xy * 0.075;
    let e = vec2f(gurultu(u + vec2f(f * 0.05, 3.0)), gurultu(u + vec2f(9.0, -f * 0.06)));
    let w = smoothstep(vec2f(0.12), vec2f(0.88), vec2f(
        gurultu(u * 1.3 + e * 1.5 + vec2f(f * 0.07, 0.0)),
        gurultu(u * 1.1 - e * 1.3 + vec2f(20.0, f * 0.06))));
    let simdi = filmli(mix(mix(g.renk.rgb, g.akis[0].rgb, w.x), g.akis[1].rgb, w.y * 0.8), g.film.x, c.uv);
    let once = filmli(mix(mix(g.onceki.rgb, g.akis[2].rgb, w.x), g.akis[3].rgb, w.y * 0.8), g.film.y, c.uv);
    var r = mix(once, simdi, select(yeni, 1.0, g.renk.a >= 1.0));
    let d = u32(g.onceki.a + 0.5);
    var m = 0.0;
    if d == 1u {
        m = smoothstep(0.46, 0.5, abs(fract((p.x + p.y * 0.35) / 3.2 + f * 0.12) - 0.5) * 2.0 * 0.5 + 0.23);
    } else if d == 2u {
        let k = abs(fract(p.xy / 1.6 + vec2f(f * 0.1, 0.0)) - 0.5);
        m = smoothstep(0.485, 0.495, max(k.x, k.y));
    } else if d == 3u {
        m = smoothstep(0.35, 0.4, abs(fract(length(p.xy) / 3.0 - f * 0.25) - 0.5));
    }
    r *= 1.0 + m * 0.16;
    r *= 0.93 + 0.14 * gurultu(p.xy * 1.3 + 7.0);
    let spot = exp(-dot(p.xy, p.xy) / 190.0);
    r *= 0.45 + 0.65 * spot;
    r *= mix(0.42, 1.0, golge(p));
    // Işık yandıkça zemin kendi renginden sıyrılır.
    r *= 1.0 - 0.45 * min(g.siren.x + g.siren.y, 1.0);
    r += (r * 1.2 + 0.10) * siren(p, vec3f(0.0, 0.0, 1.0)) * 1.7;
    return vec4f(r, 0.0);
}

// ---- parçacıklar
struct ParG {
    @location(0) yer: vec4f,
    @location(1) renk: vec4f,
}
struct ParC {
    @builtin(position) konum: vec4f,
    @location(0) uv: vec2f,
    @location(1) renk: vec3f,
}
@vertex fn par_k(@builtin(vertex_index) i: u32, v: ParG) -> ParC {
    var kose = array<vec2f, 6>(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
        vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
    let k = kose[i];
    var p = g.vp * vec4f(v.yer.xyz, 1.0);
    let o = (g.vp * vec4f(v.yer.xyz + vec3f(0.0, v.yer.w, 0.0), 1.0)).xy / max(p.w, 0.01);
    let boy = length(o - p.xy / max(p.w, 0.01));
    p.x += k.x * boy * p.w / g.ek.z;
    p.y += k.y * boy * p.w;
    var c: ParC;
    c.konum = p;
    c.uv = k;
    c.renk = v.renk.rgb;
    return c;
}
@fragment fn par_p(c: ParC) -> @location(0) vec4f {
    let a = pow(max(1.0 - length(c.uv), 0.0), 1.8);
    return vec4f(c.renk * a, 0.0);
}
