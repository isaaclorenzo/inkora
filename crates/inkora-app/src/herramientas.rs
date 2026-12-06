//! Herramientas y sus opciones.

use std::collections::BTreeMap;

use inkora_brush::{Biblioteca, BrushSettings, PressureCurve, Resuelto};
use inkora_core::fill::TipoDegradado;
use inkora_core::{Color, MaskOp};

use crate::comandos::Comando;
use crate::iconos as ic;
use crate::preferencias::Preferencias;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Herramienta {
    Mover,
    Marco,
    Lazo,
    Varita,
    Pincel,
    Borrador,
    Relleno,
    Degradado,
    Cuentagotas,
    Mano,
    Lupa,
    GirarVista,
    Pluma,
    Mesa,
    Texto,
    Recortar,
}

impl Herramienta {
    /// En el orden de la barra de herramientas (los `None` son separadores).
    pub const BARRA: [Option<Herramienta>; 19] = [
        Some(Herramienta::Mover),
        Some(Herramienta::Mesa),
        Some(Herramienta::Marco),
        Some(Herramienta::Lazo),
        Some(Herramienta::Varita),
        Some(Herramienta::Recortar),
        None,
        Some(Herramienta::Pincel),
        Some(Herramienta::Borrador),
        Some(Herramienta::Relleno),
        Some(Herramienta::Degradado),
        Some(Herramienta::Cuentagotas),
        Some(Herramienta::Pluma),
        Some(Herramienta::Texto),
        None,
        Some(Herramienta::Mano),
        Some(Herramienta::Lupa),
        Some(Herramienta::GirarVista),
        None,
    ];

    pub fn comando(self) -> Comando {
        match self {
            Herramienta::Mover => Comando::HMover,
            Herramienta::Marco => Comando::HMarco,
            Herramienta::Lazo => Comando::HLazo,
            Herramienta::Varita => Comando::HVarita,
            Herramienta::Pincel => Comando::HPincel,
            Herramienta::Borrador => Comando::HBorrador,
            Herramienta::Relleno => Comando::HRelleno,
            Herramienta::Degradado => Comando::HDegradado,
            Herramienta::Cuentagotas => Comando::HCuentagotas,
            Herramienta::Mano => Comando::HMano,
            Herramienta::Lupa => Comando::HLupa,
            Herramienta::GirarVista => Comando::HGirar,
            Herramienta::Pluma => Comando::HPluma,
            Herramienta::Mesa => Comando::HMesa,
            Herramienta::Texto => Comando::HTexto,
            Herramienta::Recortar => Comando::HRecortar,
        }
    }

