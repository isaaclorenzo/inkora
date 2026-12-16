//! Puntas de imagen y texturas de papel.
//!
//! Una punta es una o varias imágenes en escala de grises (255 = pinta del
//! todo). Cada imagen guarda una pirámide de reducciones para que una punta
//! grande usada a pocos píxeles no se vea con dientes. Una textura es una
//! imagen que se repite en coordenadas del documento.

use std::sync::Arc;

use rustc_hash::FxHashMap;

/// Una imagen de 8 bits.
#[derive(Clone, Debug)]
pub struct Gris {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Gris {
    pub fn new(w: usize, h: usize, px: Vec<u8>) -> Self {
        debug_assert_eq!(px.len(), w * h);
        Self { w, h, px }
    }

    fn mitad(&self) -> Gris {
        let (w, h) = ((self.w / 2).max(1), (self.h / 2).max(1));
        let mut px = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut s = 0u32;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let sx = (x * 2 + dx).min(self.w - 1);
                    let sy = (y * 2 + dy).min(self.h - 1);
                    s += self.px[sy * self.w + sx] as u32;
                }
                px[y * w + x] = ((s + 2) / 4) as u8;
            }
        }
        Gris { w, h, px }
    }

    /// Muestra bilineal en coordenadas de píxel (centros en +0.5).
    #[inline]
    fn bilineal(&self, x: f32, y: f32) -> f32 {
        let fx = x - 0.5;
        let fy = y - 0.5;
        let x0 = fx.floor();
        let y0 = fy.floor();
        let (tx, ty) = (fx - x0, fy - y0);
        let (x0, y0) = (x0 as isize, y0 as isize);
        let at = |x: isize, y: isize| -> f32 {
            if x < 0 || y < 0 || x >= self.w as isize || y >= self.h as isize {
                0.0
            } else {
                self.px[y as usize * self.w + x as usize] as f32
            }
        };
        let a = at(x0, y0) + (at(x0 + 1, y0) - at(x0, y0)) * tx;
        let b = at(x0, y0 + 1) + (at(x0 + 1, y0 + 1) - at(x0, y0 + 1)) * tx;
        (a + (b - a) * ty) / 255.0
    }
}

/// Una imagen de punta con su pirámide de reducciones.
#[derive(Debug)]
pub struct Cuadro {
    niveles: Vec<Gris>,
}

impl Cuadro {
    pub fn new(g: Gris) -> Self {
        let mut niveles = vec![g];
        while niveles.last().is_some_and(|g| g.w.max(g.h) > 4) {
            let m = niveles.last().unwrap().mitad();
            niveles.push(m);
        }
        Self { niveles }
    }

    pub fn base(&self) -> &Gris {
        &self.niveles[0]
    }
}

/// Punta de imagen.
#[derive(Debug)]
pub struct Punta {
    pub nombre: String,
    pub cuadros: Vec<Cuadro>,
    /// Separación recomendada por el archivo de origen (fracción del diámetro).
    pub espaciado: Option<f32>,
}

impl Punta {
    pub fn new(nombre: impl Into<String>, imagenes: Vec<Gris>) -> Self {
        Self {
            nombre: nombre.into(),
            cuadros: imagenes.into_iter().map(Cuadro::new).collect(),
            espaciado: None,
        }
    }

    /// Cobertura (0..=1) en coordenadas normalizadas: `u`, `v` en −1..=1
    /// cubren el lado mayor de la imagen. `diametro` elige el nivel.
    #[inline]
    pub fn cobertura(&self, cuadro: usize, u: f32, v: f32, diametro: f32) -> f32 {
        let Some(c) = self.cuadros.get(cuadro % self.cuadros.len().max(1)) else {
            return 0.0;
        };
        let base = &c.niveles[0];
        let lado = base.w.max(base.h) as f32;
        // Nivel cuya resolución se acerca más al tamaño en pantalla.
        let mut n = 0;
        while n + 1 < c.niveles.len() && lado / (1 << (n + 1)) as f32 >= diametro {
            n += 1;
        }
        let g = &c.niveles[n];
        let escala = g.w.max(g.h) as f32 / 2.0;
        let x = g.w as f32 / 2.0 + u * escala;
        let y = g.h as f32 / 2.0 + v * escala;
        g.bilineal(x, y)
    }

    /// Proporción alto / ancho del primer cuadro.
    pub fn proporcion(&self) -> f32 {
        self.cuadros
            .first()
            .map_or(1.0, |c| c.base().h as f32 / c.base().w.max(1) as f32)
    }
}

/// Textura de papel que se repite.
#[derive(Debug)]
pub struct Textura {
    pub nombre: String,
    pub img: Gris,
}

impl Textura {
    /// Valor 0..=1 en el píxel del documento (x, y) con la escala dada.
    #[inline]
    pub fn valor(&self, x: i32, y: i32, escala: f32) -> f32 {
        let e = escala.max(0.05);
        let tx = ((x as f32 / e) as i64).rem_euclid(self.img.w as i64) as usize;
        let ty = ((y as f32 / e) as i64).rem_euclid(self.img.h as i64) as usize;
        self.img.px[ty * self.img.w + tx] as f32 / 255.0
    }
}

/// Todas las puntas y texturas disponibles, por identificador.
#[derive(Default, Clone)]
pub struct Recursos {
    pub puntas: FxHashMap<String, Arc<Punta>>,
    pub texturas: FxHashMap<String, Arc<Textura>>,
}

impl Recursos {
    pub fn punta(&self, id: &str) -> Option<Arc<Punta>> {
        if id.is_empty() {
            return None;
        }
        self.puntas.get(id).cloned()
    }

    pub fn textura(&self, id: &str) -> Option<Arc<Textura>> {
        if id.is_empty() {
            return None;
        }
        self.texturas.get(id).cloned()
    }
}

/// Un pincel listo para pintar: ajustes y recursos resueltos.
#[derive(Clone)]
pub struct Resuelto {
    pub ajustes: crate::BrushSettings,
    pub punta: Option<Arc<Punta>>,
    pub textura: Option<Arc<Textura>>,
}

impl Resuelto {
    pub fn new(ajustes: crate::BrushSettings, r: &Recursos) -> Self {
        Self {
            punta: r.punta(&ajustes.punta),
            textura: r.textura(&ajustes.textura),
            ajustes,
        }
    }

    pub fn simple(ajustes: crate::BrushSettings) -> Self {
        Self {
            ajustes,
            punta: None,
            textura: None,
        }
    }
}
