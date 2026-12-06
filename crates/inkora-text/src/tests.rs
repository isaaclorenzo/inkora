use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use inkora_core::{Alineacion, Color, Texto};

use crate::{Fuentes, Origen, dibujar, maquetar, muestra};

fn incluidas() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fuentes")
}

/// Cargar las fuentes cuesta: se comparten entre las pruebas.
fn fuentes() -> std::sync::MutexGuard<'static, Fuentes> {
    static F: OnceLock<Mutex<Fuentes>> = OnceLock::new();
    F.get_or_init(|| {
        let propias = std::env::temp_dir().join("inkora-pruebas-fuentes-propias");
        Mutex::new(Fuentes::cargar(Some(&incluidas()), &propias, false))
    })
    .lock()
    .unwrap_or_else(|e| e.into_inner())
}

fn pixeles(r: inkora_core::IRect) -> impl Iterator<Item = (i32, i32)> {
    (r.y0..r.y1).flat_map(move |y| (r.x0..r.x1).map(move |x| (x, y)))
}

fn texto(s: &str) -> Texto {
    Texto {
        contenido: s.into(),
        x: 100.0,
        y: 50.0,
        tam: 40.0,
        ..Default::default()
    }
}

#[test]
fn carga_las_fuentes_incluidas_con_su_categoria() {
    let f = fuentes();
    assert!(f.familias().len() > 250, "{}", f.familias().len());
    let comic = f.buscar("comic neue").expect("Comic Neue");
    assert_eq!(comic.origen, Origen::Incluida);
    assert_eq!(comic.categoria, "Cómic y bocadillos");
    assert!(comic.negrita && comic.cursiva);
    let bangers = f.buscar("Bangers").unwrap();
    assert!(!bangers.negrita);
    assert_eq!(
        f.buscar("Dela Gothic One").unwrap().categoria,
        "Japonesa (manga)"
    );
    assert_eq!(f.resolver("No existe"), "Comic Neue");
}

#[test]
fn dibuja_el_texto_donde_toca() {
    let mut f = fuentes();
    let (g, m) = dibujar(&mut f, &texto("Hola"));
    assert!(!g.is_empty());
    let b = g.bounds_contenido();
    // Empieza cerca de x = 100 y la línea mide unos 40 px.
    assert!(b.x0 >= 98 && b.x0 < 115, "{b:?}");
    assert!(b.y0 >= 50 && b.y1 <= 50 + 60, "{b:?}");
    assert!(b.width() > 50 && b.width() < 120, "{b:?}");
    let [x0, y0, x1, _] = m.caja;
    assert_eq!((x0, y0), (100.0, 50.0));
    assert!(x1 > 150.0);
    // Color negro opaco en algún píxel.
    assert!(pixeles(b).any(|(x, y)| g.pixel(x, y) == [0, 0, 0, 255]));
}

#[test]
fn el_contorno_agranda_y_va_debajo() {
    let mut f = fuentes();
    let mut t = texto("O");
    let (g0, _) = dibujar(&mut f, &t);
    t.contorno = 6.0;
    t.color_contorno = Color::WHITE;
    let (g1, _) = dibujar(&mut f, &t);
    let (b0, b1) = (g0.bounds_contenido(), g1.bounds_contenido());
    assert!(b1.x0 <= b0.x0 - 5 && b1.x1 >= b0.x1 + 5, "{b0:?} {b1:?}");
    // Hay blanco (contorno) y negro (relleno).
    assert!(pixeles(b1).any(|(x, y)| g1.pixel(x, y) == [255, 255, 255, 255]));
    assert!(pixeles(b1).any(|(x, y)| g1.pixel(x, y) == [0, 0, 0, 255]));
}

#[test]
fn cursor_y_seleccion() {
    let mut f = fuentes();
    let t = texto("ab\ncd");
    let m = maquetar(&mut f, &t);
    assert_eq!(m.lineas.len(), 2);
    let x = |b| m.cursor(b).0.0;
    let y = |b| m.cursor(b).0.1;
    assert!(x(0) < x(1) && x(1) < x(2));
    assert!(y(3) > y(0));
    assert_eq!(m.indice_en((90.0, 55.0)), 0);
    assert_eq!(m.indice_en((900.0, 55.0)), 2);
    assert_eq!(m.indice_en((900.0, 100.0)), 5);
    assert_eq!(m.mover_linea(1, 1), 4);
    assert_eq!(m.mover_linea(4, -1), 1);
    assert_eq!(m.extremos_linea(4), (3, 5));
    assert_eq!(m.seleccion(1, 4).len(), 2);
    // Texto vacío: cursor en la esquina.
    let m = maquetar(&mut f, &texto(""));
    assert_eq!(m.cursor(0).0, (100.0, 50.0));
}

