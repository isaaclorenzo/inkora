//! Trazados de la herramienta Pluma: curvas de Bézier cúbicas, como los de
//! Photoshop. Cada nodo tiene su punto y dos manecillas (entrada y salida);
//! si coinciden con el punto, el nodo es una esquina.

use crate::{IRect, Mask};

pub type Punto = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nodo {
    pub p: Punto,
    /// Manecilla que controla la curva que llega al nodo.
    pub entrada: Punto,
    /// Manecilla que controla la curva que sale del nodo.
    pub salida: Punto,
}

impl Nodo {
    pub fn esquina(p: Punto) -> Self {
        Self {
            p,
            entrada: p,
            salida: p,
        }
    }

    /// Nodo suave: la entrada es simétrica a la salida.
    pub fn suave(p: Punto, salida: Punto) -> Self {
        Self {
            p,
            entrada: (2.0 * p.0 - salida.0, 2.0 * p.1 - salida.1),
            salida,
        }
    }

    pub fn es_esquina(&self) -> bool {
        self.entrada == self.p && self.salida == self.p
    }

    pub fn desplazar(&mut self, dx: f32, dy: f32) {
        for q in [&mut self.p, &mut self.entrada, &mut self.salida] {
            q.0 += dx;
            q.1 += dy;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Trazado {
    pub nombre: String,
    pub nodos: Vec<Nodo>,
    pub cerrado: bool,
}

/// Punto de una curva de Bézier cúbica.
pub fn bezier(p0: Punto, c1: Punto, c2: Punto, p3: Punto, t: f32) -> Punto {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * p0.0 + b * c1.0 + c * c2.0 + d * p3.0,
        a * p0.1 + b * c1.1 + c * c2.1 + d * p3.1,
    )
}

fn dist(a: Punto, b: Punto) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

impl Trazado {
    pub fn nuevo(nombre: impl Into<String>) -> Self {
        Self {
            nombre: nombre.into(),
            ..Self::default()
        }
    }

    /// Tramos como (inicio, control 1, control 2, fin).
    pub fn tramos(&self) -> Vec<[Punto; 4]> {
        let n = self.nodos.len();
        if n < 2 {
            return Vec::new();
        }
        let ultimo = if self.cerrado { n } else { n - 1 };
        (0..ultimo)
            .map(|i| {
                let a = &self.nodos[i];
                let b = &self.nodos[(i + 1) % n];
                [a.p, a.salida, b.entrada, b.p]
            })
            .collect()
    }

    /// El trazado como polilínea, con tramos rectos de `paso` píxeles como
    /// mucho. Si está cerrado, el último punto no repite el primero.
    pub fn puntos(&self, paso: f32) -> Vec<Punto> {
        let mut v = Vec::new();
        if let Some(n) = self.nodos.first() {
            v.push(n.p);
        }
        for [p0, c1, c2, p3] in self.tramos() {
            // El polígono de control acota el largo de la curva.
            let largo = dist(p0, c1) + dist(c1, c2) + dist(c2, p3);
            let n = (largo / paso.max(0.1)).ceil().clamp(1.0, 4096.0) as usize;
            for k in 1..=n {
                v.push(bezier(p0, c1, c2, p3, k as f32 / n as f32));
            }
        }
        if self.cerrado && v.len() > 1 {
            v.pop();
        }
        v
    }

    /// Largo aproximado del trazado.
    pub fn largo(&self) -> f32 {
        let p = self.puntos(1.0);
        let mut l: f32 = p.windows(2).map(|w| dist(w[0], w[1])).sum();
        if self.cerrado && p.len() > 2 {
            l += dist(p[p.len() - 1], p[0]);
        }
        l
    }

    /// Selección con la forma del trazado (se cierra aunque esté abierto).
    pub fn mascara(&self, clip: IRect) -> Mask {
        let p = self.puntos(0.5);
        if p.len() < 3 {
            return Mask::new();
        }
        Mask::polygon(&p, clip)
    }

    /// Nodo cuyo punto está a menos de `r` de `p`.
    pub fn nodo_en(&self, p: Punto, r: f32) -> Option<usize> {
        self.nodos
            .iter()
            .enumerate()
            .filter(|(_, n)| dist(n.p, p) <= r)
            .min_by(|a, b| dist(a.1.p, p).total_cmp(&dist(b.1.p, p)))
            .map(|(i, _)| i)
    }

    /// Manecilla (nodo, `true` = salida) a menos de `r` de `p`.
    pub fn manecilla_en(&self, p: Punto, r: f32) -> Option<(usize, bool)> {
        for (i, n) in self.nodos.iter().enumerate() {
            if n.salida != n.p && dist(n.salida, p) <= r {
                return Some((i, true));
            }
            if n.entrada != n.p && dist(n.entrada, p) <= r {
                return Some((i, false));
            }
        }
        None
    }

    pub fn desplazar(&mut self, dx: f32, dy: f32) {
        for n in &mut self.nodos {
            n.desplazar(dx, dy);
        }
    }

    pub fn limites(&self) -> Option<IRect> {
        let p = self.puntos(2.0);
        if p.is_empty() {
            return None;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in p {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        Some(IRect::new(
            x0.floor() as i32,
            y0.floor() as i32,
            x1.ceil() as i32 + 1,
            y1.ceil() as i32 + 1,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn una_recta_va_de_punta_a_punta() {
        let mut t = Trazado::nuevo("t");
        t.nodos.push(Nodo::esquina((0.0, 0.0)));
        t.nodos.push(Nodo::esquina((100.0, 0.0)));
        let p = t.puntos(4.0);
        assert_eq!(p[0], (0.0, 0.0));
        assert_eq!(*p.last().unwrap(), (100.0, 0.0));
        assert!((t.largo() - 100.0).abs() < 0.01);
    }

    #[test]
    fn un_cuadrado_cerrado_selecciona_su_interior() {
        let mut t = Trazado::nuevo("t");
        for p in [(10.0, 10.0), (50.0, 10.0), (50.0, 50.0), (10.0, 50.0)] {
            t.nodos.push(Nodo::esquina(p));
        }
        t.cerrado = true;
        let m = t.mascara(IRect::new(0, 0, 100, 100));
        assert_eq!(m.get(30, 30), 255);
        assert_eq!(m.get(5, 5), 0);
        assert!((t.largo() - 160.0).abs() < 0.01);
    }

    #[test]
    fn un_nodo_suave_hace_curva() {
        let mut t = Trazado::nuevo("t");
        t.nodos.push(Nodo::suave((0.0, 0.0), (0.0, -50.0)));
        t.nodos.push(Nodo::suave((100.0, 0.0), (100.0, 50.0)));
        let p = t.puntos(2.0);
        let medio = p[p.len() / 2];
        // La curva se separa de la recta.
        assert!(medio.1.abs() < 1.0 || p.iter().any(|q| q.1 < -10.0));
        assert!(t.largo() > 110.0);
        assert_eq!(t.nodo_en((99.0, 1.0), 3.0), Some(1));
        assert_eq!(t.manecilla_en((0.0, -50.0), 3.0), Some((0, true)));
    }
}
