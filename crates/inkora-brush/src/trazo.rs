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
}

impl Trazo {
    pub fn new(pincel: Resuelto, curva: PressureCurve, semilla: u64) -> Self {
        let mut motor = StrokeEngine::con_semilla(pincel.ajustes.clone(), curva, semilla);
        motor.cuadros = pincel
            .punta
            .as_ref()
            .map_or(1, |p| p.cuadros.len().max(1) as u32);
        Self {
            pincel,
            motor,
            lavado: StrokeBuffer::new(),
            directo: DirectBuffer::new(),
            dabs: Vec::with_capacity(256),
        }
    }

    pub fn es_directo(&self) -> bool {
        self.pincel.ajustes.directo()
    }

    pub fn empezar(&mut self, ip: InputPoint, grid: &TileGrid, d: &Destino) {
        self.dabs.clear();
        self.motor.begin(ip, &mut self.dabs);
        self.aplicar(grid, d);
    }

    pub fn mover(&mut self, ip: InputPoint, grid: &TileGrid, d: &Destino) {
        self.dabs.clear();
        self.motor.add(ip, &mut self.dabs);
        self.aplicar(grid, d);
    }

    pub fn terminar(&mut self, grid: &TileGrid, d: &Destino) {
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
        let mut v = self.lavado.take_dirty();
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
