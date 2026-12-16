//! Registro de comandos: cada acción del programa con su nombre, icono,
//! categoría y atajos. Los atajos por defecto siguen a Photoshop (y a Clip
//! Studio o Krita donde Photoshop no tiene uno) y se pueden cambiar en
//! Edición → Atajos de teclado.

use std::collections::BTreeMap;

use egui::{Key, Modifiers};

use crate::iconos as ic;

/// Una combinación de teclas.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Atajo {
    pub ctrl: bool,
    pub mayus: bool,
    pub alt: bool,
    pub tecla: Key,
}

impl Atajo {
    pub fn de_evento(tecla: Key, m: Modifiers) -> Self {
        Self {
            ctrl: m.command || m.ctrl,
            mayus: m.shift,
            alt: m.alt,
            tecla,
        }
    }

    /// Lee «Ctrl+Mayús+S», «Alt+Retroceso», «[»…
    pub fn leer(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        let mut a = Atajo {
            ctrl: false,
            mayus: false,
            alt: false,
            tecla: Key::Escape,
        };
        // La tecla puede ser «+»: se separa por el último «+» que no sea el final.
        let (mods, tecla) = match s.strip_suffix("++") {
            Some(resto) => (resto, "+"),
            None => match s.rsplit_once('+') {
                Some((m, t)) if !t.is_empty() => (m, t),
                _ => ("", s),
            },
        };
        for m in mods.split('+').filter(|m| !m.is_empty()) {
            match m.to_lowercase().as_str() {
                "ctrl" | "control" | "cmd" => a.ctrl = true,
                "mayús" | "mayus" | "shift" => a.mayus = true,
                "alt" => a.alt = true,
                _ => return None,
            }
        }
        a.tecla = tecla_de_nombre(tecla)?;
        Some(a)
    }

    pub fn texto(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.mayus {
            s.push_str("Mayús+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        s.push_str(&nombre_tecla(self.tecla));
        s
    }
}

fn tecla_de_nombre(n: &str) -> Option<Key> {
    let n = match n {
        "Retroceso" => "Backspace",
        "Supr" => "Delete",
        "Intro" => "Enter",
        "Esc" => "Escape",
        "Espacio" => "Space",
        "Inicio" => "Home",
        "Fin" => "End",
        "RePág" => "PageUp",
        "AvPág" => "PageDown",
        "Izquierda" => "ArrowLeft",
        "Derecha" => "ArrowRight",
        "Arriba" => "ArrowUp",
        "Abajo" => "ArrowDown",
        otro => otro,
    };
    Key::from_name(n).or_else(|| Key::from_name(&n.to_uppercase()))
}

pub fn nombre_tecla(k: Key) -> String {
    match k {
        Key::Backspace => "Retroceso".into(),
        Key::Delete => "Supr".into(),
        Key::Enter => "Intro".into(),
        Key::Escape => "Esc".into(),
        Key::Space => "Espacio".into(),
        Key::Home => "Inicio".into(),
        Key::End => "Fin".into(),
        Key::PageUp => "RePág".into(),
        Key::PageDown => "AvPág".into(),
        Key::ArrowLeft => "Izquierda".into(),
        Key::ArrowRight => "Derecha".into(),
        Key::ArrowUp => "Arriba".into(),
        Key::ArrowDown => "Abajo".into(),
        otra => otra.symbol_or_name().to_string(),
    }
}

macro_rules! comandos {
    ($( $v:ident => ($id:literal, $cat:ident, $nombre:literal, $icono:expr, [$($atajo:literal),*], $repite:literal) ),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Comando { $($v),* }

        impl Comando {
            pub const TODOS: &'static [Comando] = &[$(Comando::$v),*];

            pub fn id(self) -> &'static str {
                match self { $(Comando::$v => $id),* }
            }
            pub fn nombre(self) -> &'static str {
                match self { $(Comando::$v => $nombre),* }
            }
            pub fn categoria(self) -> Categoria {
                match self { $(Comando::$v => Categoria::$cat),* }
            }
            pub fn icono(self) -> &'static str {
                match self { $(Comando::$v => $icono),* }
            }
            pub fn atajos_fabrica(self) -> &'static [&'static str] {
                match self { $(Comando::$v => &[$($atajo),*]),* }
            }
            /// Se repite si se mantiene la tecla.
            pub fn repite(self) -> bool {
                match self { $(Comando::$v => $repite),* }
            }
        }
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Categoria {
    Archivo,
    Edicion,
    Imagen,
    Capa,
    Seleccion,
    Filtro,
    Comic,
    Vista,
    Herramienta,
    Pincel,
    Ayuda,
}

