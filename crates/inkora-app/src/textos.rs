//! Todos los textos visibles de la interfaz, en un único sitio.

// Es un catálogo: puede haber textos preparados para pantallas que aún no los usan.
#![allow(dead_code)]

pub const NOMBRE_APP: &str = "Inkora";

// Panel de depuración (F12)
pub const DEP_TITULO: &str = "Depuración";
pub const DEP_RENDIMIENTO: &str = "Rendimiento";
pub const DEP_FOTOGRAMA: &str = "Fotograma";
pub const DEP_LATENCIA: &str = "Latencia entrada → presentación";
pub const DEP_LATENCIA_MEDIA: &str = "media";
pub const DEP_LATENCIA_MAX: &str = "máx. (1 s)";
pub const DEP_ARRANQUE: &str = "Arranque hasta el primer fotograma";
pub const DEP_MEMORIA: &str = "Memoria (trabajo / privada)";
pub const DEP_GPU: &str = "GPU";
pub const DEP_LAPIZ: &str = "Lápiz";
pub const DEP_DISPOSITIVO: &str = "Dispositivo";
pub const DEP_PRESION: &str = "Presión";
pub const DEP_INCLINACION: &str = "Inclinación X / Y";
pub const DEP_ROTACION: &str = "Rotación";
pub const DEP_FRECUENCIA: &str = "Muestras por segundo";
pub const DEP_BOTONES: &str = "Goma / botón lateral";
pub const DEP_MUESTRAS: &str = "Muestras recibidas";
pub const DEP_SIN_LAPIZ: &str = "Aún no se ha detectado ningún lápiz";
pub const DEP_LAPIZ_TIPO: &str = "Lápiz (Windows Ink)";
pub const DEP_RATON: &str = "Ratón";
pub const DEP_TACTIL: &str = "Táctil";
pub const SI: &str = "sí";
pub const NO: &str = "no";

pub const ERROR_GPU: &str = "No se pudo iniciar el renderizado. Inkora necesita DirectX 12 \
(o su renderizador por software WARP, incluido en Windows 10 y 11).";

// Herramientas
pub const H_PINCEL: &str = "Pincel";
pub const H_LAPIZ: &str = "Lápiz";
pub const H_BORRADOR: &str = "Borrador";
pub const H_CUENTAGOTAS: &str = "Cuentagotas";
pub const H_MANO: &str = "Mano";
pub const H_LUPA: &str = "Lupa";
pub const H_GIRAR: &str = "Girar vista";
pub const HERRAMIENTAS: &str = "Herramientas";

// Propiedades de la herramienta
pub const P_PUNTAS: &str = "Puntas";
pub const P_REDONDO: &str = "Redondo";
pub const P_TINTA: &str = "Tinta fina";
pub const P_AEROGRAFO: &str = "Aerógrafo";
pub const P_CARBON: &str = "Carbón";
pub const P_PIXEL: &str = "Píxel preciso";
pub const P_GOMA_DURA: &str = "Goma dura";
pub const P_GOMA_SUAVE: &str = "Goma suave";
pub const P_DINAMICA: &str = "Dinámica";
pub const P_GRANO: &str = "Grano del papel";
pub const P_SIMETRIA: &str = "Simetría";
pub const P_SIMETRIA_AYUDA: &str = "Pinta a ambos lados del eje vertical (Mayús+M).";
pub const P_GESTO: &str = "Alt + arrastrar cambia el tamaño en horizontal y la dureza en vertical.";
pub const P_TAMANO: &str = "Tamaño";
pub const P_TAMANO_MIN: &str = "Tamaño mín.";
pub const P_OPACIDAD: &str = "Opacidad";
pub const P_FLUJO: &str = "Flujo";
pub const P_DUREZA: &str = "Dureza";
pub const P_ESPACIADO: &str = "Espaciado";
pub const P_SUAVIZADO: &str = "Suavizado";
pub const P_PRESION: &str = "Presión →";
pub const P_PRESION_TAMANO: &str = "tamaño";
pub const P_PRESION_OPACIDAD: &str = "opacidad";
pub const P_PRESION_FLUJO: &str = "flujo";
pub const P_AYUDA_CUENTAGOTAS: &str =
    "Pulsa en el lienzo para tomar un color (también Alt + clic con cualquier pincel).";
pub const P_AYUDA_MANO: &str =
    "Arrastra para desplazar (también Espacio + arrastrar o botón central).";
pub const P_AYUDA_LUPA: &str =
    "Arrastra arriba/abajo para acercar o alejar (también Ctrl + Espacio + arrastrar o la rueda).";