    pub fn nombre(self) -> &'static str {
        self.comando().nombre()
    }

    pub fn icono(self, h: &Herramientas) -> &'static str {
        match self {
            Herramienta::Marco if h.marco == FormaMarco::Elipse => ic::CIRCLE_DASHED,
            Herramienta::Lazo if h.lazo == ModoLazo::Poligonal => ic::POLYGON,
            _ => self.comando().icono(),
        }
    }

    pub fn pinta(self) -> bool {
        matches!(self, Herramienta::Pincel | Herramienta::Borrador)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FormaMarco {
    Rectangulo,
    Elipse,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModoLazo {
    Libre,
    Poligonal,
}

/// De dónde toman el color el bote y la varita.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Muestra {
    Capa,
    Todas,
    /// Las capas marcadas como referencia (como en Clip Studio).
    Referencia,
}

impl Muestra {
    pub const TODAS: [Muestra; 3] = [Muestra::Capa, Muestra::Todas, Muestra::Referencia];
    pub fn nombre(self) -> &'static str {
        match self {
            Muestra::Capa => "Capa actual",
            Muestra::Todas => "Todas las capas",
            Muestra::Referencia => "Capas de referencia",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColoresDegradado {
    PrincipalSecundario,
    PrincipalTransparente,
}

pub fn nombre_op(op: MaskOp) -> &'static str {
    match op {
        MaskOp::Replace => "Nueva",
        MaskOp::Add => "Añadir (Mayús)",
        MaskOp::Subtract => "Restar (Alt)",
        MaskOp::Intersect => "Intersecar (Mayús+Alt)",
    }
}

pub fn icono_op(op: MaskOp) -> &'static str {
    match op {
        MaskOp::Replace => ic::SQUARE,
        MaskOp::Add => ic::PLUS,
        MaskOp::Subtract => ic::MINUS,
        MaskOp::Intersect => ic::INTERSECT,
    }
}

pub struct Herramientas {
    pub activa: Herramienta,
    /// Herramienta anterior (para volver tras usar una temporal).
    pub previa: Herramienta,
    pub biblioteca: Biblioteca,
    pub pincel: String,
    pub borrador: String,
    /// Ajustes modificados respecto a los guardados del pincel.
    pub cambios: BTreeMap<String, BrushSettings>,
    pub curva: PressureCurve,
    pub color: Color,
    pub color_secundario: Color,
    pub recientes: Vec<Color>,

    pub marco: FormaMarco,
    pub lazo: ModoLazo,
    pub sel_op: MaskOp,
    pub sel_suave: bool,
    /// Contornear trazados con entrada y salida afiladas.
    pub simular_presion: bool,
    pub tolerancia: f32,
    pub contiguo: bool,
    pub muestra: Muestra,
    /// Píxeles que se agranda el relleno (para tapar la línea de tinta).
    pub expandir: i32,
    pub degradado: TipoDegradado,
    pub colores_degradado: ColoresDegradado,
    /// Ajustes del próximo texto (familia, tamaño, contorno...).
    pub texto: inkora_core::Texto,
    pub recorte: crate::recorte_ui::OpcionesRecorte,
}

impl Herramientas {
    pub fn new(p: &Preferencias, biblioteca: Biblioteca) -> Self {
        let mut cambios = BTreeMap::new();
        for (id, json) in &p.ajustes_pinceles {
            if let Ok(s) = serde_json::from_str::<BrushSettings>(json) {
                cambios.insert(id.clone(), s);
            }
        }
        let rgb = |c: [u8; 3]| Color::from_u8(c[0], c[1], c[2], 255);
        let existe = |id: &str| biblioteca.buscar(id).is_some();
        let pincel = if existe(&p.pincel) {
            p.pincel.clone()
        } else {
            "pluma-g".into()
        };
        let borrador = if existe(&p.borrador) {
            p.borrador.clone()
        } else {
            "borrador".into()
        };
        Self {
            activa: Herramienta::Pincel,
            previa: Herramienta::Pincel,
            biblioteca,
            pincel,
            borrador,
            cambios,
            curva: PressureCurve::new(p.curva.clone()),
            color: rgb(p.color),
            color_secundario: rgb(p.color_secundario),
            recientes: p.muestras.iter().map(|c| rgb(*c)).collect(),
            marco: FormaMarco::Rectangulo,
            lazo: ModoLazo::Libre,
            sel_op: MaskOp::Replace,
            sel_suave: true,
            simular_presion: true,
            tolerancia: p.tolerancia,
            contiguo: true,
            muestra: Muestra::Capa,
            expandir: 1,
            degradado: TipoDegradado::Lineal,
            colores_degradado: ColoresDegradado::PrincipalSecundario,
            texto: inkora_core::Texto {
                familia: p.texto_familia.clone(),
                tam: p.texto_tam.clamp(1.0, 4000.0),
                ..Default::default()
            },
            recorte: Default::default(),
        }
    }

    /// Guarda en las preferencias lo que se recuerda entre sesiones.
    pub fn recordar(&self, p: &mut Preferencias) {
        let rgb = |c: Color| {
            let v = c.to_u8();
            [v[0], v[1], v[2]]
        };
        p.pincel = self.pincel.clone();
        p.borrador = self.borrador.clone();
        p.ajustes_pinceles = self
            .cambios
            .iter()
            .filter_map(|(k, v)| serde_json::to_string(v).ok().map(|j| (k.clone(), j)))
            .collect();
        p.curva = self.curva.points().to_vec();
        p.color = rgb(self.color);
        p.color_secundario = rgb(self.color_secundario);
        p.muestras = self.recientes.iter().map(|c| rgb(*c)).collect();
        p.tolerancia = self.tolerancia;
        p.texto_familia = self.texto.familia.clone();
        p.texto_tam = self.texto.tam;
    }

    /// Identificador del pincel de la herramienta (de pintura) indicada.
    pub fn id_de(&self, h: Herramienta) -> Option<&str> {
        match h {
            Herramienta::Pincel => Some(&self.pincel),
            Herramienta::Borrador => Some(&self.borrador),
            _ => None,
        }
    }

    /// Ajustes en uso del pincel `id` (con los cambios del usuario).
    pub fn ajustes_de(&self, id: &str) -> Option<&BrushSettings> {
        self.cambios
            .get(id)
            .or_else(|| self.biblioteca.buscar(id).map(|p| &p.ajustes))
    }

    /// Ajustes de la herramienta de pintura activa.
    pub fn ajustes(&self, h: Herramienta) -> Option<&BrushSettings> {
        self.id_de(h).and_then(|id| self.ajustes_de(id))
    }

    pub fn ajustes_mut(&mut self, h: Herramienta) -> Option<&mut BrushSettings> {
        let id = self.id_de(h)?.to_string();
        if !self.cambios.contains_key(&id) {
            let base = self.biblioteca.buscar(&id)?.ajustes.clone();
            self.cambios.insert(id.clone(), base);
        }
        self.cambios.get_mut(&id)
    }

    /// ¿El pincel tiene cambios sin guardar respecto a la biblioteca?
    pub fn modificado(&self, id: &str) -> bool {
        match (self.cambios.get(id), self.biblioteca.buscar(id)) {
            (Some(c), Some(p)) => *c != p.ajustes,
            _ => false,
        }
    }

    pub fn restablecer(&mut self, id: &str) {
        self.cambios.remove(id);
    }

    /// Pincel listo para pintar (con su punta y textura).
    pub fn resuelto(&self, h: Herramienta) -> Option<Resuelto> {
        let a = self.ajustes(h)?.clone();
        Some(Resuelto::new(a, &self.biblioteca.recursos))
    }

    pub fn elegir_pincel(&mut self, id: &str) {
        let Some(p) = self.biblioteca.buscar(id) else {
            return;
        };
        let borra = self.ajustes_de(id).is_some_and(|a| a.erases()) || p.categoria == "Borrador";
        if borra {
            self.borrador = id.to_string();
            self.activa = Herramienta::Borrador;
        } else {
            self.pincel = id.to_string();
            self.activa = Herramienta::Pincel;
        }
    }

    /// Pasa al pincel anterior o siguiente de la misma categoría.
    pub fn ciclar_pincel(&mut self, paso: isize) {
        let h = if self.activa.pinta() {
            self.activa
        } else {
            Herramienta::Pincel
        };
        let Some(id) = self.id_de(h) else { return };
        let Some(actual) = self.biblioteca.buscar(id) else {
            return;
        };
        let cat = actual.categoria.clone();
        let lista: Vec<&str> = self
            .biblioteca
            .pinceles
            .iter()
            .filter(|p| p.categoria == cat)
            .map(|p| p.id.as_str())
            .collect();
        let Some(i) = lista.iter().position(|x| *x == id) else {
            return;
        };
        let j = (i as isize + paso).rem_euclid(lista.len() as isize) as usize;
        let nuevo = lista[j].to_string();
        self.elegir_pincel(&nuevo);
    }

    /// Guarda el color en la lista de recientes (sin duplicados, máx. 24).
    pub fn usar_color(&mut self, c: Color) {
        let c8 = c.to_u8();
        self.recientes.retain(|r| r.to_u8() != c8);
        self.recientes.insert(0, c);
        self.recientes.truncate(24);
    }

    /// Hace `c` el color principal (y lo apunta en los recientes).
    pub fn poner_color(&mut self, c: Color) {
        self.color = c;
        self.usar_color(c);
    }

    pub fn intercambiar_colores(&mut self) {
        std::mem::swap(&mut self.color, &mut self.color_secundario);
    }

    pub fn colores_defecto(&mut self) {
        self.color = Color::BLACK;
        self.color_secundario = Color::WHITE;
    }

    /// Aclara (+) u oscurece (−) el color principal en HSV.
    pub fn variar_valor(&mut self, d: f32) {
        let (h, s, v) = self.color.to_hsv();
        self.color = Color::from_hsv(h, s, (v + d).clamp(0.0, 1.0), 1.0);
    }
}
