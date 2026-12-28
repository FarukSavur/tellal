// RGBA görüntüyü NV12'ye (BT.709, sınırlı aralık) çevirir.
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> o: array<u32>;

fn isik(r: vec3f) -> u32 {
    return u32(clamp(16.0 + 219.0 * dot(r, vec3f(0.2126, 0.7152, 0.0722)), 16.0, 235.0) + 0.5);
}
@compute @workgroup_size(8, 8) fn cevir(@builtin(global_invocation_id) i: vec3u) {
    let boyut = textureDimensions(t);
    let p = i.xy * vec2u(4u, 2u);
    if p.x >= boyut.x || p.y >= boyut.y { return; }
    let gen = boyut.x / 4u;
    var renk: array<vec3f, 2>;
    for (var y = 0u; y < 2u; y++) {
        var w = 0u;
        for (var x = 0u; x < 4u; x++) {
            let r = textureLoad(t, p + vec2u(x, y), 0).rgb;
            w |= isik(r) << (8u * x);
            renk[x / 2u] += r * 0.25;
        }
        o[(p.y + y) * gen + i.x] = w;
    }
    var w = 0u;
    for (var k = 0u; k < 2u; k++) {
        let r = renk[k];
        let y = dot(r, vec3f(0.2126, 0.7152, 0.0722));
        let u = u32(clamp(128.0 + 224.0 * (r.b - y) / 1.8556, 16.0, 240.0) + 0.5);
        let v = u32(clamp(128.0 + 224.0 * (r.r - y) / 1.5748, 16.0, 240.0) + 0.5);
        w |= (u | (v << 8u)) << (16u * k);
    }
    o[boyut.y * gen + i.y * gen + i.x] = w;
}