pub const P_AYUDA_GIRAR: &str =
    "Arrastra para girar la vista (también Mayús + Espacio + arrastrar).";

// Paneles
pub const PANEL_COLOR: &str = "Color";
pub const PANEL_CAPAS: &str = "Capas";
pub const PANEL_HISTORIAL: &str = "Historial";
pub const COLOR_PRINCIPAL: &str = "Principal";
pub const COLOR_SECUNDARIO: &str = "Secundario";
pub const COLOR_INTERCAMBIAR: &str = "Intercambiar (X)";
pub const COLOR_COPIAR: &str = "Copiar";
pub const COLOR_INTERCAMBIAR_AYUDA: &str = "Intercambiar colores (X)";
pub const COLOR_RECIENTES: &str = "Recientes";
pub const COLOR_HEX: &str = "Hex";
pub const CAPA: &str = "Capa";
pub const COPIA: &str = "copia";
pub const CAPA_NUEVA: &str = "Nueva";
pub const CAPA_DUPLICAR: &str = "Duplicar";
pub const CAPA_BORRAR: &str = "Borrar";
pub const CAPA_SUBIR: &str = "Subir";
pub const CAPA_BAJAR: &str = "Bajar";
pub const CAPA_FUSIONAR: &str = "Fusionar abajo";
pub const CAPA_OPACIDAD: &str = "Opacidad";
pub const CAPA_VISIBLE: &str = "Mostrar u ocultar la capa";
pub const CAPA_SUBIR_AYUDA: &str = "Subir la capa";
pub const CAPA_BAJAR_AYUDA: &str = "Bajar la capa";

// Pasos del historial
pub const HIS_TRAZO: &str = "Trazo";
pub const HIS_BORRAR: &str = "Borrado";
pub const HIS_NUEVA_CAPA: &str = "Nueva capa";
pub const HIS_DUPLICAR_CAPA: &str = "Duplicar capa";
pub const HIS_BORRAR_CAPA: &str = "Borrar capa";
pub const HIS_MOVER_CAPA: &str = "Mover capa";
pub const HIS_FUSIONAR: &str = "Fusionar hacia abajo";
pub const HIS_RENOMBRAR: &str = "Renombrar capa";
pub const HIS_VISIBILIDAD: &str = "Visibilidad de capa";
pub const HIS_OPACIDAD: &str = "Opacidad de capa";
pub const HIS_VACIO: &str = "Sin cambios todavía";

// Menús
pub const M_ARCHIVO: &str = "Archivo";
pub const M_NUEVO: &str = "Nuevo…";
pub const M_SALIR: &str = "Salir";
pub const M_EDITAR: &str = "Editar";
pub const M_DESHACER: &str = "Deshacer";
pub const M_REHACER: &str = "Rehacer";
pub const M_CAPA: &str = "Capa";
pub const M_VISTA: &str = "Vista";
pub const M_AJUSTAR: &str = "Ajustar a la ventana";
pub const M_TAMANO_REAL: &str = "Tamaño real (100 %)";
pub const M_ACERCAR: &str = "Acercar";
pub const M_ALEJAR: &str = "Alejar";
pub const M_ESPEJO: &str = "Espejo horizontal";
pub const M_ENDEREZAR: &str = "Restablecer giro";
pub const M_PANELES: &str = "Mostrar paneles";
pub const M_PANTALLA_COMPLETA: &str = "Pantalla completa";
pub const M_DEPURACION: &str = "Panel de depuración";
pub const M_AYUDA: &str = "Ayuda";
pub const M_ACTUALIZAR: &str = "Buscar actualizaciones…";
pub const M_ATAJOS: &str = "Atajos de teclado";
pub const M_ACERCA: &str = "Acerca de Inkora";

// Diálogo de nuevo documento
pub const N_TITULO: &str = "Nuevo documento";
pub const N_ANCHO: &str = "Ancho";
pub const N_ALTO: &str = "Alto";
pub const N_PX: &str = " px";
pub const N_PREAJUSTES: &str = "Preajustes";
pub const N_FONDO: &str = "Fondo";
pub const N_BLANCO: &str = "Blanco";
pub const N_TRANSPARENTE: &str = "Transparente";
pub const N_CREAR: &str = "Crear";
pub const N_CANCELAR: &str = "Cancelar";
pub const N_AVISO_CAMBIOS: &str = "Podrás guardar el dibujo actual antes de crear el nuevo.";

// Barra de estado
pub const E_ZOOM: &str = "Zoom";
pub const E_GIRO: &str = "Giro";
pub const E_ESPEJO: &str = "espejo";
pub const E_DOCUMENTO: &str = "Documento";
pub const E_MEMORIA: &str = "RAM";
pub const E_HISTORIAL: &str = "Historial";