impl Categoria {
    pub const TODAS: [Categoria; 11] = [
        Categoria::Archivo,
        Categoria::Edicion,
        Categoria::Imagen,
        Categoria::Capa,
        Categoria::Seleccion,
        Categoria::Filtro,
        Categoria::Comic,
        Categoria::Vista,
        Categoria::Herramienta,
        Categoria::Pincel,
        Categoria::Ayuda,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Categoria::Archivo => "Archivo",
            Categoria::Edicion => "Edición",
            Categoria::Imagen => "Imagen",
            Categoria::Capa => "Capa",
            Categoria::Seleccion => "Selección",
            Categoria::Filtro => "Filtro",
            Categoria::Comic => "Cómic",
            Categoria::Vista => "Vista",
            Categoria::Herramienta => "Herramientas",
            Categoria::Pincel => "Pincel y color",
            Categoria::Ayuda => "Ayuda",
        }
    }
}

comandos! {
    Nuevo => ("archivo.nuevo", Archivo, "Nuevo…", ic::FILE_PLUS, ["Ctrl+N"], false),
    Abrir => ("archivo.abrir", Archivo, "Abrir…", ic::FOLDER_OPEN, ["Ctrl+O"], false),
    Guardar => ("archivo.guardar", Archivo, "Guardar", ic::FLOPPY_DISK, ["Ctrl+S"], false),
    GuardarComo => ("archivo.guardar_como", Archivo, "Guardar como…", ic::FLOPPY_DISK_BACK, ["Ctrl+Mayús+S"], false),
    ImportarCapa => ("archivo.importar_capa", Archivo, "Importar imagen como capa…", ic::FILE_IMAGE, ["Ctrl+Mayús+O"], false),
    ImportarReferencia => ("archivo.importar_referencia", Archivo, "Añadir imagen de referencia…", ic::IMAGES, [], false),
    ImportarPinceles => ("archivo.importar_pinceles", Archivo, "Importar pinceles…", ic::PAINT_BRUSH, [], false),
    Inicio => ("archivo.inicio", Archivo, "Inicio", ic::HOUSE, [], false),
    ImportarFuente => ("archivo.importar_fuente", Archivo, "Importar fuente…", ic::TEXT_AA, [], false),
    ExportarPng => ("archivo.exportar_png", Archivo, "Exportar como PNG…", ic::EXPORT, ["Ctrl+Mayús+Alt+W"], false),
    ExportarJpg => ("archivo.exportar_jpg", Archivo, "Exportar como JPG…", ic::EXPORT, [], false),
    Salir => ("archivo.salir", Archivo, "Salir", ic::X, ["Ctrl+Q"], false),

    Deshacer => ("edicion.deshacer", Edicion, "Deshacer", ic::ARROW_COUNTER_CLOCKWISE, ["Ctrl+Z"], true),
    Rehacer => ("edicion.rehacer", Edicion, "Rehacer", ic::ARROW_CLOCKWISE, ["Ctrl+Mayús+Z", "Ctrl+Y"], true),
    Cortar => ("edicion.cortar", Edicion, "Cortar", ic::SCISSORS, ["Ctrl+X"], false),
    Copiar => ("edicion.copiar", Edicion, "Copiar", ic::COPY, ["Ctrl+C"], false),
    CopiarCombinado => ("edicion.copiar_combinado", Edicion, "Copiar combinado", ic::STACK, ["Ctrl+Mayús+C"], false),
    Pegar => ("edicion.pegar", Edicion, "Pegar", ic::CLIPBOARD, ["Ctrl+V"], false),
    PegarReferencia => ("edicion.pegar_referencia", Edicion, "Pegar como referencia", ic::PUSH_PIN, ["Ctrl+Mayús+V"], false),
    Borrar => ("edicion.borrar", Edicion, "Borrar contenido", ic::TRASH, ["Supr", "Retroceso"], false),
    RellenarPrincipal => ("edicion.rellenar_principal", Edicion, "Rellenar con el color principal", ic::PAINT_BUCKET, ["Alt+Retroceso", "Alt+Supr"], false),
    RellenarSecundario => ("edicion.rellenar_secundario", Edicion, "Rellenar con el color secundario", ic::PAINT_BUCKET, ["Ctrl+Retroceso", "Ctrl+Supr"], false),
    Transformar => ("edicion.transformar", Edicion, "Transformación libre", ic::BOUNDING_BOX, ["Ctrl+T"], false),
    Preferencias => ("edicion.preferencias", Edicion, "Preferencias…", ic::GEAR, ["Ctrl+K"], false),
    EditarAtajos => ("edicion.atajos", Edicion, "Atajos de teclado…", ic::KEYBOARD, ["Ctrl+Mayús+Alt+K"], false),

    Niveles => ("imagen.niveles", Imagen, "Niveles…", ic::GRAPH, ["Ctrl+L"], false),
    TonoSaturacion => ("imagen.tono_saturacion", Imagen, "Tono/saturación…", ic::DROP_HALF, ["Ctrl+U"], false),
    BalanceColor => ("imagen.balance_color", Imagen, "Equilibrio de color…", ic::SLIDERS_HORIZONTAL, ["Ctrl+B"], false),
    BrilloContraste => ("imagen.brillo_contraste", Imagen, "Brillo/contraste…", ic::SUN_DIM, [], false),
    Desaturar => ("imagen.desaturar", Imagen, "Desaturar", ic::CIRCLE_HALF, ["Ctrl+Mayús+U"], false),
    Invertir => ("imagen.invertir", Imagen, "Invertir", ic::CIRCLE_HALF, ["Ctrl+I"], false),
    Posterizar => ("imagen.posterizar", Imagen, "Posterizar…", ic::SQUARES_FOUR, [], false),
    Umbral => ("imagen.umbral", Imagen, "Umbral…", ic::CIRCLE_HALF, [], false),
    LuminosidadAOpacidad => ("imagen.luminosidad_opacidad", Imagen, "Luminosidad a opacidad (limpiar escaneo)", ic::DROP, [], false),
    Colorear => ("imagen.colorear", Imagen, "Cambiar color de la línea", ic::PALETTE, [], false),
    TamanoImagen => ("imagen.tamano", Imagen, "Tamaño de imagen…", ic::ARROWS_OUT, ["Ctrl+Alt+I"], false),
    TamanoLienzo => ("imagen.lienzo", Imagen, "Tamaño del lienzo…", ic::CORNERS_OUT, ["Ctrl+Alt+C"], false),
    RecortarSeleccion => ("imagen.recortar", Imagen, "Recortar a la selección", ic::CROP, [], false),
    Girar90 => ("imagen.girar90", Imagen, "Girar lienzo 90° a la derecha", ic::ARROW_CLOCKWISE, [], false),
    Girar90Izq => ("imagen.girar90i", Imagen, "Girar lienzo 90° a la izquierda", ic::ARROW_COUNTER_CLOCKWISE, [], false),
    Girar180 => ("imagen.girar180", Imagen, "Girar lienzo 180°", ic::ARROWS_CLOCKWISE, [], false),
    VoltearLienzoH => ("imagen.voltear_h", Imagen, "Voltear lienzo horizontalmente", ic::FLIP_HORIZONTAL, [], false),
    VoltearLienzoV => ("imagen.voltear_v", Imagen, "Voltear lienzo verticalmente", ic::FLIP_VERTICAL, [], false),

    CapaNueva => ("capa.nueva", Capa, "Nueva capa", ic::PLUS, ["Ctrl+Mayús+N"], false),
    CapaCarpeta => ("capa.carpeta", Capa, "Nueva carpeta", ic::FOLDER_PLUS, [], false),
    CapaDuplicar => ("capa.duplicar", Capa, "Duplicar capa", ic::COPY, ["Ctrl+J"], false),
    CapaBorrar => ("capa.borrar", Capa, "Eliminar capa", ic::TRASH, [], false),
    CapaAgrupar => ("capa.agrupar", Capa, "Agrupar en carpeta", ic::FOLDER_SIMPLE, ["Ctrl+G"], false),
    CapaDesagrupar => ("capa.desagrupar", Capa, "Deshacer carpeta", ic::FOLDER_OPEN, ["Ctrl+Mayús+G"], false),
    CapaRecorte => ("capa.recorte", Capa, "Máscara de recorte", ic::ARROW_ELBOW_DOWN_RIGHT, ["Ctrl+Alt+G"], false),
    CapaBloqueoAlfa => ("capa.bloqueo_alfa", Capa, "Bloquear píxeles transparentes", ic::CHECK, ["/"], false),
    CapaBloquear => ("capa.bloquear", Capa, "Bloquear capa", ic::LOCK, [], false),
    CapaReferencia => ("capa.referencia", Capa, "Usar como capa de referencia", ic::PUSH_PIN, [], false),
    CapaFusionarAbajo => ("capa.fusionar_abajo", Capa, "Combinar hacia abajo", ic::ARROW_LINE_DOWN, ["Ctrl+E"], false),
    CapaFusionarVisibles => ("capa.fusionar_visibles", Capa, "Combinar visibles", ic::STACK_SIMPLE, ["Ctrl+Mayús+E"], false),
    CapaAcoplar => ("capa.acoplar", Capa, "Acoplar imagen", ic::STACK_SIMPLE, [], false),
    CapaSubir => ("capa.subir", Capa, "Subir capa", ic::ARROW_UP, ["Ctrl+]"], true),
    CapaBajar => ("capa.bajar", Capa, "Bajar capa", ic::ARROW_DOWN, ["Ctrl+["], true),
    CapaAlFrente => ("capa.frente", Capa, "Traer al frente", ic::CARET_UP, ["Ctrl+Mayús+]"], false),
    CapaAlFondo => ("capa.fondo", Capa, "Enviar al fondo", ic::CARET_DOWN, ["Ctrl+Mayús+["], false),
    CapaArriba => ("capa.activar_arriba", Capa, "Seleccionar capa superior", ic::CARET_UP, ["Alt+]"], true),
    CapaAbajo => ("capa.activar_abajo", Capa, "Seleccionar capa inferior", ic::CARET_DOWN, ["Alt+["], true),
    CapaVoltearH => ("capa.voltear_h", Capa, "Voltear capa horizontalmente", ic::FLIP_HORIZONTAL, [], false),
    CapaVoltearV => ("capa.voltear_v", Capa, "Voltear capa verticalmente", ic::FLIP_VERTICAL, [], false),
    CapaPropiedades => ("capa.propiedades", Capa, "Propiedades de capa…", ic::SLIDERS, [], false),
    RasterizarTexto => ("capa.rasterizar", Capa, "Rasterizar texto", ic::TEXT_AA, [], false),

    SelTodo => ("seleccion.todo", Seleccion, "Seleccionar todo", ic::SELECTION_ALL, ["Ctrl+A"], false),
    SelNada => ("seleccion.nada", Seleccion, "Deseleccionar", ic::SELECTION_SLASH, ["Ctrl+D"], false),
    SelReseleccionar => ("seleccion.reseleccionar", Seleccion, "Volver a seleccionar", ic::SELECTION, ["Ctrl+Mayús+D"], false),
    SelInvertir => ("seleccion.invertir", Seleccion, "Invertir selección", ic::SELECTION_INVERSE, ["Ctrl+Mayús+I"], false),
    SelDeCapa => ("seleccion.de_capa", Seleccion, "Seleccionar contenido de la capa", ic::SELECTION_BACKGROUND, [], false),
    SelExpandir => ("seleccion.expandir", Seleccion, "Expandir selección…", ic::ARROWS_OUT, [], false),
    SelContraer => ("seleccion.contraer", Seleccion, "Contraer selección…", ic::ARROWS_IN, [], false),
    SelCalar => ("seleccion.calar", Seleccion, "Suavizar borde (calar)…", ic::FEATHER, ["Mayús+F6"], false),

    Desenfoque => ("filtro.desenfoque", Filtro, "Desenfoque gaussiano…", ic::DROP_SIMPLE, [], false),
    Enfocar => ("filtro.enfocar", Filtro, "Máscara de enfoque…", ic::APERTURE, [], false),
    Ruido => ("filtro.ruido", Filtro, "Añadir ruido…", ic::SPARKLE, [], false),
    Mosaico => ("filtro.mosaico", Filtro, "Mosaico…", ic::GRID_FOUR, [], false),
    NuevaTrama => ("comic.trama", Comic, "Trama…", ic::GRID_FOUR, ["Ctrl+Alt+T"], false),
    LineasConcentracion => ("comic.concentracion", Comic, "Líneas de concentración…", ic::SUN, [], false),
    LineasVelocidad => ("comic.velocidad", Comic, "Líneas de velocidad…", ic::ROWS, [], false),
    Vinetas => ("comic.vinetas", Comic, "Viñetas…", ic::LAYOUT, [], false),
    VerGuias => ("comic.ver_guias", Comic, "Mostrar guías de página", ic::FRAME_CORNERS, ["Ctrl+;"], false),
    QuitarGuias => ("comic.quitar_guias", Comic, "Quitar guías de página", ic::X, [], false),
    PanelComic => ("comic.panel", Comic, "Panel Manga y cómic", ic::SIDEBAR_SIMPLE, ["F7"], false),
    RepetirFiltro => ("filtro.repetir", Filtro, "Repetir último filtro", ic::ARROWS_CLOCKWISE, ["Ctrl+Alt+F"], false),

    Acercar => ("vista.acercar", Vista, "Acercar", ic::MAGNIFYING_GLASS_PLUS, ["Ctrl+=", "Ctrl++", "+"], true),
    Alejar => ("vista.alejar", Vista, "Alejar", ic::MAGNIFYING_GLASS_MINUS, ["Ctrl+-", "-"], true),
    Ajustar => ("vista.ajustar", Vista, "Ajustar a la pantalla", ic::FRAME_CORNERS, ["Ctrl+0"], false),
    TamanoReal => ("vista.100", Vista, "Tamaño real (100 %)", ic::MAGNIFYING_GLASS, ["Ctrl+1", "Ctrl+Alt+0"], false),
    Espejo => ("vista.espejo", Vista, "Espejo horizontal de la vista", ic::FLIP_HORIZONTAL, ["Ctrl+Mayús+M"], false),
    Simetria => ("pincel.simetria", Pincel, "Simetría vertical del pincel", ic::FLIP_HORIZONTAL, ["Mayús+M"], false),
    GirarVistaIzq => ("vista.girar_izq", Vista, "Girar vista a la izquierda", ic::ARROW_COUNTER_CLOCKWISE, ["Ctrl+Alt+Izquierda"], true),
    GirarVistaDer => ("vista.girar_der", Vista, "Girar vista a la derecha", ic::ARROW_CLOCKWISE, ["Ctrl+Alt+Derecha"], true),
    Enderezar => ("vista.enderezar", Vista, "Restablecer giro", ic::COMPASS, ["Mayús+R"], false),
    Paneles => ("vista.paneles", Vista, "Mostrar u ocultar paneles", ic::SIDEBAR, ["Tab"], false),
    PantallaCompleta => ("vista.pantalla_completa", Vista, "Pantalla completa", ic::CORNERS_OUT, ["F11", "F"], false),
    VerReferencias => ("vista.referencias", Vista, "Ventana de referencias", ic::IMAGES, [], false),
    Depuracion => ("vista.depuracion", Vista, "Panel de rendimiento", ic::LIGHTNING, ["F12"], false),

    HMover => ("herramienta.mover", Herramienta, "Mover", ic::ARROWS_OUT_CARDINAL, ["V"], false),
    HMarco => ("herramienta.marco", Herramienta, "Selección rectangular / elíptica", ic::RECTANGLE_DASHED, ["M"], false),
    HLazo => ("herramienta.lazo", Herramienta, "Lazo / lazo poligonal", ic::LASSO, ["L"], false),
    HVarita => ("herramienta.varita", Herramienta, "Varita mágica", ic::MAGIC_WAND, ["W"], false),
    HPincel => ("herramienta.pincel", Herramienta, "Pincel", ic::PAINT_BRUSH, ["B"], false),
    HBorrador => ("herramienta.borrador", Herramienta, "Borrador", ic::ERASER, ["E"], false),
    HRelleno => ("herramienta.relleno", Herramienta, "Bote de pintura", ic::PAINT_BUCKET, ["G"], false),
    HDegradado => ("herramienta.degradado", Herramienta, "Degradado", ic::GRADIENT, ["Mayús+G"], false),
    HCuentagotas => ("herramienta.cuentagotas", Herramienta, "Cuentagotas", ic::EYEDROPPER, ["I"], false),
    HMano => ("herramienta.mano", Herramienta, "Mano", ic::HAND, ["H"], false),
    HLupa => ("herramienta.lupa", Herramienta, "Lupa", ic::MAGNIFYING_GLASS, ["Z"], false),
    HGirar => ("herramienta.girar", Herramienta, "Girar vista", ic::COMPASS, ["R"], false),
    HPluma => ("herramienta.pluma", Herramienta, "Pluma (trazados)", ic::BEZIER_CURVE, ["P"], false),
    HMesa => ("herramienta.mesa", Herramienta, "Mesa de trabajo", ic::PICTURE_IN_PICTURE, ["Mayús+V"], false),
    HTexto => ("herramienta.texto", Herramienta, "Texto", ic::TEXT_T, ["T"], false),
    HRecortar => ("herramienta.recortar", Herramienta, "Recortar", ic::CROP, ["C"], false),

    PincelMenor => ("pincel.menor", Pincel, "Reducir tamaño del pincel", ic::MINUS_CIRCLE, ["["], true),
    PincelMayor => ("pincel.mayor", Pincel, "Aumentar tamaño del pincel", ic::PLUS_CIRCLE, ["]"], true),
    DurezaMenor => ("pincel.dureza_menor", Pincel, "Reducir dureza", ic::CIRCLE_DASHED, ["Mayús+["], true),
    DurezaMayor => ("pincel.dureza_mayor", Pincel, "Aumentar dureza", ic::CIRCLE, ["Mayús+]"], true),
    PincelAnterior => ("pincel.anterior", Pincel, "Pincel anterior", ic::CARET_LEFT, [","], false),
    PincelSiguiente => ("pincel.siguiente", Pincel, "Pincel siguiente", ic::CARET_RIGHT, ["."], false),
    EditorPincel => ("pincel.editor", Pincel, "Ajustes del pincel…", ic::SLIDERS, ["F5"], false),
    ColoresDefecto => ("color.defecto", Pincel, "Colores por defecto (negro y blanco)", ic::SWATCHES, ["D"], false),
    IntercambiarColores => ("color.intercambiar", Pincel, "Intercambiar colores", ic::ARROWS_LEFT_RIGHT, ["X"], false),
    MasClaro => ("color.claro", Pincel, "Color un poco más claro", ic::SUN, [], true),
    MasOscuro => ("color.oscuro", Pincel, "Color un poco más oscuro", ic::MOON, [], true),

    VerAtajos => ("ayuda.atajos", Ayuda, "Lista de atajos", ic::KEYBOARD, ["F1"], false),
    BuscarActualizaciones => ("ayuda.actualizar", Ayuda, "Buscar actualizaciones…", ic::ROCKET_LAUNCH, [], false),
    Acerca => ("ayuda.acerca", Ayuda, "Acerca de Inkora", ic::INFO, [], false),
}

