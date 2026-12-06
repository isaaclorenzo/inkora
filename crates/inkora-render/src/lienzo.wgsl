// Dibuja el documento (textura con mipmaps) transformado por la vista,
// sobre el papel o sobre un ajedrezado si el fondo es transparente.

struct Vista {
    // Matriz 2×2 por columnas: pantalla = [a c; b d] · doc + t
    m: vec4<f32>,
    // tx, ty, ancho del visor, alto del visor (píxeles físicos)
    t_visor: vec4<f32>,
    // ancho y alto del documento, filtro cercano (0/1), lado del ajedrezado
    doc: vec4<f32>,
    // color del papel, premultiplicado; alfa 0 = transparente
    papel: vec4<f32>,
    // destino sRGB (0/1)
    extra: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Vista;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var s_lineal: sampler;
@group(0) @binding(3) var s_cercano: sampler;

struct Salida {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Salida {
    let esquina = vec2<f32>(f32(i & 1u), f32((i >> 1u) & 1u));
    let p = esquina * u.doc.xy;
    let s = vec2<f32>(u.m.x * p.x + u.m.z * p.y, u.m.y * p.x + u.m.w * p.y) + u.t_visor.xy;
    var o: Salida;
    o.pos = vec4<f32>(s.x / u.t_visor.z * 2.0 - 1.0, 1.0 - s.y / u.t_visor.w * 2.0, 0.0, 1.0);
    o.uv = esquina;
    return o;
}

fn a_lineal(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

@fragment
fn fs(e: Salida) -> @location(0) vec4<f32> {
    var c: vec4<f32>;
    if (u.doc.z > 0.5) {
        c = textureSample(tex, s_cercano, e.uv);
    } else {
        c = textureSample(tex, s_lineal, e.uv);
    }
    var fondo = u.papel;
    if (fondo.a < 0.002) {
        let q = floor(e.pos.xy / u.doc.w);
        let g = select(0.78, 0.92, fract((q.x + q.y) * 0.5) < 0.25);
        fondo = vec4<f32>(g, g, g, 1.0);
    }
    var r = c + fondo * (1.0 - c.a);
    if (u.extra.x > 0.5) {
        r = vec4<f32>(a_lineal(r.rgb), r.a);
    }
    return vec4<f32>(r.rgb, 1.0);
}
