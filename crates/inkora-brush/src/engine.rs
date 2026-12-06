//! De muestras del lápiz a estampaciones (dabs).

use crate::curve::PressureCurve;
use crate::settings::BrushSettings;

/// Muestra de entrada en coordenadas del documento.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputPoint {
    pub x: f32,
    pub y: f32,
    /// Presión ya en 0..=1, sin curva aplicada.
    pub pressure: f32,
}

/// Una estampación del pincel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dab {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// Opacidad máxima que puede alcanzar el trazo bajo esta estampación.
    pub opacity: f32,
    pub flow: f32,
}

#[derive(Clone, Copy, Debug)]
struct P {
    x: f32,
    y: f32,
    p: f32,
}

pub struct StrokeEngine {
    pub settings: BrushSettings,
    curve: PressureCurve,
    /// Posición suavizada actual.
    smooth: Option<P>,
    last_raw: Option<P>,
    /// Últimos puntos de control de la curva Catmull-Rom.
    ctrl: Vec<P>,
    /// Distancia que falta para la siguiente estampación.
    to_next: f32,
    dabs: usize,
}

impl StrokeEngine {
    pub fn new(settings: BrushSettings, curve: PressureCurve) -> Self {
        Self {
            settings,
            curve,
            smooth: None,
            last_raw: None,
            ctrl: Vec::with_capacity(4),
            to_next: 0.0,
            dabs: 0,
        }
    }

    /// Número de estampaciones emitidas en este trazo.
    pub fn dab_count(&self) -> usize {
        self.dabs
    }

    pub fn begin(&mut self, ip: InputPoint, out: &mut Vec<Dab>) {
        let p = P {
            x: ip.x,
            y: ip.y,
            p: ip.pressure,
        };
        self.smooth = Some(p);
        self.last_raw = Some(p);
        self.ctrl.clear();
        self.ctrl.push(p);
        self.ctrl.push(p);
        self.dabs = 0;
        // La primera estampación cae justo donde toca el lápiz.
        self.emit(p, out);
        self.to_next = self.spacing(p.p);
    }

    pub fn add(&mut self, ip: InputPoint, out: &mut Vec<Dab>) {
        let raw = P {
            x: ip.x,
            y: ip.y,
            p: ip.pressure,
        };
        self.last_raw = Some(raw);
        let p = self.smoothed(raw);
        self.push_ctrl(p, out);
    }

    /// Termina el trazo: alcanza la posición real del lápiz y vacía la curva.
    pub fn end(&mut self, out: &mut Vec<Dab>) {
        if let (Some(s), Some(r)) = (self.smooth, self.last_raw) {
            // Recupera el retraso del suavizado en pocos pasos.
            let pasos = 4;
            for k in 1..=pasos {
                let t = k as f32 / pasos as f32;
                let p = P {
                    x: s.x + (r.x - s.x) * t,
                    y: s.y + (r.y - s.y) * t,
                    p: s.p + (r.p - s.p) * t,
                };
                self.push_ctrl(p, out);
            }
        }
        if let Some(&last) = self.ctrl.last() {
            self.push_ctrl(last, out);
            self.push_ctrl(last, out);
        }
        self.smooth = None;
        self.last_raw = None;
        self.ctrl.clear();
    }

    fn smoothed(&mut self, raw: P) -> P {
        let k = 1.0 - 0.94 * self.settings.smoothing.clamp(0.0, 1.0);
        let s = self.smooth.unwrap_or(raw);
        let n = P {
            x: s.x + (raw.x - s.x) * k,
            y: s.y + (raw.y - s.y) * k,
            p: s.p + (raw.p - s.p) * k.max(0.5),
        };
        self.smooth = Some(n);
        n
    }

    fn push_ctrl(&mut self, p: P, out: &mut Vec<Dab>) {
        self.ctrl.push(p);
        if self.ctrl.len() >= 4 {
            let n = self.ctrl.len();
            let (p0, p1, p2, p3) = (
                self.ctrl[n - 4],
                self.ctrl[n - 3],
                self.ctrl[n - 2],
                self.ctrl[n - 1],
            );
            self.segment(p0, p1, p2, p3, out);
            self.ctrl.remove(0);
        }
    }

    /// Tramo p1→p2 de una Catmull-Rom centrípeta, subdividido en rectas cortas.
    fn segment(&mut self, p0: P, p1: P, p2: P, p3: P, out: &mut Vec<Dab>) {
        let cuerda = ((p2.x - p1.x).powi(2) + (p2.y - p1.y).powi(2)).sqrt();
        if cuerda < 1e-4 {
            return;
        }
        let pasos = (cuerda / 2.0).ceil().clamp(1.0, 256.0) as usize;
        let mut prev = p1;
        for k in 1..=pasos {
            let t = k as f32 / pasos as f32;
            let (x, y) = catmull_rom(p0, p1, p2, p3, t);
            let cur = P {
                x,
                y,
                p: p1.p + (p2.p - p1.p) * t,
            };
            self.walk(prev, cur, out);
            prev = cur;
        }
    }

