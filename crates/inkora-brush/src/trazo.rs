//! Un trazo completo, sea cual sea el camino (lavado o directo).
//!
//! La app y las vistas previas de la biblioteca usan lo mismo: así lo que se
//! ve en el panel de pinceles es exactamente lo que pinta el lienzo.

use inkora_core::compose::TileOverlay;
use inkora_core::{BlendMode, Color, IRect, Mask, TileChange, TileCoord, TileGrid};

use crate::buffer::{Aplicacion, StrokeBuffer, StrokeOverlay, commit_stroke};
use crate::curve::PressureCurve;
use crate::directo::{DirectBuffer, DirectOverlay, Directo};
use crate::engine::{Dab, InputPoint, StrokeEngine};
use crate::estabilizador::Estabilizador;
use crate::stamp::Forma;
use crate::tip::Resuelto;

/// Con qué se pinta y dónde.
#[derive(Clone, Copy)]
pub struct Destino<'a> {
    pub color: Color,
    pub proteger_alfa: bool,
    pub sel: Option<&'a Mask>,
    pub clip: IRect,
}

pub struct Trazo {
    pub pincel: Resuelto,
    motor: StrokeEngine,
    lavado: StrokeBuffer,
    directo: DirectBuffer,
    dabs: Vec<Dab>,
    /// Reflejo de la misma punta y dispersión, en un único paso de historial.
    pub simetria: bool,
    curva: PressureCurve,
    semilla: u64,
    zoom: f32,
    /// Muestras recibidas del lápiz.
    entradas: Vec<InputPoint>,
    /// Estabilizador (va antes del motor).
    estab: Estabilizador,
    /// Lo que salió del estabilizador, para rehacer el trazo al soltar.
    estables: Vec<InputPoint>,
    /// Muestras estabilizadas pendientes de pasar al motor.
    cola: Vec<InputPoint>,
    /// Tiles de un trazo descartado que hay que volver a dibujar.
    pendientes: Vec<TileCoord>,
    /// Presión simulada en curso (ratón o lápiz sin presión).
    simulada: Option<f32>,
}

impl Trazo {
    pub fn new(pincel: Resuelto, curva: PressureCurve, semilla: u64) -> Self {
        let motor = Self::motor(&pincel, &curva, semilla);
        let estab = Estabilizador::new(pincel.ajustes.smoothing, 1.0);
        Self {
            pincel,
            motor,
            lavado: StrokeBuffer::new(),
            directo: DirectBuffer::new(),
            dabs: Vec::with_capacity(256),
            simetria: false,
            curva,
            semilla,
            zoom: 1.0,
            entradas: Vec::with_capacity(512),
            estab,
            estables: Vec::with_capacity(1024),
            cola: Vec::new(),
            pendientes: Vec::new(),
            simulada: None,
        }
    }

    /// Para el ratón (o un lápiz que no envía presión): la presión se simula
    /// con la velocidad, como la tinta de verdad (rápido, más fino), y los
    /// pinceles sensibles a la presión entran y salen afilados. Así cada
    /// pincel conserva su carácter aunque no haya lápiz. Va antes de `empezar`.
    pub fn simular_presion(&mut self) {
        let s = &mut self.pincel.ajustes;
        if s.size_pressure && s.min_size < 0.9 {
            if s.entrada <= 0.0 {
                s.entrada = (s.size * 1.6).clamp(4.0, 90.0);
            }
            if s.salida <= 0.0 {
                s.salida = (s.size * 2.4).clamp(6.0, 140.0);
            }
        }
        self.motor = Self::motor(&self.pincel, &self.curva, self.semilla);
        self.simulada = Some(0.85);
    }

    /// Presión de una muestra cuando se simula: sigue a la velocidad en la
    /// pantalla con algo de inercia, para que no tiemble.
    fn presion_simulada(&mut self, ip: &mut InputPoint) {
        let Some(p) = self.simulada.as_mut() else {
            return;
        };
        if let Some(q) = self.entradas.last() {
            let dt = (ip.time - q.time) as f32;
            if dt > 1e-4 {
                let d = ((ip.x - q.x).powi(2) + (ip.y - q.y).powi(2)).sqrt();
                let v = d / dt * self.zoom;
                let t = ((v - 250.0) / 2600.0).clamp(0.0, 1.0);
                let objetivo = 1.0 - 0.55 * t * t * (3.0 - 2.0 * t);
                *p += (objetivo - *p) * 0.18;
            }
        }
        ip.pressure = *p;
    }