#[test]
fn caja_parte_lineas_y_alinea() {
    let mut f = fuentes();
    let mut t = texto("uno dos tres cuatro cinco seis");
    t.caja = Some(150.0);
    let m = maquetar(&mut f, &t);
    assert!(m.lineas.len() >= 3, "{}", m.lineas.len());
    assert!(m.lineas.iter().all(|l| l.a1 <= 100.0 + 150.0 + 1.0));
    t.alineacion = Alineacion::Derecha;
    let m = maquetar(&mut f, &t);
    assert!(
        m.lineas.iter().all(|l| (l.a1 - 250.0).abs() < 25.0),
        "{:?}",
        m.lineas.iter().map(|l| l.a1).collect::<Vec<_>>()
    );
}

#[test]
fn vertical_en_columnas_de_derecha_a_izquierda() {
    let mut f = fuentes();
    let mut t = texto("ドーン\nあ、い");
    t.familia = "Dela Gothic One".into();
    t.vertical = true;
    t.x = 500.0;
    let (g, m) = dibujar(&mut f, &t);
    assert!(m.vertical);
    assert_eq!(m.lineas.len(), 2);
    // La primera columna está a la derecha.
    assert!(m.lineas[0].c0 > m.lineas[1].c0);
    // Va hacia abajo.
    let (y0, y1) = (m.cursor(0).0.1, m.cursor(3).0.1);
    assert!(y1 > y0);
    let b = g.bounds_contenido();
    assert!(b.x1 <= 502 && b.x0 >= 500 - 2 * 48 - 4, "{b:?}");
    assert!(b.height() > b.width(), "{b:?}");
    // Con caja: las columnas se parten.
    t.contenido = "あいうえおかきくけこ".into();
    t.caja = Some(130.0);
    let m = maquetar(&mut f, &t);
    assert!(m.lineas.len() >= 3);
}

#[test]
fn japones_y_coreano_se_dibujan() {
    let mut f = fuentes();
    for (fam, s) in [
        ("Dela Gothic One", "ゴゴゴ"),
        ("Black Han Sans", "쾅!"),
        ("Bangers", "BOOM!"),
    ] {
        let mut t = texto(s);
        t.familia = fam.into();
        let (g, _) = dibujar(&mut f, &t);
        assert!(g.bounds_contenido().width() > 40, "{fam}");
    }
}

#[test]
fn negrita_falsa_engruesa() {
    let mut f = fuentes();
    let mut t = texto("III");
    t.familia = "Bangers".into();
    let contar = |g: &inkora_core::TileGrid| {
        let b = g.bounds_contenido();
        pixeles(b).filter(|&(x, y)| g.pixel(x, y)[3] > 128).count()
    };
    let (g0, _) = dibujar(&mut f, &t);
    t.negrita = true;
    let (g1, m) = dibujar(&mut f, &t);
    assert!(m.negrita_falsa);
    assert!(contar(&g1) > contar(&g0) + 20);
}

#[test]
fn muestra_para_el_selector() {
    let mut f = fuentes();
    let l = muestra(&mut f, "Permanent Marker", "Permanent Marker", 20.0);
    assert!(l.w > 60 && l.h > 10);
    assert!(l.alfa.iter().any(|&a| a > 200));
}

#[test]
fn entradas_raras_no_rompen() {
    let mut f = fuentes();
    for t in [
        Texto {
            tam: f32::NAN,
            ..texto("x")
        },
        Texto {
            tam: 0.0,
            ..texto("x")
        },
        Texto {
            caja: Some(-5.0),
            ..texto("abc def")
        },
        Texto {
            caja: Some(f32::INFINITY),
            ..texto("abc")
        },
        Texto {
            interlineado: 0.0,
            ..texto("a\n\n\nb")
        },
        Texto {
            contorno: f32::NAN,
            ..texto("a")
        },
        Texto {
            vertical: true,
            caja: Some(1.0),
            ..texto("\n\n")
        },
        texto("\u{0301}\u{200d}👍🏽 \t é"),
    ] {
        let (_, m) = dibujar(&mut f, &t);
        let _ = m.cursor(t.contenido.len());
        let _ = m.indice_en((0.0, 0.0));
    }
}