    /// Recorre una recta colocando estampaciones a la distancia que toca.
    fn walk(&mut self, a: P, b: P, out: &mut Vec<Dab>) {
        let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
        if len <= 0.0 {
            return;
        }
        let mut pos = 0.0;
        loop {
            let resto = len - pos;
            if self.to_next > resto {
                self.to_next -= resto;
                return;
            }
            pos += self.to_next;
            let t = pos / len;
            let p = P {
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
                p: a.p + (b.p - a.p) * t,
            };
            self.emit(p, out);
            self.to_next = self.spacing(p.p);
        }
    }

    fn diameter(&self, raw_pressure: f32) -> f32 {
        let s = &self.settings;
        let pr = self.curve.eval(raw_pressure);
        let f = if s.size_pressure {
            s.min_size + (1.0 - s.min_size) * pr
        } else {
            1.0
        };
        (s.size * f).max(BrushSettings::SIZE_MIN)
    }

    fn spacing(&self, raw_pressure: f32) -> f32 {
        (self.settings.spacing * self.diameter(raw_pressure)).max(0.35)
    }

    fn emit(&mut self, p: P, out: &mut Vec<Dab>) {
        let s = &self.settings;
        let pr = self.curve.eval(p.p);
        let opacity = s.opacity * if s.opacity_pressure { pr } else { 1.0 };
        let flow = s.flow * if s.flow_pressure { pr } else { 1.0 };
        if opacity <= 0.0 || flow <= 0.0 {
            return;
        }
        out.push(Dab {
            x: p.x,
            y: p.y,
            radius: self.diameter(p.p) * 0.5,
            opacity,
            flow,
        });
        self.dabs += 1;
    }
}

/// Catmull-Rom centrípeta (α = 0.5): no forma bucles ni picos en curvas cerradas.
fn catmull_rom(p0: P, p1: P, p2: P, p3: P, t: f32) -> (f32, f32) {
    fn tj(ti: f32, a: P, b: P) -> f32 {
        let d = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
        ti + d.sqrt().max(1e-4)
    }
    let t0 = 0.0;
    let t1 = tj(t0, p0, p1);
    let t2 = tj(t1, p1, p2);
    let t3 = tj(t2, p2, p3);
    let t = t1 + (t2 - t1) * t;
    let lerp = |a: (f32, f32), b: (f32, f32), ta: f32, tb: f32| {
        let w = (t - ta) / (tb - ta);
        (a.0 + (b.0 - a.0) * w, a.1 + (b.1 - a.1) * w)
    };
    let (q0, q1, q2, q3) = ((p0.x, p0.y), (p1.x, p1.y), (p2.x, p2.y), (p3.x, p3.y));
    let a1 = lerp(q0, q1, t0, t1);
    let a2 = lerp(q1, q2, t1, t2);
    let a3 = lerp(q2, q3, t2, t3);
    let b1 = lerp(a1, a2, t0, t2);
    let b2 = lerp(a2, a3, t1, t3);
    lerp(b1, b2, t1, t2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trazo(settings: BrushSettings, pts: &[(f32, f32, f32)]) -> Vec<Dab> {
        let mut e = StrokeEngine::new(settings, PressureCurve::linear());
        let mut out = Vec::new();
        let ip = |p: &(f32, f32, f32)| InputPoint {
            x: p.0,
            y: p.1,
            pressure: p.2,
        };
        e.begin(ip(&pts[0]), &mut out);
        for p in &pts[1..] {
            e.add(ip(p), &mut out);
        }
        e.end(&mut out);
        out
    }

    #[test]
    fn espaciado_uniforme_en_recta() {
        let mut s = BrushSettings::pincel();
        s.size = 20.0;
        s.size_pressure = false;
        s.spacing = 0.25;
        s.smoothing = 0.0;
        let pts: Vec<_> = (0..=10).map(|i| (i as f32 * 10.0, 50.0, 1.0)).collect();
        let dabs = trazo(s, &pts);
        // 100 px con separación de 5 px: 21 estampaciones (incluida la inicial).
        assert!((20..=22).contains(&dabs.len()), "{}", dabs.len());
        for w in dabs.windows(2) {
            let d = w[1].x - w[0].x;
            assert!((d - 5.0).abs() < 0.05, "separación {d}");
            assert!((w[1].y - 50.0).abs() < 1e-3);
        }
        assert!((dabs.last().unwrap().x - 100.0).abs() < 5.0);
    }

    #[test]
    fn presion_controla_el_tamano() {
        let mut s = BrushSettings::pincel();
        s.size = 40.0;
        s.min_size = 0.0;
        s.smoothing = 0.0;
        let pts: Vec<_> = (0..=20)
            .map(|i| (i as f32 * 10.0, 0.0, i as f32 / 20.0))
            .collect();
        let dabs = trazo(s, &pts);
        let primero = dabs.iter().find(|d| d.x > 20.0).unwrap();
        let ultimo = dabs.last().unwrap();
        assert!(ultimo.radius > primero.radius * 3.0);
        assert!(ultimo.radius <= 20.0 + 1e-3);
    }

    #[test]
    fn determinista() {
        let pts: Vec<_> = (0..50)
            .map(|i| {
                (
                    (i as f32 * 0.37).sin() * 80.0 + i as f32 * 4.0,
                    (i as f32 * 0.21).cos() * 60.0,
                    0.5 + 0.4 * (i as f32 * 0.1).sin(),
                )
            })
            .collect();
        assert_eq!(
            trazo(BrushSettings::pincel(), &pts),
            trazo(BrushSettings::pincel(), &pts)
        );
    }
}
