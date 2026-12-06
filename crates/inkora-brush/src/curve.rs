//! Curva de presión: interpolación cúbica monótona (Fritsch–Carlson) entre
//! puntos de control, tabulada en 1024 valores.

#[derive(Clone, Debug, PartialEq)]
pub struct PressureCurve {
    points: Vec<(f32, f32)>,
    lut: Vec<f32>,
}

const N: usize = 1024;

impl Default for PressureCurve {
    fn default() -> Self {
        Self::linear()
    }
}

impl PressureCurve {
    pub fn linear() -> Self {
        Self::new(vec![(0.0, 0.0), (1.0, 1.0)])
    }

    /// Puntos (entrada, salida) en 0..=1. Se ordenan y se fijan los extremos x=0 y x=1.
    pub fn new(mut points: Vec<(f32, f32)>) -> Self {
        for p in &mut points {
            p.0 = p.0.clamp(0.0, 1.0);
            p.1 = p.1.clamp(0.0, 1.0);
        }
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        points.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-4);
        if points.first().is_none_or(|p| p.0 > 0.0) {
            points.insert(0, (0.0, 0.0));
        }
        if points.last().is_none_or(|p| p.0 < 1.0) {
            points.push((1.0, 1.0));
        }
        let lut = tabular(&points);
        Self { points, lut }
    }

    pub fn points(&self) -> &[(f32, f32)] {
        &self.points
    }

    #[inline]
    pub fn eval(&self, x: f32) -> f32 {
        let f = x.clamp(0.0, 1.0) * (N - 1) as f32;
        let i = (f as usize).min(N - 2);
        let t = f - i as f32;
        self.lut[i] + (self.lut[i + 1] - self.lut[i]) * t
    }
}

fn tabular(p: &[(f32, f32)]) -> Vec<f32> {
    let n = p.len();
    // Pendientes de cada tramo y tangentes monótonas.
    let d: Vec<f32> = (0..n - 1)
        .map(|i| (p[i + 1].1 - p[i].1) / (p[i + 1].0 - p[i].0).max(1e-6))
        .collect();
    let mut m = vec![0.0f32; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 {
        m[i] = if d[i - 1] * d[i] <= 0.0 {
            0.0
        } else {
            (d[i - 1] + d[i]) / 2.0
        };
    }
    for i in 0..n - 1 {
        if d[i].abs() < 1e-9 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
        } else {
            let a = m[i] / d[i];
            let b = m[i + 1] / d[i];
            let s = a * a + b * b;
            if s > 9.0 {
                let t = 3.0 / s.sqrt();
                m[i] = t * a * d[i];
                m[i + 1] = t * b * d[i];
            }
        }
    }
    (0..N)
        .map(|k| {
            let x = k as f32 / (N - 1) as f32;
            let i = p.windows(2).position(|w| x <= w[1].0).unwrap_or(n - 2);
            let (x0, y0) = p[i];
            let (x1, y1) = p[i + 1];
            let h = (x1 - x0).max(1e-6);
            let t = ((x - x0) / h).clamp(0.0, 1.0);
            let t2 = t * t;
            let t3 = t2 * t;
            let y = (2.0 * t3 - 3.0 * t2 + 1.0) * y0
                + (t3 - 2.0 * t2 + t) * h * m[i]
                + (-2.0 * t3 + 3.0 * t2) * y1
                + (t3 - t2) * h * m[i + 1];
            y.clamp(0.0, 1.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lineal_y_monotona() {
        let c = PressureCurve::linear();
        for i in 0..=20 {
            let x = i as f32 / 20.0;
            assert!((c.eval(x) - x).abs() < 1e-3);
        }
        let c = PressureCurve::new(vec![(0.0, 0.0), (0.3, 0.6), (0.7, 0.8), (1.0, 1.0)]);
        let mut prev = -1.0;
        for i in 0..=200 {
            let y = c.eval(i as f32 / 200.0);
            assert!(y >= prev - 1e-6, "no monótona en {i}");
            prev = y;
        }
        assert!((c.eval(0.3) - 0.6).abs() < 2e-3);
    }
}
