//! De muestras del lápiz a estampaciones (dabs).

use crate::curve::PressureCurve;
use std::collections::VecDeque;

use crate::settings::{BrushSettings, ModoAngulo, ModoEstabilizador};

/// Muestra de entrada en coordenadas del documento.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputPoint {
    pub x: f32,
    pub y: f32,
    /// Presión ya en 0..=1, sin curva aplicada.
    pub pressure: f32,
    /// Inclinación en grados (−90..=90).
    pub tilt_x: f32,
    pub tilt_y: f32,
    /// Giro del lápiz en grados.
    pub rotation: f32,
    /// Segundos (cualquier origen), para la velocidad.
    pub time: f64,
}

impl InputPoint {
    pub fn new(x: f32, y: f32, pressure: f32) -> Self {
        Self {
            x,
            y,
            pressure,
            tilt_x: 0.0,
            tilt_y: 0.0,
            rotation: 0.0,
            time: 0.0,
        }
    }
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
    /// Radianes.
    pub angle: f32,
    /// Proporción de la punta (1 = circular).
    pub roundness: f32,
    /// Dureza de la punta redonda.
    pub hardness: f32,
    /// Cuadro de una punta con varias imágenes.
    pub frame: u32,
    /// Variación de tono (grados), saturación y valor (−1..=1).
    pub hsv: [f32; 3],
}