    fn motor(pincel: &Resuelto, curva: &PressureCurve, semilla: u64) -> StrokeEngine {
        let mut m = StrokeEngine::con_semilla(pincel.ajustes.clone(), curva.clone(), semilla);
        m.cuadros = pincel
            .punta
            .as_ref()
            .map_or(1, |p| p.cuadros.len().max(1) as u32);
        m
    }

    /// Zoom de la vista (la velocidad del lápiz se mide en la pantalla).
    pub fn fijar_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.max(0.01);
        self.estab.fijar_zoom(self.zoom);
    }

    /// Hay que rehacer el trazo al soltar (salida afilada: hace falta
    /// conocer el largo total).
    fn rehacer(&self) -> bool {
        self.pincel.ajustes.salida > 0.0 && self.estables.len() >= 2
    }

    /// Pasa al motor lo que soltó el estabilizador.
    fn alimentar(&mut self, grid: &TileGrid, d: &Destino) {
        if self.cola.is_empty() {
            return;
        }
        self.dabs.clear();
        for p in std::mem::take(&mut self.cola) {
            if self.estables.is_empty() {
                self.motor.begin(p, &mut self.dabs);
            } else {
                self.motor.add(p, &mut self.dabs);
            }
            self.estables.push(p);
        }
        self.aplicar(grid, d);
    }

    pub fn es_directo(&self) -> bool {
        self.pincel.ajustes.directo()
    }

    /// Limpia una muestra del lápiz: sin coordenadas válidas se descarta;
    /// la presión y la inclinación se acotan, y los puntos muy alejados del
    /// lienzo se acercan (un salto del controlador a miles de píxeles haría
    /// recorrer millones de estampaciones invisibles).
    fn sanear(&self, mut ip: InputPoint, d: &Destino) -> Option<InputPoint> {
        if !ip.x.is_finite() || !ip.y.is_finite() {
            return None;
        }
        let margen = 2048.0 + self.pincel.ajustes.size.clamp(0.0, 4096.0) * 2.0;
        let c = d.clip;
        ip.x = ip.x.clamp(c.x0 as f32 - margen, c.x1 as f32 + margen);
        ip.y = ip.y.clamp(c.y0 as f32 - margen, c.y1 as f32 + margen);
        let anterior = self.entradas.last().map_or(1.0, |q| q.pressure);
        ip.pressure = if ip.pressure.is_finite() {
            ip.pressure.clamp(0.0, 1.0)
        } else {
            anterior
        };
        for v in [&mut ip.tilt_x, &mut ip.tilt_y, &mut ip.rotation] {
            if !v.is_finite() {
                *v = 0.0;
            }
        }
        if !ip.time.is_finite() {
            ip.time = self.entradas.last().map_or(0.0, |q| q.time);
        }
        Some(ip)
    }

    pub fn empezar(&mut self, mut ip: InputPoint, grid: &TileGrid, d: &Destino) {
        self.dabs.clear();
        self.entradas.clear();
        self.estables.clear();
        self.presion_simulada(&mut ip);
        let Some(ip) = self.sanear(ip, d) else {
            // Empieza con la primera muestra válida.
            return;
        };
        self.entradas.push(ip);
        self.estab = Estabilizador::new(self.pincel.ajustes.smoothing, self.zoom);
        self.estab.empezar(ip, &mut self.cola);
        self.alimentar(grid, d);
    }

    pub fn mover(&mut self, mut ip: InputPoint, grid: &TileGrid, d: &Destino) {
        self.presion_simulada(&mut ip);
        let Some(ip) = self.sanear(ip, d) else {
            return;
        };
        if self.entradas.is_empty() {
            return self.empezar(ip, grid, d);
        }
        self.entradas.push(ip);
        self.estab.mover(ip, &mut self.cola);
        self.alimentar(grid, d);
    }

    /// Cada fotograma mientras el lápiz está apoyado (`ahora` en el reloj de
    /// las muestras): si el lápiz está quieto, el trazo termina de alcanzarlo.
    /// Devuelve si aún le falta (para pedir otro fotograma).
    pub fn esperar(&mut self, ahora: f64, grid: &TileGrid, d: &Destino) -> bool {
        if self.entradas.is_empty() {
            return false;
        }
        let falta = self.estab.esperar(ahora, &mut self.cola);
        self.alimentar(grid, d);
        falta
    }

    pub fn terminar(&mut self, grid: &TileGrid, d: &Destino) {
        if self.entradas.is_empty() {
            return;
        }
        let hasta_el_lapiz = self.pincel.ajustes.terminar_en_lapiz;
        self.estab.terminar(hasta_el_lapiz, &mut self.cola);
        self.alimentar(grid, d);
        if self.rehacer() {
            let pts = std::mem::take(&mut self.estables);
            // Primera pasada en seco para conocer el largo del trazo.
            let mut m = Self::motor(&self.pincel, &self.curva, self.semilla);
            let mut tmp = Vec::new();
            m.begin(pts[0], &mut tmp);
            for p in &pts[1..] {
                tmp.clear();
                m.add(*p, &mut tmp);
            }
            tmp.clear();
            m.end(&mut tmp);
            let total = m.recorrido();
            // Se descarta lo pintado en vivo y se pinta la versión final.
            self.pendientes.extend(self.tiles());
            self.lavado = StrokeBuffer::new();
            self.directo = DirectBuffer::new();
            self.motor = Self::motor(&self.pincel, &self.curva, self.semilla);
            self.motor.longitud_total = Some(total);
            self.dabs.clear();
            self.motor.begin(pts[0], &mut self.dabs);
            self.aplicar(grid, d);
            for p in &pts[1..] {
                self.dabs.clear();
                self.motor.add(*p, &mut self.dabs);
                self.aplicar(grid, d);
            }
            self.estables = pts;
        }
        self.dabs.clear();
        self.motor.end(&mut self.dabs);
        self.aplicar(grid, d);
    }

    pub fn estampaciones(&self) -> usize {
        self.motor.dab_count()
    }

    fn aplicar(&mut self, grid: &TileGrid, d: &Destino) {
        if self.dabs.is_empty() {
            return;
        }
        if self.simetria {
            for i in 0..self.dabs.len() {
                let mut dab = self.dabs[i];
                let x = (d.clip.x0 + d.clip.x1) as f32 - dab.x;
                if (x - dab.x).abs() > 0.001 {
                    dab.x = x;
                    dab.reflejada = true;
                    self.dabs.push(dab);
                }
            }
        }
        let forma = Forma::de(
            &self.pincel.ajustes,
            self.pincel.punta.as_deref(),
            self.pincel.textura.as_deref(),
        );
        if self.es_directo() {
            let p = Directo {
                ajustes: &self.pincel.ajustes,
                color: d.color,
                proteger_alfa: d.proteger_alfa,
                sel: d.sel,
                clip: d.clip,
            };
            self.directo.apply_dabs(&self.dabs, &forma, grid, &p);
        } else {
            self.lavado.apply_dabs(&self.dabs, &forma, d.clip);
        }
    }

    /// Tiles que cambiaron desde la última llamada.
    pub fn sucios(&mut self) -> Vec<TileCoord> {
        let mut v = std::mem::take(&mut self.pendientes);
        v.extend(self.lavado.take_dirty());
        v.extend(self.directo.take_dirty());
        v
    }

    pub fn tiles(&self) -> Vec<TileCoord> {
        if self.es_directo() {
            self.directo.coords().collect()
        } else {
            self.lavado.coords().collect()
        }
    }

    fn aplicacion(&self, d: &Destino) -> Aplicacion {
        let c = d.color.to_u8();
        Aplicacion {
            color: [c[0], c[1], c[2]],
            borrar: self.pincel.ajustes.erases(),
            proteger_alfa: d.proteger_alfa,
            fusion: BlendMode::de_clave(&self.pincel.ajustes.fusion),
        }
    }

    /// El trazo como modificación temporal de la capa `capa`.
    pub fn overlay<'a>(&'a self, capa: usize, d: &Destino<'a>) -> Box<dyn TileOverlay + 'a> {
        if self.es_directo() {
            Box::new(DirectOverlay {
                layer: capa,
                buffer: &self.directo,
            })
        } else {
            Box::new(StrokeOverlay {
                layer: capa,
                buffer: &self.lavado,
                ap: self.aplicacion(d),
                sel: d.sel,
            })
        }
    }

    /// Fusiona el trazo con la capa. Devuelve los cambios para el historial.
    pub fn confirmar(mut self, grid: &mut TileGrid, d: &Destino) -> Vec<TileChange> {
        if self.es_directo() {
            self.directo.commit(grid)
        } else {
            let ap = self.aplicacion(d);
            commit_stroke(&self.lavado, grid, &ap, d.sel)
        }
    }
}

