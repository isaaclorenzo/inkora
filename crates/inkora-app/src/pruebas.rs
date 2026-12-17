//! Pruebas de robustez del documento abierto: secuencias largas y aleatorias
//! de operaciones reales (capas, carpetas, fusiones, selecciones, trazos,
//! giros del lienzo, mesas y trazados) con deshacer y rehacer entremedias.
//!
//! Tras cada paso se comprueba que la estructura de capas es válida, y al
//! final que deshacerlo todo deja el documento como al principio y
//! rehacerlo todo, como al final.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use inkora_brush::{Biblioteca, InputPoint, PressureCurve, Resuelto};
use inkora_core::trazado::{Nodo, Trazado};
use inkora_core::{
    Color, Guias, History, IRect, LayerKind, LayerProps, Mask, MaskOp, Mesa, Reference,
};

use crate::herramientas::Muestra;
use crate::lienzo::{Lienzo, Soltar};

/// Generador determinista (xorshift).
struct Azar(u64);

impl Azar {
    fn n(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn hasta(&mut self, n: usize) -> usize {
        (self.n() % n.max(1) as u64) as usize
    }
    fn f(&mut self) -> f32 {
        (self.n() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Todo lo que deshacer y rehacer deben devolver tal cual.
#[derive(Debug, PartialEq, Clone)]
struct Huella {
    tam: (u32, u32),
    dpi: u32,
    papel: [u8; 4],
    capas: Vec<(u64, Option<u64>, LayerProps, u64)>,
    seleccion: u64,
    extras: String,
}

fn huella(l: &Lienzo) -> Huella {
    let d = &l.doc;
    let capas = d
        .layers
        .iter()
        .map(|c| {
            let mut props = LayerProps::of(c);
            // Abrir o cerrar una carpeta en el panel no es parte del dibujo.
            if let LayerKind::Group { .. } = props.kind {
                props.kind = LayerKind::Group { abierta: true };
            }
            let mut tiles: Vec<_> = c.grid().iter().collect();
            tiles.sort_by_key(|(k, _)| (k.x, k.y));
            let mut h = DefaultHasher::new();
            for (k, t) in tiles {
                (k.x, k.y).hash(&mut h);
                t.bytes().hash(&mut h);
            }
            (c.id.0, c.parent.map(|p| p.0), props, h.finish())
        })
        .collect();
    let mut h = DefaultHasher::new();
    if let Some(m) = &d.selection {
        let b = m.bounds();
        (b.x0, b.y0, b.x1, b.y1).hash(&mut h);
        for y in b.y0..b.y1 {
            for x in b.x0..b.x1 {
                m.get(x, y).hash(&mut h);
            }
        }
    } else {
        "sin selección".hash(&mut h);
    }
    Huella {
        tam: (d.width, d.height),
        dpi: d.dpi.to_bits(),
        papel: d.background.to_u8(),
        capas,
        seleccion: h.finish(),
        extras: format!("{:?}", d.extras()),
    }
}

/// Capas como «id(padre)» de abajo arriba, con la activa marcada.
fn estructura(l: &Lienzo) -> String {
    l.doc
        .layers
        .iter()
        .enumerate()
        .map(|(i, c)| {
            format!(
                "{}{}{}{}",
                if i == l.doc.active { "*" } else { "" },
                c.id.0,
                if c.is_group() { "G" } else { "" },
                c.parent.map_or(String::new(), |p| format!("({})", p.0))
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Qué partes de dos huellas difieren (para los mensajes de error).
fn diferencias(a: &Huella, b: &Huella) -> String {
    let mut v = Vec::new();
    if a.tam != b.tam {
        v.push(format!("tamaño {:?} ≠ {:?}", a.tam, b.tam));
    }
    if a.dpi != b.dpi {
        v.push("ppp".to_string());
    }
    if a.papel != b.papel {
        v.push("papel".to_string());
    }
    if a.seleccion != b.seleccion {
        v.push("selección".to_string());
    }
    if a.extras != b.extras {
        v.push("extras".to_string());
    }
    if a.capas != b.capas {
        v.push(format!(
            "capas:\n  {:?}\n  {:?}",
            a.capas
                .iter()
                .map(|c| (c.0, c.1, &c.2.name, c.3 % 1000))
                .collect::<Vec<_>>(),
            b.capas
                .iter()
                .map(|c| (c.0, c.1, &c.2.name, c.3 % 1000))
                .collect::<Vec<_>>()
        ));
    }
    v.join("; ")
}

/// Estructura de capas válida: ids únicos, padres que existen, son carpetas
/// y contienen a sus hijas en su bloque, sin ciclos, y la activa existe.
fn comprobar(l: &Lienzo, paso: usize, op: &str) {
    let d = &l.doc;
    let ctx = || format!("paso {paso} ({op})");
    assert!(!d.layers.is_empty(), "sin capas en {}", ctx());
    assert!(d.active < d.layers.len(), "capa activa fuera en {}", ctx());
    let mut ids: Vec<_> = d.layers.iter().map(|c| c.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), d.layers.len(), "ids repetidos en {}", ctx());
    for (i, c) in d.layers.iter().enumerate() {
        if let Some(p) = c.parent {
            let gi = d
                .index_of(p)
                .unwrap_or_else(|| panic!("padre inexistente en {}", ctx()));
            assert!(
                d.layers[gi].is_group(),
                "el padre no es carpeta en {}",
                ctx()
            );
            assert!(gi > i, "carpeta debajo de su hija en {}", ctx());
            assert!(
                d.block(gi).contains(&i),
                "hija fuera del bloque de su carpeta en {}",
                ctx()
            );
        }
        let mut n = 0;
        for _ in d.ancestors(i) {
            n += 1;
            assert!(n <= d.layers.len(), "ciclo de carpetas en {}", ctx());
        }
    }
    // Los bloques de carpeta son contiguos: todo lo que hay en el bloque
    // desciende de la carpeta.
    for (gi, g) in d.layers.iter().enumerate() {
        if !g.is_group() {
            continue;
        }
        for j in d.block(gi) {
            if j != gi {
                assert!(
                    d.is_ancestor(g.id, j),
                    "capa ajena dentro de una carpeta en {}",
                    ctx()
                );
            }
        }
    }
}

fn pinceles() -> (Vec<Resuelto>, PressureCurve) {
    let b = Biblioteca::integrada();
    let ids = ["pluma-g", "acuarela", "borrador", "trama-40", "aerografo"];
    let mut v: Vec<Resuelto> = ids
        .iter()
        .filter_map(|id| b.buscar(id))
        .map(|p| Resuelto::new(p.ajustes.clone(), &b.recursos))
        .collect();
    // Si los ids cambian, que la prueba siga pintando con algo.
    for p in b.pinceles.iter().step_by(17).take(6) {
        v.push(Resuelto::new(p.ajustes.clone(), &b.recursos));
    }
    (v, PressureCurve::default())
}

fn trazo(l: &mut Lienzo, az: &mut Azar, pinceles: &[Resuelto], curva: &PressureCurve) {
    let p = pinceles[az.hasta(pinceles.len())].clone();
    let (w, h) = (l.doc.width as f32, l.doc.height as f32);
    let mut x = az.f() * w;
    let mut y = az.f() * h;
    let color = Color::rgb(az.f(), az.f(), az.f());
    if !l.empezar_trazo(InputPoint::new(x, y, az.f()), p, curva, color, az.f() < 0.3) {
        return;
    }
    for k in 0..(5 + az.hasta(30)) {
        x += (az.f() - 0.5) * 40.0;
        y += (az.f() - 0.5) * 40.0;
        let mut q = InputPoint::new(x, y, az.f());
        q.time = k as f64 * 0.008;
        l.seguir_trazo(q);
    }
    l.terminar_trazo();
}

fn rect_azar(az: &mut Azar, w: i32, h: i32) -> IRect {
    let x0 = az.hasta(w as usize + 20) as i32 - 10;
    let y0 = az.hasta(h as usize + 20) as i32 - 10;
    IRect::new(
        x0,
        y0,
        x0 + 1 + az.hasta(w as usize) as i32,
        y0 + 1 + az.hasta(h as usize) as i32,
    )
}

/// Ejecuta una operación al azar y devuelve su nombre.
fn operacion(
    l: &mut Lienzo,
    az: &mut Azar,
    pinceles: &[Resuelto],
    curva: &PressureCurve,
) -> &'static str {
    let (w, h) = (l.doc.width as i32, l.doc.height as i32);
    let n = l.doc.layers.len();
    match az.hasta(43) {
        0..=3 => {
            trazo(l, az, pinceles, curva);
            "trazo"
        }
        4 => {
            l.nueva_capa();
            "nueva capa"
        }
        5 => {
            l.nueva_carpeta();
            "nueva carpeta"
        }
        6 => {
            l.duplicar_capa();
            "duplicar"
        }
        7 => {
            l.borrar_capa();
            "borrar capa"
        }
        8 => {
            l.mover_capa(if az.hasta(2) == 0 { 1 } else { -1 });
            "mover capa"
        }
        9 => {
            l.mover_capa_extremo(az.hasta(2) == 0);
            "mover al extremo"
        }
        10 => {
            let donde = [Soltar::Encima, Soltar::Debajo, Soltar::Dentro][az.hasta(3)];
            l.soltar_capa(az.hasta(n), az.hasta(n), donde);
            "soltar capa"
        }
        11 => {
            l.agrupar();
            "agrupar"
        }
        12 => {
            l.desagrupar();
            "desagrupar"
        }
        13 => {
            l.fusionar_abajo();
            "fusionar abajo"
        }
        14 => {
            l.fusionar_visibles(az.hasta(2) == 0);
            "fusionar visibles"
        }
        15 => {
            l.activar_capa(az.hasta(n));
            "activar"
        }
        16 => {
            let i = az.hasta(n);
            let k = az.hasta(5);
            l.cambiar_props(i, |p| match k {
                0 => p.visible = !p.visible,
                1 => p.opacity = 0.3,
                2 => p.lock_alpha = !p.lock_alpha,
                3 => p.clip = !p.clip,
                _ => p.name.push('x'),
            });
            "propiedades"
        }
        17 => {
            let op = [
                MaskOp::Replace,
                MaskOp::Add,
                MaskOp::Subtract,
                MaskOp::Intersect,
            ][az.hasta(4)];
            l.seleccionar(Mask::rect(rect_azar(az, w, h)), op);
            "seleccionar"
        }
        18 => {
            l.deseleccionar();
            "deseleccionar"
        }
        19 => {
            l.invertir_seleccion();
            "invertir selección"
        }
        20 => {
            l.rellenar(
                (az.f() as f64 * w as f64, az.f() as f64 * h as f64),
                Color::rgb(az.f(), 0.2, 0.8),
                0.2,
                az.hasta(2) == 0,
                Muestra::Capa,
                1,
            );
            "bote"
        }
        21 => {
            l.borrar_contenido();
            "borrar contenido"
        }
        22 => {
            l.girar_lienzo(1 + az.hasta(3) as i32);
            "girar lienzo"
        }
        23 => {
            l.voltear_lienzo(az.hasta(2) == 0);
            "voltear lienzo"
        }
        24 => {
            let nw = (w + az.hasta(60) as i32 - 30).clamp(16, 400) as u32;
            let nh = (h + az.hasta(60) as i32 - 30).clamp(16, 400) as u32;
            l.tamano_lienzo(nw, nh, (az.f() as f64, az.f() as f64));
            "tamaño del lienzo"
        }
        25 => {
            l.recortar_a_seleccion();
            "recortar"
        }
        26 => {
            let g = if az.hasta(3) == 0 {
                None
            } else {
                let a = rect_azar(az, w, h);
                Some(Guias {
                    acabado: a,
                    marco: a,
                })
            };
            l.poner_guias(g);
            "guías"
        }
        27 => {
            l.abrir_extras();
            if az.hasta(2) == 0 {
                l.doc.mesas.push(Mesa {
                    nombre: "M".into(),
                    rect: rect_azar(az, w, h),
                });
            } else {
                let mut t = Trazado::nuevo("T");
                for _ in 0..(1 + az.hasta(5)) {
                    t.nodos.push(Nodo::suave(
                        (az.f() * w as f32, az.f() * h as f32),
                        (az.f() * w as f32, az.f() * h as f32),
                    ));
                }
                t.cerrado = az.hasta(2) == 0;
                l.doc.trazados.push(t);
            }
            l.cerrar_extras("extras");
            "mesa o trazado"
        }
        28 => {
            let m = l.doc.trazados.first().map(|t| t.mascara(l.bounds()));
            if let Some(m) = m {
                l.rellenar_mascara(&m, Color::BLACK, "Rellenar trazado");
            }
            "rellenar trazado"
        }
        29 => {
            l.cambiar_papel(Color::rgb(az.f(), az.f(), az.f()));
            "papel"
        }
        30 => {
            let nw = (w as f32 * (0.5 + az.f())).clamp(8.0, 400.0) as u32;
            let nh = (h as f32 * (0.5 + az.f())).clamp(8.0, 400.0) as u32;
            let dpi = [72.0, 150.0, 300.0, 600.0][az.hasta(4)];
            l.tamano_imagen(nw, nh, dpi, inkora_core::Interpolacion::Bilineal);
            "tamaño de imagen"
        }
        31 => {
            if l.empezar_transformacion(az.hasta(2) == 0) {
                if let Some(t) = l.transformacion.as_mut() {
                    t.m = inkora_core::Afin::traslacion(
                        (az.f() as f64 - 0.5) * 50.0,
                        (az.f() as f64 - 0.5) * 50.0,
                    );
                }
                l.actualizar_transformacion(false);
                if az.hasta(4) == 0 {
                    l.cancelar_transformacion();
                } else {
                    l.aplicar_transformacion();
                }
            }
            "transformar"
        }
        32 => {
            l.deshacer();
            "deshacer"
        }
        34 | 35 => {
            // Generador de manga como lo usa su diálogo: capa nueva con
            // vista previa, y aceptar o cancelar (que deshace la capa).
            let c = l.capa_generada("Trama");
            let t = inkora_core::manga::Trama {
                tipo: inkora_core::manga::TipoTrama::TODOS[az.hasta(5)],
                lpi: 20.0 + az.f() * 60.0,
                angulo: az.f() * 90.0,
                densidad: az.f(),
                color: Color::BLACK,
            };
            let r = inkora_core::manga::trama(&t, 300.0, l.bounds(), l.doc.selection.as_ref());
            l.poner_previa(c, r);
            if az.hasta(3) == 0 {
                l.cancelar_previa();
                l.deshacer();
                "generador cancelado"
            } else {
                l.confirmar_previa("Trama");
                "generador"
            }
        }
        36 => {
            let f = inkora_core::filters::Filtro::Desenfoque {
                radio: 1.0 + az.f() * 4.0,
            };
            if l.previa_filtro(&f) {
                l.aplicar_filtro(&f, "Desenfoque");
            }
            "filtro"
        }
        37 => {
            let (pw, ph) = (1 + az.hasta(50) as u32, 1 + az.hasta(50) as u32);
            let rgba = vec![200u8; (pw * ph * 4) as usize];
            l.pegar(
                pw,
                ph,
                &rgba,
                (az.f() as f64 * w as f64, az.f() as f64 * h as f64),
                "Pegado".into(),
            );
            "pegar"
        }
        38 => {
            texto_nuevo(l, az, w, h);
            "texto"
        }
        39 => {
            // Editar un texto: borrar, escribir, cambiar estilo o cancelar.
            let mut textos: Vec<usize> = (0..n)
                .filter(|&i| l.doc.layers[i].texto.is_some())
                .collect();
            if textos.is_empty() {
                // Si no hay, se crea uno (los trazos y giros los rasterizan).
                texto_nuevo(l, az, w, h);
                textos = (0..l.doc.layers.len())
                    .filter(|&i| l.doc.layers[i].texto.is_some())
                    .collect();
            }
            if textos.is_empty() {
                return "editar texto (no hay)";
            }
            let i = textos[az.hasta(textos.len())];
            if l.editar_texto(Some(i), Default::default())
                && let Some(e) = l.texto.as_mut()
            {
                match az.hasta(4) {
                    0 => e.seleccionar_todo(),
                    1 => e.borrar(true, az.hasta(2) == 0),
                    2 => e.texto.tam = 6.0 + az.f() * 40.0,
                    _ => e.texto.negrita = !e.texto.negrita,
                }
                e.insertar(["!", "", "ゴゴゴ", "a b"][az.hasta(4)]);
                l.actualizar_texto();
                if az.hasta(5) == 0 {
                    l.cancelar_texto();
                } else {
                    l.confirmar_texto();
                }
            }
            "editar texto"
        }
        40 => {
            let textos: Vec<usize> = (0..n)
                .filter(|&i| l.doc.layers[i].texto.is_some())
                .collect();
            if let Some(&i) = textos.first() {
                l.rasterizar_texto(i);
            }
            "rasterizar texto"
        }
        41 => {
            // Herramienta Recortar: marco al azar, a veces girado o más
            // grande que el lienzo.
            let mut r = crate::recorte_ui::Recorte::de_rect(
                az.f() as f64 * w as f64 - 20.0,
                az.f() as f64 * h as f64 - 20.0,
                az.f() as f64 * w as f64 + 30.0,
                az.f() as f64 * h as f64 + 30.0,
            );
            r.w = r.w.clamp(4.0, 300.0);
            r.h = r.h.clamp(4.0, 300.0);
            if az.hasta(3) == 0 {
                r.ang = (az.f() as f64 - 0.5) * 1.5;
            }
            l.recortar(r.matriz(), r.tamano(), r.ang != 0.0);
            "herramienta recortar"
        }
        _ => {
            l.rehacer();
            "rehacer"
        }
    }
}

/// Texto nuevo al azar (horizontal o vertical, a veces en caja).
fn texto_nuevo(l: &mut Lienzo, az: &mut Azar, w: i32, h: i32) {
    {
        let mut t = inkora_core::Texto {
            x: az.f() * w as f32,
            y: az.f() * h as f32,
            tam: 8.0 + az.f() * 30.0,
            vertical: az.hasta(3) == 0,
            contorno: if az.hasta(2) == 0 { az.f() * 4.0 } else { 0.0 },
            ..Default::default()
        };
        if az.hasta(2) == 0 {
            t.caja = Some(10.0 + az.f() * 80.0);
        }
        if az.hasta(3) == 0 {
            t.relieve = az.f() * 5.0;
        }
        if az.hasta(2) == 0 {
            let formas = inkora_core::FormaGlobo::TODAS;
            t.globo = Some(inkora_core::Globo {
                forma: formas[az.hasta(formas.len())],
                cola: (az.hasta(3) != 0).then(|| ((az.f() - 0.5) * 300.0, (az.f() - 0.3) * 300.0)),
                grosor: az.f() * 6.0,
                ..Default::default()
            });
        }
        if l.editar_texto(None, t) {
            if let Some(e) = l.texto.as_mut() {
                e.insertar(["¡Pum!", "ドン", "Hola\nmundo", "ok"][az.hasta(4)]);
            }
            l.actualizar_texto();
            l.confirmar_texto();
        }
    }
}

/// Las fuentes del texto (una vez para todas las pruebas).
fn cargar_fuentes() {
    static UNA: std::sync::Once = std::sync::Once::new();
    UNA.call_once(|| {
        let incluidas =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fuentes");
        let propias = std::env::temp_dir().join("inkora-pruebas-fuentes-app");
        crate::lienzo::poner_fuentes(inkora_text::Fuentes::cargar(
            Some(&incluidas),
            &propias,
            false,
        ));
    });
}

/// Guarda (incremental si ya se guardó en esa ruta) y comprueba que al
/// abrir el archivo sale el mismo documento (la selección no se guarda).
fn guardar_y_abrir(l: &mut Lienzo, ruta: &std::path::Path, contexto: &str) {
    l.asentar();
    l.guardado
        .guardar(&l.doc, ruta)
        .unwrap_or_else(|e| panic!("{contexto}: no se pudo guardar: {e:#}"));
    let (doc, _) =
        inkora_io::abrir(ruta).unwrap_or_else(|e| panic!("{contexto}: no se pudo abrir: {e:#}"));
    let abierto = Lienzo::desde(doc, None, inkora_io::Guardado::new());
    let (mut a, mut b) = (huella(l), huella(&abierto));
    a.seleccion = 0;
    b.seleccion = 0;
    // La carpeta abierta o cerrada sí se guarda, pero la huella la ignora.
    assert!(
        a == b,
        "{contexto}: el archivo no coincide: {}",
        diferencias(&a, &b)
    );
    assert_eq!(abierto.doc.active, l.doc.active, "{contexto}: capa activa");
}

#[test]
fn reabrir_editar_y_deshacer_texto_sin_rasterizar() {
    cargar_fuentes();
    let ruta = std::env::temp_dir().join(format!("inkora-editar-{}.ink", std::process::id()));
    let mut l = Lienzo::nuevo(256, 160, Color::WHITE, 300.0);
    let estilo = inkora_core::Texto {
        familia: "Bangers".into(),
        tam: 24.0,
        contorno: 1.0,
        globo: Some(inkora_core::Globo::default()),
        ..Default::default()
    };
    assert!(l.editar_texto(None, estilo));
    l.texto.as_mut().unwrap().insertar("¡Hola!");
    l.actualizar_texto();
    l.confirmar_texto();
    let i = l.doc.active;
    let original = l.doc.layers[i].texto.clone().unwrap();
    l.guardado.guardar(&l.doc, &ruta).unwrap();
    let (doc, guardado) = inkora_io::abrir(&ruta).unwrap();
    let mut abierto = Lienzo::desde(doc, Some(ruta.clone()), guardado);
    assert!(abierto.editar_texto(Some(i), Default::default()));
    let editor = abierto.texto.as_mut().unwrap();
    editor.seleccionar_todo();
    editor.insertar("Viñeta 2");
    abierto.actualizar_texto();
    abierto.confirmar_texto();
    let mut esperado = (*original).clone();
    esperado.contenido = "Viñeta 2".into();
    assert_eq!(abierto.doc.layers[i].texto.as_deref(), Some(&esperado));
    abierto.deshacer();
    assert!(!abierto.modificado);
    assert_eq!(abierto.doc.layers[i].texto.as_ref(), Some(&original));
    abierto.rehacer();
    assert!(abierto.modificado);
    abierto.guardado.guardar(&abierto.doc, &ruta).unwrap();
    let (final_, _) = inkora_io::abrir(&ruta).unwrap();
    assert_eq!(final_.layers[i].texto.as_deref(), Some(&esperado));
    let _ = std::fs::remove_file(ruta);
}

#[test]
fn guardar_deshacer_y_editar_otra_rama() {
    let mut l = Lienzo::nuevo(64, 64, Color::WHITE, 300.0);
    l.nueva_capa();
    l.marcar_guardado();
    l.deshacer();
    assert!(l.modificado);
    l.rehacer();
    assert!(!l.modificado);
    l.deshacer();
    l.nueva_capa();
    assert!(l.modificado);
    l.nueva_capa();
    l.deshacer();
    assert!(l.modificado);
}

fn sesion(semilla: u64, pasos: usize) {
    cargar_fuentes();
    let mut l = Lienzo::nuevo(160, 120, Color::WHITE, 300.0);
    let carpeta =
        std::env::temp_dir().join(format!("inkora-prueba-{}-{semilla}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let ruta = carpeta.join("sesion.ink");
    l.historial = History::new(usize::MAX, usize::MAX);
    let (pinceles, curva) = pinceles();
    assert!(!pinceles.is_empty());
    let mut az = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let inicio = huella(&l);
    // Estado del documento en cada posición del historial.
    let mut estados = std::collections::HashMap::new();
    estados.insert(0usize, (huella(&l), "inicio", 0usize));
    for paso in 0..pasos {
        let previa = l.historial.names().0.len();
        let antes_op = if std::env::var("INKORA_TRAZA").is_ok() {
            Some(estructura(&l))
        } else {
            None
        };
        let op = operacion(&mut l, &mut az, &pinceles, &curva);
        if let Some(a) = antes_op
            && std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| comprobar(&l, paso, op)))
                .is_err()
        {
            panic!(
                "semilla {semilla}, paso {paso} ({op})\nantes:   {a}\ndespués: {}",
                estructura(&l)
            );
        }
        comprobar(&l, paso, op);
        if paso % 40 == 39 {
            guardar_y_abrir(&mut l, &ruta, &format!("semilla {semilla}, paso {paso}"));
        }
        let k = l.historial.names().0.len();
        // Un paso nuevo borra lo que se podía rehacer; y de las posiciones
        // intermedias de una operación con varios pasos no hay estado.
        if !l.historial.can_redo() {
            estados.retain(|&j, _| j <= k);
        }
        for j in previa + 1..k {
            estados.remove(&j);
        }
        if std::env::var("INKORA_TRAZA").is_ok() {
            eprintln!(
                "paso {paso}: {op} -> posición {k} «{}»",
                l.historial.last_name().unwrap_or("")
            );
        }
        estados.insert(k, (huella(&l), op, paso));
    }
    // Si la sesión acabó con pasos por rehacer, el final es tras rehacerlos.
    while l.historial.can_redo() {
        l.rehacer();
        comprobar(&l, pasos, "rehacer lo pendiente");
    }
    let fin = huella(&l);
    let mut n = 0;
    while l.historial.can_undo() {
        l.deshacer();
        comprobar(&l, n, "deshacer todo");
        let k = l.historial.names().0.len();
        if let Some((h, op, paso)) = estados.get(&k) {
            let a = huella(&l);
            assert!(
                &a == h,
                "semilla {semilla}: deshacer hasta la posición {k} no coincide con el paso {paso} ({op}): {}",
                diferencias(&a, h)
            );
        }
        n += 1;
    }
    assert_eq!(
        huella(&l),
        inicio,
        "semilla {semilla}: deshacer todo no vuelve al inicio"
    );
    while l.historial.can_redo() {
        l.rehacer();
        comprobar(&l, n, "rehacer todo");
        let k = l.historial.names().0.len();
        if let Some((h, op, paso)) = estados.get(&k) {
            let a = huella(&l);
            assert!(
                &a == h,
                "semilla {semilla}: rehacer «{}» (posición {k}) no coincide con el paso {paso} ({op}): {}",
                l.historial.last_name().unwrap_or(""),
                diferencias(&a, h)
            );
        }
        n += 1;
    }
    assert_eq!(
        huella(&l),
        fin,
        "semilla {semilla}: rehacer todo no vuelve al final"
    );
    guardar_y_abrir(&mut l, &ruta, &format!("semilla {semilla}, final"));
    let _ = std::fs::remove_dir_all(&carpeta);
}

#[test]
fn sesiones_aleatorias_con_deshacer_y_rehacer() {
    // INKORA_SEMILLAS=n alarga la prueba (para buscar fallos raros a mano).
    let n = std::env::var("INKORA_SEMILLAS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(24);
    for semilla in 1..=n {
        sesion(semilla, 260);
    }
}

#[test]
fn una_referencia_no_rompe_el_historial() {
    let mut l = Lienzo::nuevo(64, 64, Color::WHITE, 300.0);
    l.anadir_referencia(Reference {
        name: "r".into(),
        width: 1,
        height: 1,
        rgba: std::sync::Arc::new(vec![255; 4]),
    });
    l.nueva_capa();
    l.deshacer();
    l.rehacer();
    assert_eq!(l.doc.references.len(), 1);
}