/// Atajos en uso: los de fábrica con los cambios del usuario.
#[derive(Clone, Default)]
pub struct Atajos {
    por_comando: BTreeMap<&'static str, Vec<Atajo>>,
}

impl Atajos {
    pub fn new(cambios: &BTreeMap<String, Vec<String>>) -> Self {
        let mut por_comando = BTreeMap::new();
        for &c in Comando::TODOS {
            let lista: Vec<Atajo> = match cambios.get(c.id()) {
                Some(v) => v.iter().filter_map(|s| Atajo::leer(s)).collect(),
                None => c
                    .atajos_fabrica()
                    .iter()
                    .filter_map(|s| Atajo::leer(s))
                    .collect(),
            };
            por_comando.insert(c.id(), lista);
        }
        Self { por_comando }
    }

    pub fn de(&self, c: Comando) -> &[Atajo] {
        self.por_comando.get(c.id()).map_or(&[], |v| v.as_slice())
    }

    /// Texto del primer atajo, para los menús.
    pub fn texto(&self, c: Comando) -> String {
        self.de(c).first().map(Atajo::texto).unwrap_or_default()
    }

    pub fn buscar(&self, a: &Atajo) -> Option<Comando> {
        Comando::TODOS
            .iter()
            .copied()
            .find(|c| self.de(*c).contains(a))
    }

