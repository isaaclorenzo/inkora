//! Transformación de la vista: zoom, rotación, espejo y desplazamiento.
//!
//! pantalla = M · (doc − centro) + centro_del_visor, con
//! M = zoom · Rotación(θ) · Espejo.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vista {
    pub zoom: f64,
    /// Radianes, sentido horario en pantalla.
    pub rotacion: f64,
    pub espejo: bool,
    /// Punto del documento que se ve en el centro del visor.
    pub centro: (f64, f64),
    /// Tamaño del visor en píxeles físicos.
    pub visor: (f64, f64),
}

pub const ZOOM_MIN: f64 = 0.01;
pub const ZOOM_MAX: f64 = 64.0;

impl Default for Vista {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            rotacion: 0.0,
            espejo: false,
            centro: (0.0, 0.0),
            visor: (1.0, 1.0),
        }
    }
}

impl Vista {
    /// Vista que encaja el documento en el visor con un margen.
    pub fn ajustada(doc: (f64, f64), visor: (f64, f64)) -> Self {
        let margen = 48.0;
        let zx = (visor.0 - margen * 2.0).max(16.0) / doc.0.max(1.0);
        let zy = (visor.1 - margen * 2.0).max(16.0) / doc.1.max(1.0);
        Self {
            zoom: zx.min(zy).clamp(ZOOM_MIN, ZOOM_MAX),
            rotacion: 0.0,
            espejo: false,
            centro: (doc.0 / 2.0, doc.1 / 2.0),
            visor,
        }
    }

    fn f(&self) -> f64 {
        if self.espejo { -1.0 } else { 1.0 }
    }

    /// Matriz 2×2 por columnas (a, b, c, d): pantalla = [a c; b d] · doc + t.
    pub fn matriz(&self) -> ([f64; 4], (f64, f64)) {
        let (s, c) = self.rotacion.sin_cos();
        let (z, f) = (self.zoom, self.f());
        let m = [z * c * f, z * s * f, -z * s, z * c];
        let mut tx = self.visor.0 / 2.0 - (m[0] * self.centro.0 + m[2] * self.centro.1);
        let mut ty = self.visor.1 / 2.0 - (m[1] * self.centro.0 + m[3] * self.centro.1);
        if self.recta() {
            // Sin giro, el lienzo se alinea con los píxeles de la pantalla:
            // si no, a 100 % cada píxel del documento cae entre dos de la
            // pantalla y lo que está bajo el cursor es ambiguo.
            tx = tx.round();
            ty = ty.round();
        }
        (m, (tx, ty))
    }

    /// La vista no está girada (o lo está un múltiplo exacto de 90°).
    fn recta(&self) -> bool {
        let r = self.rotacion.rem_euclid(std::f64::consts::FRAC_PI_2);
        r < 1e-9 || std::f64::consts::FRAC_PI_2 - r < 1e-9
    }

    pub fn doc_a_pantalla(&self, p: (f64, f64)) -> (f64, f64) {
        let (m, t) = self.matriz();
        (m[0] * p.0 + m[2] * p.1 + t.0, m[1] * p.0 + m[3] * p.1 + t.1)
    }

    /// Inversa exacta de [`Self::doc_a_pantalla`].
    pub fn pantalla_a_doc(&self, p: (f64, f64)) -> (f64, f64) {
        let (m, t) = self.matriz();
        let det = m[0] * m[3] - m[2] * m[1];
        if det.abs() < 1e-12 {
            return self.centro;
        }
        let (x, y) = (p.0 - t.0, p.1 - t.1);
        ((m[3] * x - m[2] * y) / det, (-m[1] * x + m[0] * y) / det)
    }

    /// Cambia el zoom manteniendo fijo el punto del documento bajo `pantalla`.
    pub fn zoom_en(&mut self, factor: f64, pantalla: (f64, f64)) {
        let antes = self.pantalla_a_doc(pantalla);
        self.zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        let despues = self.pantalla_a_doc(pantalla);
        self.centro.0 += antes.0 - despues.0;
        self.centro.1 += antes.1 - despues.1;
    }

    /// Gira la vista alrededor de un punto de la pantalla.
    pub fn rotar_en(&mut self, delta: f64, pantalla: (f64, f64)) {
        let antes = self.pantalla_a_doc(pantalla);
        self.rotacion = (self.rotacion + delta).rem_euclid(std::f64::consts::TAU);
        let despues = self.pantalla_a_doc(pantalla);
        self.centro.0 += antes.0 - despues.0;
        self.centro.1 += antes.1 - despues.1;
    }

    /// Desplaza el lienzo `d` píxeles de pantalla.
    pub fn desplazar(&mut self, d: (f64, f64)) {
        let a = self.pantalla_a_doc((self.visor.0 / 2.0, self.visor.1 / 2.0));
        let b = self.pantalla_a_doc((self.visor.0 / 2.0 - d.0, self.visor.1 / 2.0 - d.1));
        self.centro.0 += b.0 - a.0;
        self.centro.1 += b.1 - a.1;
    }

    /// Cambia el tamaño del visor manteniendo el mismo centro del documento.
    pub fn redimensionar(&mut self, visor: (f64, f64)) {
        self.visor = visor;
    }

    pub fn grados(&self) -> f64 {
        self.rotacion.to_degrees()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cerca(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
    }

    #[test]
    fn ida_y_vuelta() {
        let mut v = Vista::ajustada((4000.0, 3000.0), (1600.0, 900.0));
        for &(rot, esp) in &[(0.0, false), (0.7, false), (2.5, true), (5.9, true)] {
            v.rotacion = rot;
            v.espejo = esp;
            v.zoom = 0.37;
            v.centro = (1234.0, 777.0);
            for &p in &[(0.0, 0.0), (10.0, 20.0), (3999.0, 2999.0), (-50.0, 6000.0)] {
                assert!(cerca(v.pantalla_a_doc(v.doc_a_pantalla(p)), p));
            }
        }
    }

    #[test]
    fn zoom_y_giro_sobre_el_cursor() {
        let mut v = Vista::ajustada((2000.0, 2000.0), (1000.0, 800.0));
        let cursor = (321.0, 123.0);
        let antes = v.pantalla_a_doc(cursor);
        v.zoom_en(2.5, cursor);
        // Sin giro la vista se alinea a píxeles enteros: el punto se queda
        // bajo el cursor con menos de medio píxel de pantalla de diferencia.
        let s = v.doc_a_pantalla(antes);
        assert!((s.0 - cursor.0).abs() <= 0.5 + 1e-9 && (s.1 - cursor.1).abs() <= 0.5 + 1e-9);
        let antes = v.pantalla_a_doc(cursor);
        v.rotar_en(0.4, cursor);
        assert!(cerca(v.pantalla_a_doc(cursor), antes));
        v.espejo = true;
        let p = v.pantalla_a_doc((500.0, 400.0));
        assert!(cerca(v.doc_a_pantalla(p), (500.0, 400.0)));
    }

    #[test]
    fn desplazar_mueve_el_contenido() {
        let mut v = Vista::ajustada((2000.0, 2000.0), (1000.0, 800.0));
        v.rotacion = 1.0;
        let p = (700.0, 900.0);
        let s0 = v.doc_a_pantalla(p);
        v.desplazar((15.0, -40.0));
        let s1 = v.doc_a_pantalla(p);
        assert!(cerca((s1.0 - s0.0, s1.1 - s0.1), (15.0, -40.0)));
    }
}
