// Reduce un nivel de mipmap a la mitad (media de 2×2, alfa premultiplicado).

@group(0) @binding(0) var src: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let lim = vec2<i32>(textureDimensions(src)) - 1;
    let d = vec2<i32>(pos.xy) * 2;
    let a = textureLoad(src, min(d, lim), 0);
    let b = textureLoad(src, min(d + vec2<i32>(1, 0), lim), 0);
    let c = textureLoad(src, min(d + vec2<i32>(0, 1), lim), 0);
    let e = textureLoad(src, min(d + vec2<i32>(1, 1), lim), 0);
    return (a + b + c + e) * 0.25;
}