    /// Cambios respecto a los de fábrica, para guardarlos.
    pub fn cambios(&self) -> BTreeMap<String, Vec<String>> {
        let mut m = BTreeMap::new();
        for &c in Comando::TODOS {
            let fabrica: Vec<Atajo> = c
                .atajos_fabrica()
                .iter()
                .filter_map(|s| Atajo::leer(s))
                .collect();
            let ahora = self.de(c);
            if ahora != fabrica.as_slice() {
                m.insert(c.id().to_string(), ahora.iter().map(Atajo::texto).collect());
            }
        }
        m
    }

    pub fn poner(&mut self, c: Comando, lista: Vec<Atajo>) {
        self.por_comando.insert(c.id(), lista);
    }

    /// Quita el atajo de cualquier otro comando que lo use.
    pub fn liberar(&mut self, a: &Atajo) -> Option<Comando> {
        let mut quitado = None;
        for &c in Comando::TODOS {
            if let Some(v) = self.por_comando.get_mut(c.id())
                && let Some(i) = v.iter().position(|x| x == a)
            {
                v.remove(i);
                quitado = Some(c);
            }
        }
        quitado
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todos_los_atajos_de_fabrica_se_leen_y_no_chocan() {
        let a = Atajos::new(&BTreeMap::new());
        let mut vistos: BTreeMap<String, &str> = BTreeMap::new();
        for &c in Comando::TODOS {
            assert_eq!(a.de(c).len(), c.atajos_fabrica().len(), "{}", c.id());
            for at in a.de(c) {
                if let Some(otro) = vistos.insert(at.texto(), c.id()) {
                    panic!("{} repetido en {} y {}", at.texto(), otro, c.id());
                }
            }
        }
        let mut ids: Vec<&str> = Comando::TODOS.iter().map(|c| c.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), Comando::TODOS.len());
    }

    #[test]
    fn lee_y_escribe() {
        for s in [
            "Ctrl+Mayús+S",
            "Alt+Retroceso",
            "[",
            "Ctrl++",
            "Ctrl+-",
            "F11",
            "/",
        ] {
            let a = Atajo::leer(s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!(Atajo::leer(&a.texto()), Some(a), "{s} → {}", a.texto());
        }
        assert!(Atajo::leer("Hiper+K").is_none());
    }

    #[test]
    fn cambios_se_guardan() {
        let mut a = Atajos::new(&BTreeMap::new());
        a.poner(Comando::CapaNueva, vec![Atajo::leer("Ctrl+Alt+N").unwrap()]);
        let c = a.cambios();
        assert_eq!(c.len(), 1);
        let b = Atajos::new(&c);
        assert_eq!(b.texto(Comando::CapaNueva), "Ctrl+Alt+N");
        assert_eq!(
            b.buscar(&Atajo::leer("Ctrl+S").unwrap()),
            Some(Comando::Guardar)
        );
    }
}