/// Dibuja una «S» de muestra con el pincel en una imagen RGBA (no
/// premultiplicada) de `w`×`h`, en color `tinta` sobre transparente.
/// El tamaño se ajusta para que quepa.
pub fn vista_previa(pincel: &Resuelto, w: u32, h: u32, tinta: Color) -> Vec<u8> {
    let mut r = pincel.clone();
    let s = &mut r.ajustes;
    let alto = h as f32;
    let tope = alto * 0.42;
    if s.size > tope {
        s.size = tope;
    }
    if s.size < 3.0 {
        s.size = 3.0;
    }
    // La dispersión se reduce para que no se salga.
    s.dispersion = s.dispersion.min(0.6);
    s.smoothing = 0.0;
    let borrar = s.erases();
    if borrar {
        // El borrador se muestra borrando una banda.
        s.modo = crate::settings::ModoPincel::Pintar;
    }
    let mut grid = TileGrid::new();
    let clip = IRect::new(0, 0, w as i32, h as i32);
    if s.modo == crate::settings::ModoPincel::Difuminar {
        // Para ver el difuminado hace falta algo debajo: barras verticales.
        let c = Color { a: 0.45, ..tinta }.to_premul();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                if (x / 10) % 2 == 0 {
                    let tc = TileCoord::of_pixel(x, y);
                    let (ox, oy) = tc.origin();
                    grid.tile_mut(tc).set(x - ox, y - oy, c);
                }
            }
        }
    }
    let d = Destino {
        color: tinta,
        proteger_alfa: false,
        sel: None,
        clip,
    };
    let mut t = Trazo::new(r, PressureCurve::default(), 0xC0FFEE);
    let margen = t.pincel.ajustes.size * 0.6 + 4.0;
    let n = 48;
    for i in 0..=n {
        let f = i as f32 / n as f32;
        let x = margen + (w as f32 - 2.0 * margen) * f;
        let y =
            alto / 2.0 + (f * std::f32::consts::TAU).sin() * (alto / 2.0 - margen).max(0.0) * 0.55;
        // Presión en campana: entra fino, sale fino.
        let p = (f * std::f32::consts::PI).sin().powf(0.7).max(0.05);
        let mut ip = InputPoint::new(x, y, p);
        ip.time = i as f64 * 0.012;
        if i == 0 {
            t.empezar(ip, &grid, &d);
        } else {
            t.mover(ip, &grid, &d);
        }
    }
    t.terminar(&grid, &d);
    t.confirmar(&mut grid, &d);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for c in grid.coords() {
        let Some(tile) = grid.get(c) else { continue };
        let (ox, oy) = c.origin();
        for ty in 0..inkora_core::TILE {
            for tx in 0..inkora_core::TILE {
                let (x, y) = (ox + tx, oy + ty);
                if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    continue;
                }
                let px = tile.get(tx, ty);
                let k = ((y as u32 * w + x as u32) * 4) as usize;
                out[k..k + 4].copy_from_slice(&despremultiplicar(px));
            }
        }
    }
    if borrar {
        // Banda llena con el trazo «borrado».
        for k in (0..out.len()).step_by(4) {
            let a = out[k + 3];
            let c = tinta.to_u8();
            out[k] = c[0];
            out[k + 1] = c[1];
            out[k + 2] = c[2];
            out[k + 3] = 90u8.saturating_sub((a as u32 * 90 / 255) as u8);
        }
    }
    out
}

