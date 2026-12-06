//! Estabilizador por tiempo, al estilo del de PaintTool SAI (el favorito de
//! muchos mangakas para entintar).
//!
//! La idea que lo hace distinto de un suavizado normal:
//!
//! 1. **Reloj fijo.** La entrada del lápiz se vuelve a muestrear a un ritmo
//!    constante (cada 2 ms), interpolando entre muestras. Así el resultado
//!    no depende de cuántos puntos por segundo mande la tableta o el ratón,
//!    y el suavizado se mide en *tiempo*, no en número de muestras.
//! 2. **Media gaussiana en el tiempo.** Cada punto del trazo es la media de
//!    lo que hizo el lápiz en los últimos milisegundos, con más peso para lo
//!    más reciente. En los trazos lentos (donde se nota el temblor) la ventana
//!    abarca poca distancia y el trazo es preciso; en los rápidos abarca más
//!    y las curvas salen redondas, como un trazo seguro.
//! 3. **El trazo alcanza al lápiz.** Si el lápiz se queda quieto, el reloj
//!    sigue corriendo y la línea termina de llegar hasta él (no se queda
//!    colgando por detrás). Al soltar, termina el recorrido con una curva
//!    suave hasta la punta.
//! 4. **Menos retraso cuanto más rápido.** La ventana se acorta un poco con
//!    la velocidad, para que los trazos decididos no se sientan pesados.
//!
//! La fuerza (0..=1) da la anchura de la ventana: unos 19 ms al 25 % (casi
//! sin retraso apreciable) y 150 ms al 100 %.

use std::collections::VecDeque;

use crate::engine::InputPoint;

/// Separación entre muestras del reloj interno (segundos).
const TIC: f64 = 0.002;
/// Anchura máxima de la ventana (sigma, en segundos) con fuerza 1.
const SIGMA_MAX: f64 = 0.150;
/// Sin muestras del lápiz durante este tiempo se considera que está quieto.
const QUIETO: f64 = 0.025;
/// Distancia mínima entre puntos de salida (píxeles del documento).
const PASO_MIN: f32 = 0.35;

/// Retraso medio aproximado (milisegundos) con una fuerza dada, cuando el
/// lápiz va a velocidad normal. Para mostrarlo junto al control.
pub fn retraso_ms(fuerza: f32) -> f32 {
    let f = fuerza.clamp(0.0, 1.0) as f64;
    (SIGMA_MAX * f.powf(1.5) * (2.0 / std::f64::consts::PI).sqrt() * 1000.0) as f32
}

#[derive(Clone, Copy, Debug)]
struct M {
    x: f64,
    y: f64,
    p: f64,
    tx: f64,
    ty: f64,
    rot: f64,
}

impl M {
    fn de(ip: &InputPoint) -> Self {
        Self {
            x: ip.x as f64,
            y: ip.y as f64,
            p: ip.pressure as f64,
            tx: ip.tilt_x as f64,
            ty: ip.tilt_y as f64,
            rot: ip.rotation as f64,
        }
    }