pub const ATAJOS: &[(&str, &str)] = &[
    ("B / P / E", "Pincel / Lápiz / Borrador"),
    ("I / Alt + clic", "Tomar color"),
    (
        "Alt + arrastrar",
        "Izquierda reduce y derecha amplía la punta",
    ),
    (
        "Alt + arrastrar",
        "Arriba suaviza y abajo endurece el borde",
    ),
    ("Esc", "Cancelar el ajuste de punta o cerrar la ayuda"),
    ("H / Z / R", "Mano / Lupa / Girar vista"),
    ("[  ]  o  ,  .", "Reducir / aumentar el tamaño del pincel"),
    ("Mayús + ,  /  .", "Reducir / aumentar la dureza"),
    ("1 a 9 / Mayús + 0", "Opacidad del 10 al 90 % / 100 %"),
    ("D", "Restablecer negro y blanco"),
    ("Mayús + M", "Pintar con simetría vertical"),
    ("Mayús + R", "Restablecer giro"),
    ("Ctrl + Mayús + N / Ctrl + J", "Nueva capa / duplicar capa"),
    ("X", "Intercambiar color principal y secundario"),
    (
        "Espacio + arrastrar",
        "Desplazar (también botón central o botón del lápiz)",
    ),
    ("Ctrl + Espacio + arrastrar", "Zoom"),
    ("Mayús + Espacio + arrastrar", "Girar la vista"),
    ("Rueda", "Zoom hacia el cursor (Mayús + rueda: girar)"),
    ("+ / −", "Acercar / alejar"),
    ("0", "Ajustar a la ventana"),
    ("Ctrl + 1", "Tamaño real (100 %)"),
    ("M", "Espejo horizontal de la vista"),
    ("Ctrl + Z", "Deshacer"),
    ("Ctrl + Mayús + Z / Ctrl + Y", "Rehacer"),
    ("Ctrl + N", "Nuevo documento"),
    ("Ctrl + O", "Abrir"),
    ("Ctrl + S", "Guardar"),
    ("Ctrl + Mayús + S", "Guardar como"),
    ("Ctrl + E", "Exportar como PNG"),
    ("Ctrl + Mayús + E", "Exportar como JPG"),
    ("Ctrl + Mayús + I", "Importar imagen como capa"),
    ("F1", "Mostrar u ocultar los atajos"),
    ("Tab", "Ocultar o mostrar los paneles"),
    ("F11", "Pantalla completa"),
    ("F12", "Panel de depuración"),
];

pub const VERSION: &str = "Versión";
pub const LEMA: &str = "Estudio de ilustración digital ultraligero.";

// Archivos
pub const M_ABRIR: &str = "Abrir…";
pub const M_GUARDAR: &str = "Guardar";
pub const M_GUARDAR_COMO: &str = "Guardar como…";
pub const M_EXPORTAR_PNG: &str = "Exportar como PNG…";
pub const M_EXPORTAR_JPG: &str = "Exportar como JPG…";
pub const M_IMPORTAR: &str = "Importar imagen como capa…";
pub const F_INKORA: &str = "Documento de Inkora";
pub const F_PNG: &str = "Imagen PNG";
pub const F_JPG: &str = "Imagen JPEG";
pub const F_IMAGENES: &str = "Imágenes";
pub const SIN_TITULO: &str = "Sin título";
pub const D_CAMBIOS_TITULO: &str = "Cambios sin guardar";
pub const D_CAMBIOS: &str = "¿Quieres guardar los cambios de «{}» antes de continuar?";
pub const B_GUARDAR: &str = "Guardar";
pub const B_NO_GUARDAR: &str = "No guardar";
pub const B_CANCELAR: &str = "Cancelar";
pub const E_ABRIR: &str = "No se pudo abrir el documento";
pub const E_GUARDAR: &str = "No se pudo guardar el documento";
pub const E_EXPORTAR: &str = "No se pudo exportar la imagen";
pub const E_IMPORTAR: &str = "No se pudo importar la imagen";
pub const HIS_IMPORTAR: &str = "Importar imagen";
pub const R_TITULO: &str = "Recuperar trabajo";
pub const R_DESCRIPCION: &str =
    "Inkora se cerró sin guardar. Estos documentos se pueden recuperar:";
pub const R_RECUPERAR: &str = "Recuperar";
pub const R_DESCARTAR: &str = "Descartar";
pub const R_DESCARTAR_TODO: &str = "Descartar todo";