fn despremultiplicar(p: [u8; 4]) -> [u8; 4] {
    let a = p[3] as u32;
    if a == 0 {
        return [0; 4];
    }
    let f = |v: u8| ((v as u32 * 255 + a / 2) / a).min(255) as u8;
    [f(p[0]), f(p[1]), f(p[2]), p[3]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biblioteca::Biblioteca;

    fn ancho_en(img: &[u8], w: usize, h: usize, x: usize) -> usize {
        (0..h).filter(|&y| img[(y * w + x) * 4 + 3] > 40).count()
    }

    #[test]
    fn simetria_refleja_la_punta_inclinada_entre_tiles() {
        let mut s = crate::BrushSettings::pincel();
        s.size = 17.0;
        s.redondez = 0.4;
        s.angulo = 37.0;
        s.size_pressure = false;
        let mut grid = TileGrid::new();
        let d = Destino {
            color: Color::BLACK,
            proteger_alfa: false,
            sel: None,
            clip: IRect::new(0, 0, 129, 64),
        };
        let mut t = Trazo::new(
            Resuelto::new(s, &crate::Recursos::default()),
            PressureCurve::default(),
            1,
        );
        t.simetria = true;
        t.empezar(InputPoint::new(12.5, 32.5, 1.0), &grid, &d);
        t.terminar(&grid, &d);
        t.confirmar(&mut grid, &d);
        assert!(grid.pixel(12, 32)[3] > 0);
        for y in 0..64 {
            for x in 0..64 {
                assert_eq!(grid.pixel(x, y), grid.pixel(128 - x, y));
            }
        }
    }

    #[test]
    fn la_salida_afilada_adelgaza_el_final() {
        let mut s = crate::BrushSettings::pincel();
        s.size = 20.0;
        s.size_pressure = false;
        s.smoothing = 0.0;
        s.hardness = 1.0;
        s.salida = 60.0;
        let r = Resuelto::new(s, &crate::Recursos::default());
        let mut grid = TileGrid::new();
        let d = Destino {
            color: Color::BLACK,
            proteger_alfa: false,
            sel: None,
            clip: IRect::new(0, 0, 256, 64),
        };
        let mut t = Trazo::new(r, PressureCurve::default(), 1);
        for i in 0..=40 {
            let ip = InputPoint::new(20.0 + i as f32 * 5.0, 32.0, 1.0);
            if i == 0 {
                t.empezar(ip, &grid, &d);
            } else {
                t.mover(ip, &grid, &d);
            }
        }
        t.terminar(&grid, &d);
        t.confirmar(&mut grid, &d);
        let mut img = vec![0u8; 256 * 64 * 4];
        for c in grid.coords() {
            let tile = grid.get(c).unwrap();
            let (ox, oy) = c.origin();
            for ty in 0..inkora_core::TILE {
                for tx in 0..inkora_core::TILE {
                    let (x, y) = (ox + tx, oy + ty);
                    if (0..256).contains(&x) && (0..64).contains(&y) {
                        img[((y * 256 + x) * 4 + 3) as usize] = tile.get(tx, ty)[3];
                    }
                }
            }
        }
        let medio = ancho_en(&img, 256, 64, 100);
        let final_ = ancho_en(&img, 256, 64, 212);
        assert!(medio >= 18, "medio {medio}");
        assert!(final_ * 3 < medio, "final {final_} vs medio {medio}");
    }

    #[test]
    fn el_estabilizador_quita_el_temblor_y_acaba_en_el_lapiz() {
        let mut s = crate::BrushSettings::pincel();
        s.smoothing = 0.6;
        let r = Resuelto::new(s, &crate::Recursos::default());
        let grid = TileGrid::new();
        let d = Destino {
            color: Color::BLACK,
            proteger_alfa: false,
            sel: None,
            clip: IRect::new(0, 0, 500, 100),
        };
        let mut t = Trazo::new(r, PressureCurve::default(), 3);
        for i in 0..200 {
            let y = if i % 2 == 0 { 53.0 } else { 47.0 };
            let mut ip = InputPoint::new(i as f32 * 2.0, y, 0.8);
            ip.time = i as f64 / 200.0;
            if i == 0 {
                t.empezar(ip, &grid, &d);
            } else {
                t.mover(ip, &grid, &d);
            }
        }
        t.terminar(&grid, &d);
        let e = &t.estables;
        let medio: Vec<_> = e.iter().filter(|q| q.x > 60.0 && q.x < 340.0).collect();
        let temblor = medio.iter().map(|q| (q.y - 50.0).abs()).sum::<f32>() / medio.len() as f32;
        assert!(temblor < 0.5, "{temblor}");
        let fin = e.last().unwrap();
        assert!((fin.x - 398.0).abs() < 0.5, "{}", fin.x);
    }

    #[test]
    fn todas_las_vistas_previas_pintan_algo() {
        let b = Biblioteca::integrada();
        for p in &b.pinceles {
            let r = Resuelto::new(p.ajustes.clone(), &b.recursos);
            let img = vista_previa(&r, 160, 48, Color::BLACK);
            let tinta: u32 = img.chunks(4).filter(|px| px[3] > 20).count() as u32;
            assert!(tinta > 30, "{} no pinta nada ({tinta})", p.id);
        }
    }
}

#[cfg(test)]
mod robustez {
    //! Ningún pincel de fábrica debe colgarse ni romperse con entradas raras
    //! del lápiz: toques sueltos, trazos sin largo, coordenadas lejanas o
    //! valores no numéricos que a veces mandan los controladores.

    use super::*;
    use crate::biblioteca::Biblioteca;

    fn pintar(r: &Resuelto, puntos: &[InputPoint]) -> TileGrid {
        let mut grid = TileGrid::new();
        let d = Destino {
            color: Color::BLACK,
            proteger_alfa: false,
            sel: None,
            clip: IRect::new(0, 0, 300, 200),
        };
        let mut t = Trazo::new(r.clone(), PressureCurve::default(), 7);
        for (i, p) in puntos.iter().enumerate() {
            if i == 0 {
                t.empezar(*p, &grid, &d);
            } else {
                t.mover(*p, &grid, &d);
            }
        }
        t.terminar(&grid, &d);
        t.confirmar(&mut grid, &d);
        grid
    }

    fn p(x: f32, y: f32, presion: f32, t: f64) -> InputPoint {
        let mut q = InputPoint::new(x, y, presion);
        q.time = t;
        q
    }

    #[test]
    fn todos_los_pinceles_aguantan_entradas_raras() {
        let b = Biblioteca::integrada();
        let casos: Vec<(&str, Vec<InputPoint>)> = vec![
            ("toque", vec![p(50.0, 50.0, 0.7, 0.0)]),
            (
                "sin largo",
                (0..20)
                    .map(|i| p(80.0, 80.0, 0.5, i as f64 * 0.01))
                    .collect(),
            ),
            (
                "fuera del lienzo",
                vec![
                    p(-5.0e5, 100.0, 1.0, 0.0),
                    p(150.0, 100.0, 1.0, 0.01),
                    p(9.0e5, -9.0e5, 1.0, 0.02),
                ],
            ),
            (
                "no numérico",
                vec![
                    p(100.0, 100.0, 0.5, 0.0),
                    p(f32::NAN, 100.0, 0.5, 0.01),
                    p(120.0, f32::INFINITY, f32::NAN, 0.02),
                    p(140.0, 110.0, 2.0, 0.03),
                    p(150.0, 120.0, -1.0, 0.03),
                ],
            ),
            (
                "tiempo hacia atrás",
                vec![
                    p(10.0, 10.0, 0.5, 5.0),
                    p(60.0, 60.0, 0.5, 1.0),
                    p(120.0, 20.0, 0.5, 1.0),
                ],
            ),
        ];
        for pincel in &b.pinceles {
            for tam in [pincel.ajustes.size, 0.05, 900.0] {
                let mut a = pincel.ajustes.clone();
                a.size = tam;
                let r = Resuelto::new(a, &b.recursos);
                for (nombre, puntos) in &casos {
                    let grid = pintar(&r, puntos);
                    // Nada fuera del recorte del lienzo.
                    for c in grid.coords() {
                        assert!(
                            !IRect::of_tile(c)
                                .intersect(&IRect::new(0, 0, 300, 200))
                                .is_empty(),
                            "{} ({nombre}, {tam}px): tile fuera del lienzo {c:?}",
                            pincel.nombre
                        );
                    }
                }
            }
        }
    }
}