    fn lerp(a: M, b: M, t: f64) -> M {
        M {
            x: a.x + (b.x - a.x) * t,
            y: a.y + (b.y - a.y) * t,
            p: a.p + (b.p - a.p) * t,
            tx: a.tx + (b.tx - a.tx) * t,
            ty: a.ty + (b.ty - a.ty) * t,
            rot: a.rot + (b.rot - a.rot) * t,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Estabilizador {
    /// Sigma de la ventana en segundos (0 = sin estabilizar).
    sigma: f64,
    /// Zoom de la vista: la velocidad se mide en la pantalla.
    zoom: f64,
    /// Muestras a reloj fijo, la más reciente al final.
    hist: VecDeque<M>,
    /// Hora de la última muestra del reloj.
    reloj: f64,
    /// Última muestra real del lápiz y su hora.
    ultima: Option<(f64, M)>,
    /// Velocidad en la pantalla (px/s), suavizada.
    velocidad: f64,
    /// Posición actual del trazo y último punto entregado.
    salida: Option<M>,
    emitida: Option<M>,
    /// Pesos de la ventana para la sigma en uso (se recalculan al cambiar).
    pesos: Vec<f64>,
    sigma_pesos: f64,
}

impl Estabilizador {
    /// `fuerza` en 0..=1.
    pub fn new(fuerza: f32, zoom: f32) -> Self {
        let f = fuerza.clamp(0.0, 1.0) as f64;
        Self {
            sigma: SIGMA_MAX * f.powf(1.5),
            zoom: (zoom as f64).max(0.01),
            hist: VecDeque::new(),
            reloj: 0.0,
            ultima: None,
            velocidad: 0.0,
            salida: None,
            emitida: None,
            pesos: Vec::new(),
            sigma_pesos: -1.0,
        }
    }

    pub fn activo(&self) -> bool {
        self.sigma > 1e-4
    }

    pub fn fijar_zoom(&mut self, zoom: f32) {
        self.zoom = (zoom as f64).max(0.01);
    }

    /// Ventana que se puede necesitar como mucho (en muestras).
    fn largo_max(&self) -> usize {
        ((self.sigma * 3.0 / TIC).ceil() as usize).max(1) + 1
    }

    pub fn empezar(&mut self, ip: InputPoint, out: &mut Vec<InputPoint>) {
        let m = M::de(&ip);
        self.hist.clear();
        // Como si el lápiz hubiera estado posado ahí: el trazo empieza justo
        // donde toca y arranca con suavidad.
        for _ in 0..self.largo_max() {
            self.hist.push_back(m);
        }
        self.reloj = ip.time;
        self.ultima = Some((ip.time, m));
        self.velocidad = 0.0;
        self.salida = Some(m);
        self.emitida = Some(m);
        out.push(ip);
    }

    /// Una muestra nueva del lápiz.
    pub fn mover(&mut self, ip: InputPoint, out: &mut Vec<InputPoint>) {
        let Some((t0, m0)) = self.ultima else {
            return self.empezar(ip, out);
        };
        let m1 = M::de(&ip);
        if !self.activo() {
            self.ultima = Some((ip.time, m1));
            self.salida = Some(m1);
            self.emitida = Some(m1);
            out.push(ip);
            return;
        }
        // Relojes que no avanzan (o muestras repetidas): un tic por muestra.
        let t1 = if ip.time > t0 { ip.time } else { t0 + TIC };
        let t1 = t1.max(self.reloj + TIC * 0.5);
        let dt = (t1 - t0).max(1e-4);
        let d = ((m1.x - m0.x).powi(2) + (m1.y - m0.y).powi(2)).sqrt();
        let v = d / dt * self.zoom;
        let k = (dt / 0.03).min(1.0);
        self.velocidad += (v.min(20_000.0) - self.velocidad) * k;
        // Un hueco enorme (el lápiz salió y volvió) no se rellena tic a tic.
        let desde = self.reloj.max(t1 - 0.5);
        let mut t = desde + TIC;
        while t <= t1 + 1e-9 {
            let a = ((t - t0) / (t1 - t0).max(1e-9)).clamp(0.0, 1.0);
            self.tic(M::lerp(m0, m1, a), out);
            t += TIC;
        }
        self.reloj = t - TIC;
        self.ultima = Some((t1, m1));
    }

    /// Avance del reloj sin muestras nuevas (cada fotograma): si el lápiz
    /// está quieto, el trazo termina de llegar hasta él. Devuelve si aún le
    /// falta camino (para pedir otro fotograma).
    pub fn esperar(&mut self, ahora: f64, out: &mut Vec<InputPoint>) -> bool {
        let Some((t_ultima, m)) = self.ultima else {
            return false;
        };
        if !self.activo() {
            return false;
        }
        // Relojes distintos (pruebas con horas inventadas) o lápiz en marcha:
        // no se toca nada.
        let hueco = ahora - t_ultima;
        if !(QUIETO..2.0).contains(&hueco) {
            return self.falta() > 0.3;
        }
        self.velocidad *= 0.5;
        let hasta = ahora - 0.004;
        let mut t = self.reloj + TIC;
        let mut n = 0;
        while t <= hasta && n < 1000 {
            self.tic(m, out);
            t += TIC;
            n += 1;
        }
        self.reloj = t - TIC;
        self.falta() > 0.3
    }

    /// Distancia entre el trazo y el lápiz.
    fn falta(&self) -> f64 {
        match (self.salida, self.ultima) {
            (Some(s), Some((_, m))) => ((s.x - m.x).powi(2) + (s.y - m.y).powi(2)).sqrt(),
            _ => 0.0,
        }
    }

    /// Al soltar: el trazo termina su recorrido hasta la punta del lápiz.
    pub fn terminar(&mut self, hasta_el_lapiz: bool, out: &mut Vec<InputPoint>) {
        let Some((_, m)) = self.ultima else {
            return;
        };
        if self.activo() && hasta_el_lapiz {
            self.velocidad = 0.0;
            let mut n = 0;
            while self.falta() > 0.1 && n < 2000 {
                self.tic(m, out);
                n += 1;
            }
        }
        // El último punto siempre sale, aunque esté a menos del paso mínimo.
        if let (Some(s), Some(e)) = (self.salida, self.emitida)
            && ((e.x - s.x).abs() > 1e-3 || (e.y - s.y).abs() > 1e-3)
        {
            self.emitida = Some(s);
            out.push(self.punto(s));
        }
    }

    fn punto(&self, m: M) -> InputPoint {
        InputPoint {
            x: m.x as f32,
            y: m.y as f32,
            pressure: m.p.clamp(0.0, 1.0) as f32,
            tilt_x: m.tx as f32,
            tilt_y: m.ty as f32,
            rotation: m.rot as f32,
            time: self.reloj,
        }
    }

    fn preparar_pesos(&mut self, sigma: f64) {
        if (sigma - self.sigma_pesos).abs() < TIC * 0.05 {
            return;
        }
        self.sigma_pesos = sigma;
        let n = ((sigma * 3.0 / TIC).ceil() as usize).max(1) + 1;
        self.pesos.clear();
        for i in 0..n {
            let edad = i as f64 * TIC / sigma;
            self.pesos.push((-0.5 * edad * edad).exp());
        }
    }

    /// Una muestra del reloj.
    fn tic(&mut self, m: M, out: &mut Vec<InputPoint>) {
        self.hist.push_back(m);
        let largo = self.largo_max();
        while self.hist.len() > largo {
            self.hist.pop_front();
        }
        let s = if self.activo() {
            // Hasta un 40 % menos de retraso en trazos muy rápidos.
            let v = self.velocidad / 2500.0;
            let sigma = self.sigma * (0.6 + 0.4 / (1.0 + v * v));
            // La sigma se redondea a medio tic para no rehacer los pesos
            // en cada muestra.
            let sigma = ((sigma / (TIC * 0.5)).round() * TIC * 0.5).max(TIC * 0.5);
            self.preparar_pesos(sigma);
            // La presión, con media ventana: responde antes y sigue al trazo.
            let mut acc = M {
                x: 0.0,
                y: 0.0,
                p: 0.0,
                tx: 0.0,
                ty: 0.0,
                rot: 0.0,
            };
            let (mut w_total, mut wp_total) = (0.0, 0.0);
            for (i, q) in self.hist.iter().rev().enumerate() {
                let Some(&w) = self.pesos.get(i) else {
                    break;
                };
                let wp = self.pesos.get(i * 2).copied().unwrap_or(0.0);
                acc.x += q.x * w;
                acc.y += q.y * w;
                acc.tx += q.tx * w;
                acc.ty += q.ty * w;
                acc.rot += q.rot * w;
                acc.p += q.p * wp;
                w_total += w;
                wp_total += wp;
            }
            M {
                x: acc.x / w_total,
                y: acc.y / w_total,
                p: acc.p / wp_total.max(1e-9),
                tx: acc.tx / w_total,
                ty: acc.ty / w_total,
                rot: acc.rot / w_total,
            }
        } else {
            m
        };
        self.salida = Some(s);
        let lejos = self.emitida.is_none_or(|q| {
            ((s.x - q.x).powi(2) + (s.y - q.y).powi(2)).sqrt() >= PASO_MIN as f64
                || (s.p - q.p).abs() > 0.03
        });
        if lejos {
            self.emitida = Some(s);
            out.push(self.punto(s));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(x: f32, y: f32, t: f64) -> InputPoint {
        InputPoint {
            time: t,
            ..InputPoint::new(x, y, 0.8)
        }
    }

    /// Recta con temblor de mano a 150 Hz.
    fn temblorosa(n: usize) -> Vec<InputPoint> {
        (0..n)
            .map(|i| {
                let t = i as f64 / 150.0;
                let x = i as f32 * 3.0;
                let y = 100.0 + ((i * 7919) % 13) as f32 * 0.5 - 3.0;
                ip(x, y, t)
            })
            .collect()
    }

    fn desviacion(pts: &[InputPoint]) -> f32 {
        // Lejos de los extremos (al empezar, el trazo sale del punto de apoyo).
        let v: Vec<f32> = pts
            .iter()
            .filter(|p| p.x > 150.0 && p.x < 450.0)
            .map(|p| p.y)
            .collect();
        let m = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|y| (y - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
    }

    fn pasar(fuerza: f32, pts: &[InputPoint]) -> Vec<InputPoint> {
        let mut e = Estabilizador::new(fuerza, 1.0);
        let mut out = Vec::new();
        e.empezar(pts[0], &mut out);
        for p in &pts[1..] {
            e.mover(*p, &mut out);
        }
        e.terminar(true, &mut out);
        out
    }

    #[test]
    fn quita_el_temblor() {
        let pts = temblorosa(200);
        let crudo = desviacion(&pts);
        let medio = desviacion(&pasar(0.4, &pts));
        let fuerte = desviacion(&pasar(0.9, &pts));
        assert!(medio < crudo * 0.5, "{crudo} → {medio}");
        assert!(fuerte < medio, "{medio} → {fuerte}");
    }

    #[test]
    fn sin_fuerza_no_cambia_el_trazo() {
        let pts = temblorosa(50);
        let out = pasar(0.0, &pts);
        let ultimo = out.last().unwrap();
        assert_eq!((ultimo.x, ultimo.y), (pts[49].x, pts[49].y));
    }

    #[test]
    fn el_trazo_empieza_y_termina_en_el_lapiz() {
        let pts = temblorosa(120);
        let out = pasar(0.8, &pts);
        assert_eq!((out[0].x, out[0].y), (pts[0].x, pts[0].y));
        let (a, b) = (out.last().unwrap(), pts.last().unwrap());
        assert!((a.x - b.x).hypot(a.y - b.y) < 0.2);
    }

    #[test]
    fn alcanza_al_lapiz_quieto() {
        let mut e = Estabilizador::new(0.8, 1.0);
        let mut out = Vec::new();
        e.empezar(ip(0.0, 0.0, 10.0), &mut out);
        for i in 1..=30 {
            e.mover(ip(i as f32 * 10.0, 0.0, 10.0 + i as f64 * 0.005), &mut out);
        }
        assert!(e.falta() > 20.0, "debería ir por detrás: {}", e.falta());
        let mut t = 10.15;
        let mut sigue = true;
        while sigue && t < 12.0 {
            t += 1.0 / 60.0;
            sigue = e.esperar(t, &mut out);
        }
        assert!(e.falta() < 0.5, "{}", e.falta());
    }

    #[test]
    fn relojes_raros_no_lo_rompen() {
        let mut e = Estabilizador::new(0.6, 1.0);
        let mut out = Vec::new();
        e.empezar(ip(0.0, 0.0, 0.0), &mut out);
        for (i, t) in [0.0, 0.0, -5.0, 1e9, f64::NAN, 3.0].iter().enumerate() {
            let t = if t.is_finite() { *t } else { 0.0 };
            e.mover(ip(i as f32 * 5.0, 1.0, t), &mut out);
        }
        e.esperar(f64::MAX, &mut out);
        e.terminar(true, &mut out);
        assert!(out.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
        assert!(out.len() < 20_000);
    }
}