impl Dab {
    /// Estampación redonda sencilla (pruebas y herramientas internas).
    pub fn redonda(x: f32, y: f32, radius: f32, opacity: f32, flow: f32) -> Self {
        Self {
            x,
            y,
            radius,
            opacity,
            flow,
            angle: 0.0,
            roundness: 1.0,
            hardness: 1.0,
            frame: 0,
            hsv: [0.0; 3],
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct P {
    x: f32,
    y: f32,
    p: f32,
    tx: f32,
    ty: f32,
    rot: f32,
}

impl P {
    fn lerp(a: P, b: P, t: f32) -> P {
        P {
            x: a.x + (b.x - a.x) * t,
            y: a.y + (b.y - a.y) * t,
            p: a.p + (b.p - a.p) * t,
            tx: a.tx + (b.tx - a.tx) * t,
            ty: a.ty + (b.ty - a.ty) * t,
            rot: a.rot + (b.rot - a.rot) * t,
        }
    }
}

/// Generador aleatorio pequeño y determinista (xorshift).
#[derive(Clone, Debug)]
pub struct Azar(u64);

impl Azar {
    pub fn new(semilla: u64) -> Self {
        Self(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// 0..1
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    /// −1..1
    pub fn s(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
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
    azar: Azar,
    /// Posición de la última estampación (para el ángulo por dirección).
    ultimo: Option<(f32, f32)>,
    direccion: f32,
    /// Distancia recorrida en el trazo.
    recorrido: f32,
    /// Velocidad suavizada en píxeles por segundo.
    velocidad: f32,
    ultimo_tiempo: Option<(f64, f32, f32)>,
    /// Número de cuadros de la punta (para elegirlos al azar).
    pub cuadros: u32,
    /// Zoom de la vista: el radio de la cuerda se mide en la pantalla.
    pub zoom: f32,
    /// Longitud total del trazo, cuando se conoce (salida afilada).
    pub longitud_total: Option<f32>,
    /// Últimas muestras sin suavizar (estabilizador por promedio).
    ventana: VecDeque<P>,
    /// Semilla del ruido del borde irregular.
    semilla_ruido: u32,
    /// Primera estampación de un pincel que sigue la dirección: espera a
    /// saber hacia dónde va el trazo (si no, sale atravesada).
    pendiente: Option<P>,
}

/// Ruido de valor en una dimensión (−1..1), suave y repetible.
fn ruido1(x: f32, semilla: u32) -> f32 {
    fn h(i: i32, s: u32) -> f32 {
        let mut v = (i as u32).wrapping_mul(0x9E37_79B1) ^ s.wrapping_mul(0x85EB_CA6B);
        v ^= v >> 15;
        v = v.wrapping_mul(0x2C1B_3C6D);
        v ^= v >> 12;
        v = v.wrapping_mul(0x297A_2D39);
        v ^= v >> 15;
        (v >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
    let i = x.floor();
    let f = x - i;
    let t = f * f * (3.0 - 2.0 * f);
    let a = h(i as i32, semilla);
    let b = h(i as i32 + 1, semilla);
    a + (b - a) * t
}

impl StrokeEngine {
    pub fn new(settings: BrushSettings, curve: PressureCurve) -> Self {
        Self::con_semilla(settings, curve, 0x1234_5678)
    }

    pub fn con_semilla(settings: BrushSettings, curve: PressureCurve, semilla: u64) -> Self {
        Self {
            settings,
            curve,
            smooth: None,
            last_raw: None,
            ctrl: Vec::with_capacity(4),
            to_next: 0.0,
            dabs: 0,
            azar: Azar::new(semilla),
            ultimo: None,
            direccion: 0.0,
            recorrido: 0.0,
            velocidad: 0.0,
            ultimo_tiempo: None,
            cuadros: 1,
            zoom: 1.0,
            longitud_total: None,
            ventana: VecDeque::new(),
            semilla_ruido: (semilla ^ (semilla >> 32)) as u32,
            pendiente: None,
        }
    }

    /// Distancia recorrida hasta ahora por el trazo.
    pub fn recorrido(&self) -> f32 {
        self.recorrido
    }

    /// Número de estampaciones emitidas en este trazo.
    pub fn dab_count(&self) -> usize {
        self.dabs
    }

    fn p_de(ip: InputPoint) -> P {
        P {
            x: ip.x,
            y: ip.y,
            p: ip.pressure,
            tx: ip.tilt_x,
            ty: ip.tilt_y,
            rot: ip.rotation,
        }
    }

    pub fn begin(&mut self, ip: InputPoint, out: &mut Vec<Dab>) {
        let p = Self::p_de(ip);
        self.smooth = Some(p);
        self.last_raw = Some(p);
        self.ctrl.clear();
        self.ctrl.push(p);
        self.ctrl.push(p);
        self.dabs = 0;
        self.ultimo = None;
        self.recorrido = 0.0;
        self.velocidad = 0.0;
        self.ultimo_tiempo = Some((ip.time, ip.x, ip.y));
        self.ventana.clear();
        self.ventana.push_back(p);
        self.pendiente = None;
        // La primera estampación cae justo donde toca el lápiz.
        self.emit(p, out);
        self.to_next = self.spacing(p.p);
    }

    pub fn add(&mut self, ip: InputPoint, out: &mut Vec<Dab>) {
        self.medir_velocidad(&ip);
        let raw = Self::p_de(ip);
        self.last_raw = Some(raw);
        let p = self.smoothed(raw);
        self.push_ctrl(p, out);
    }

    fn medir_velocidad(&mut self, ip: &InputPoint) {
        if let Some((t0, x0, y0)) = self.ultimo_tiempo {
            let dt = (ip.time - t0) as f32;
            if dt > 1e-4 {
                let d = ((ip.x - x0).powi(2) + (ip.y - y0).powi(2)).sqrt();
                let v = d / dt;
                self.velocidad += (v - self.velocidad) * 0.3;
                self.ultimo_tiempo = Some((ip.time, ip.x, ip.y));
            }
        }
    }

    /// Termina el trazo: alcanza la posición real del lápiz y vacía la curva.
    pub fn end(&mut self, out: &mut Vec<Dab>) {
        if let (Some(s), Some(r)) = (self.smooth, self.last_raw) {
            // Recupera el retraso del suavizado en pasos cortos, para que la
            // curva no haga un quiebro al final.
            let d = ((r.x - s.x).powi(2) + (r.y - s.y).powi(2)).sqrt();
            let pasos = ((d / 3.0).ceil() as usize).clamp(4, 48);
            for k in 1..=pasos {
                let t = k as f32 / pasos as f32;
                self.push_ctrl(P::lerp(s, r, t), out);
            }
        }
        if let Some(&last) = self.ctrl.last() {
            self.push_ctrl(last, out);
            self.push_ctrl(last, out);
        }
        // Un toque sin moverse: la estampación pendiente sale con el ángulo base.
        if let Some(p0) = self.pendiente.take() {
            self.estampar(p0, out);
        }
        self.smooth = None;
        self.last_raw = None;
        self.ctrl.clear();
    }

    /// Fuerza efectiva de la estabilización (0..=1).
    fn fuerza(&self) -> f32 {
        let mut s = self.settings.smoothing.clamp(0.0, 1.0);
        if self.settings.estab_velocidad {
            // A 3000 px/s queda una cuarta parte.
            let v = (self.velocidad / 3000.0).clamp(0.0, 1.0);
            s *= 1.0 - 0.75 * v;
        }
        s
    }

    fn smoothed(&mut self, raw: P) -> P {
        let s = self.fuerza();
        let prev = self.smooth.unwrap_or(raw);
        let n = match self.settings.estabilizador {
            ModoEstabilizador::Suavizado => {
                // Con mucho suavizado el trazo va bastante por detrás del
                // lápiz, como el estabilizador de Clip Studio.
                let k = 1.0 - 0.97 * s.powf(0.7);
                let mut n = P::lerp(prev, raw, k);
                n.p = prev.p + (raw.p - prev.p) * k.max(0.5);
                n
            }
            ModoEstabilizador::Cuerda => {
                // Radio en píxeles de pantalla: hasta 90 px con fuerza 1.
                let r = s.powf(1.2) * 90.0 / self.zoom.max(0.05);
                let d = ((raw.x - prev.x).powi(2) + (raw.y - prev.y).powi(2)).sqrt();
                let mut n = prev;
                if d > r && d > 0.0 {
                    let t = (d - r) / d;
                    n.x = prev.x + (raw.x - prev.x) * t;
                    n.y = prev.y + (raw.y - prev.y) * t;
                }
                n.p = prev.p + (raw.p - prev.p) * 0.5;
                n.tx = raw.tx;
                n.ty = raw.ty;
                n.rot = raw.rot;
                n
            }
            ModoEstabilizador::Promedio => {
                let largo = 2 + (s * 48.0) as usize;
                self.ventana.push_back(raw);
                while self.ventana.len() > largo {
                    self.ventana.pop_front();
                }
                // Pesos en campana: las muestras recientes pesan más.
                let n = self.ventana.len();
                let sigma = (largo as f32 * 0.45).max(1.0);
                let (mut sx, mut sy, mut sp, mut sw) = (0.0, 0.0, 0.0, 0.0);
                for (i, q) in self.ventana.iter().enumerate() {
                    let edad = (n - 1 - i) as f32 / sigma;
                    let w = (-edad * edad).exp();
                    sx += q.x * w;
                    sy += q.y * w;
                    sp += q.p * w;
                    sw += w;
                }
                P {
                    x: sx / sw,
                    y: sy / sw,
                    p: sp / sw,
                    ..raw
                }
            }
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
            let mut cur = P::lerp(p1, p2, t);
            cur.x = x;
            cur.y = y;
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
                self.recorrido += resto;
                return;
            }
            pos += self.to_next;
            self.recorrido += self.to_next;
            let p = P::lerp(a, b, pos / len);
            self.emit(p, out);
            self.to_next = self.spacing(p.p);
        }
    }

    /// Factor de tamaño por presión, velocidad y entrada afilada.
    fn factor_tamano(&self, raw_pressure: f32) -> f32 {
        let s = &self.settings;
        let pr = self.curve.eval(raw_pressure);
        let mut f = if s.size_pressure {
            s.min_size + (1.0 - s.min_size) * pr
        } else {
            1.0
        };
        if s.velocidad_tamano != 0.0 {
            let v = (self.velocidad / 2500.0).clamp(0.0, 1.0);
            f *= (1.0 - s.velocidad_tamano.clamp(-1.0, 1.0) * v * 0.8).max(0.05);
        }
        let mut entrada = s.entrada;
        if let Some(total) = self.longitud_total {
            // En trazos cortos la entrada y la salida se reparten el largo.
            if s.salida > 0.0 {
                let salida = s.salida.min(total * 0.5);
                let resto = (total - self.recorrido).max(0.0);
                let t = (resto / salida.max(1e-3)).clamp(0.0, 1.0);
                f *= 0.08 + 0.92 * t * t * (3.0 - 2.0 * t);
            }
            entrada = entrada.min(total * 0.5);
        }
        if entrada > 0.0 {
            let t = (self.recorrido / entrada).clamp(0.0, 1.0);
            f *= 0.15 + 0.85 * t * t * (3.0 - 2.0 * t);
        }
        f
    }

    fn diameter(&self, raw_pressure: f32) -> f32 {
        (self.settings.size * self.factor_tamano(raw_pressure)).max(BrushSettings::SIZE_MIN)
    }

    fn spacing(&self, raw_pressure: f32) -> f32 {
        (self.settings.spacing * self.diameter(raw_pressure)).max(0.35)
    }

    fn emit(&mut self, p: P, out: &mut Vec<Dab>) {
        if self.settings.angulo_modo == ModoAngulo::Direccion {
            let Some((ux, uy)) = self.ultimo else {
                self.pendiente = Some(p);
                self.ultimo = Some((p.x, p.y));
                return;
            };
            let (dx, dy) = (p.x - ux, p.y - uy);
            if dx * dx + dy * dy <= 0.25 {
                if self.pendiente.is_some() {
                    return;
                }
            } else {
                self.direccion = dy.atan2(dx);
                self.ultimo = Some((p.x, p.y));
                if let Some(p0) = self.pendiente.take() {
                    self.estampar(p0, out);
                }
            }
        } else {
            if let Some((ux, uy)) = self.ultimo {
                let (dx, dy) = (p.x - ux, p.y - uy);
                if dx * dx + dy * dy > 0.25 {
                    self.direccion = dy.atan2(dx);
                }
            }
            self.ultimo = Some((p.x, p.y));
        }
        self.estampar(p, out);
    }

    /// Una estampación (o varias, con dispersión) en `p` con la dirección actual.
    fn estampar(&mut self, p: P, out: &mut Vec<Dab>) {
        let s = self.settings.clone();
        let pr = self.curve.eval(p.p);
        let mut opacity = s.opacity * if s.opacity_pressure { pr } else { 1.0 };
        let mut flow = s.flow * if s.flow_pressure { pr } else { 1.0 };
        let mut diametro = self.diameter(p.p);
        if s.agotamiento > 0.0 {
            // La carga dura unas 14 veces el diámetro (más un poco); luego
            // queda un resto que deja el trazo seco y entrecortado.
            let largo = s.size * 14.0 + 100.0;
            let t = (self.recorrido / largo).clamp(0.0, 1.0);
            let gasto = s.agotamiento.clamp(0.0, 1.0) * t * t * (3.0 - 2.0 * t);
            flow *= 1.0 - 0.85 * gasto;
            opacity *= 1.0 - 0.5 * gasto;
            diametro *= 1.0 - 0.25 * gasto;
        }
        if s.rugosidad > 0.0 {
            // Dos octavas de ruido a lo largo del trazo: ondulación amplia
            // y temblor fino del borde.
            let r = s.rugosidad.clamp(0.0, 1.0);
            let paso = (s.size * 0.9).max(2.0);
            let u = self.recorrido / paso;
            let n = ruido1(u, self.semilla_ruido) * 0.7
                + ruido1(u * 4.3 + 17.0, self.semilla_ruido) * 0.3;
            diametro *= (1.0 + n * 0.45 * r).max(0.2);
            flow *= 1.0 - 0.3 * r * (0.5 + 0.5 * ruido1(u * 2.1 + 5.0, self.semilla_ruido));
        }
        if opacity <= 0.0 || flow <= 0.0 {
            return;
        }
        let base_angulo = match s.angulo_modo {
            ModoAngulo::Fijo => 0.0,
            ModoAngulo::Direccion => self.direccion,
            ModoAngulo::Inclinacion => {
                if p.tx.abs() + p.ty.abs() > 0.5 {
                    p.ty.atan2(p.tx)
                } else {
                    0.0
                }
            }
            ModoAngulo::GiroLapiz => p.rot.to_radians(),
            ModoAngulo::Aleatorio => self.azar.f() * std::f32::consts::TAU,
        } + s.angulo.to_radians();
        let hardness = if s.hardness_pressure {
            (s.hardness * (0.3 + 0.7 * pr)).clamp(0.0, 1.0)
        } else {
            s.hardness
        };
        let n = s.cantidad.max(1);
        let dinamicas = s.tiene_dinamicas();
        let color = s.jitter_tono > 0.0 || s.jitter_saturacion > 0.0 || s.jitter_valor > 0.0;
        for _ in 0..n {
            let (mut x, mut y, mut r, mut op, mut ang) =
                (p.x, p.y, diametro * 0.5, opacity, base_angulo);
            if dinamicas {
                if s.jitter_tamano > 0.0 {
                    r *= (1.0 - s.jitter_tamano * self.azar.f()).max(0.05);
                }
                if s.jitter_angulo > 0.0 {
                    ang += self.azar.s() * s.jitter_angulo * std::f32::consts::PI;
                }
                if s.jitter_opacidad > 0.0 {
                    op *= 1.0 - s.jitter_opacidad * self.azar.f();
                }
                if s.dispersion > 0.0 {
                    let a = self.azar.f() * std::f32::consts::TAU;
                    let d = self.azar.f().sqrt() * s.dispersion * diametro;
                    x += a.cos() * d;
                    y += a.sin() * d;
                }
            }
            let hsv = if color {
                [
                    self.azar.s() * s.jitter_tono * 180.0,
                    self.azar.s() * s.jitter_saturacion,
                    self.azar.s() * s.jitter_valor,
                ]
            } else {
                [0.0; 3]
            };
            let frame = if self.cuadros > 1 {
                (self.azar.f() * self.cuadros as f32) as u32 % self.cuadros
            } else {
                0
            };
            out.push(Dab {
                x,
                y,
                radius: r.max(BrushSettings::SIZE_MIN * 0.5),
                opacity: op,
                flow,
                angle: ang,
                roundness: s.redondez.clamp(0.02, 1.0),
                hardness,
                frame,
                hsv,
            });
            self.dabs += 1;
        }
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
        let ip = |p: &(f32, f32, f32)| InputPoint::new(p.0, p.1, p.2);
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
    fn determinista_con_dinamicas() {
        let pts: Vec<_> = (0..50)
            .map(|i| {
                (
                    (i as f32 * 0.37).sin() * 80.0 + i as f32 * 4.0,
                    (i as f32 * 0.21).cos() * 60.0,
                    0.5 + 0.4 * (i as f32 * 0.1).sin(),
                )
            })
            .collect();
        let mut s = BrushSettings::pincel();
        s.dispersion = 1.0;
        s.jitter_tamano = 0.5;
        s.cantidad = 3;
        assert_eq!(trazo(s.clone(), &pts), trazo(s, &pts));
    }

    #[test]
    fn angulo_sigue_la_direccion() {
        let mut s = BrushSettings::pincel();
        s.angulo_modo = ModoAngulo::Direccion;
        s.smoothing = 0.0;
        let pts: Vec<_> = (0..=10).map(|i| (50.0, i as f32 * 10.0, 1.0)).collect();
        let dabs = trazo(s, &pts);
        let d = dabs[dabs.len() / 2];
        assert!(
            (d.angle - std::f32::consts::FRAC_PI_2).abs() < 0.05,
            "{}",
            d.angle
        );
    }

    /// Trazo tembloroso en zigzag alrededor de y = 50.
    fn temblor(modo: ModoEstabilizador, fuerza: f32) -> f32 {
        let mut s = BrushSettings::pincel();
        s.size_pressure = false;
        s.estabilizador = modo;
        s.smoothing = fuerza;
        s.spacing = 0.1;
        let pts: Vec<_> = (0..300)
            .map(|i| (i as f32 * 2.0, if i % 2 == 0 { 54.0 } else { 46.0 }, 1.0))
            .collect();
        let dabs = trazo(s, &pts);
        let medio: Vec<_> = dabs.iter().filter(|d| d.x > 150.0 && d.x < 450.0).collect();
        medio.iter().map(|d| (d.y - 50.0).abs()).sum::<f32>() / medio.len().max(1) as f32
    }

    #[test]
    fn los_tres_estabilizadores_quitan_el_temblor() {
        let sin = temblor(ModoEstabilizador::Suavizado, 0.0);
        assert!(sin > 2.0, "sin estabilizar {sin}");
        for m in [
            ModoEstabilizador::Suavizado,
            ModoEstabilizador::Cuerda,
            ModoEstabilizador::Promedio,
        ] {
            let con = temblor(m, 0.5);
            assert!(con < sin * 0.4, "{m:?}: {con} vs {sin}");
        }
    }

    #[test]
    fn el_trazo_termina_donde_se_suelta_el_lapiz() {
        for m in [
            ModoEstabilizador::Suavizado,
            ModoEstabilizador::Cuerda,
            ModoEstabilizador::Promedio,
        ] {
            let mut s = BrushSettings::pincel();
            s.estabilizador = m;
            s.smoothing = 0.9;
            let pts: Vec<_> = (0..=50).map(|i| (i as f32 * 4.0, 10.0, 1.0)).collect();
            let ult = *trazo(s, &pts).last().unwrap();
            assert!((ult.x - 200.0).abs() < 4.0, "{m:?}: {}", ult.x);
        }
    }
}
