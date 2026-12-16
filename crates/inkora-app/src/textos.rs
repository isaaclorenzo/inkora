//! Todos los textos visibles de la interfaz, en un único sitio.

// Es un catálogo: puede haber textos preparados para pantallas que aún no los usan.
#![allow(dead_code)]

pub const NOMBRE_APP: &str = "Inkora";

// Panel de depuración (F12)
pub const DEP_TITULO: &str = "Depuración";
pub const DEP_RENDIMIENTO: &str = "Rendimiento";
pub const DEP_FOTOGRAMA: &str = "Fotograma";
pub const DEP_LATENCIA: &str = "Latencia (entrada a pantalla)";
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

pub const ERROR_FATAL: &str = "Inkora encontró un error que se repite y tiene que cerrarse.\n\n\
     Tu trabajo está a salvo: al volver a abrir Inkora podrás recuperarlo.";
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
pub const P_TAMANO: &str = "Tamaño";
pub const P_TAMANO_MIN: &str = "Tamaño mín.";
pub const P_OPACIDAD: &str = "Opacidad";
pub const P_FLUJO: &str = "Flujo";
pub const P_DUREZA: &str = "Dureza";
pub const P_ESPACIADO: &str = "Espaciado";
pub const P_ESTABILIZADOR: &str = "Estabilizador";
pub const AYUDA_ESTABILIZADOR: &str = "Estabilizador por tiempo, al estilo de PaintTool SAI: quita el temblor de la mano y, si dejas el lápiz quieto, el trazo termina de llegar a él. Los mangakas suelen entintar entre el 20 y el 50 %.";
pub const P_PRESION: &str = "Con presión";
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
pub const COLOR_PRINCIPAL: &str = "Principal";
pub const COLOR_SECUNDARIO: &str = "Secundario";
pub const COLOR_INTERCAMBIAR: &str = "⇄";
pub const COLOR_INTERCAMBIAR_AYUDA: &str = "Intercambiar colores (X)";
pub const COLOR_RECIENTES: &str = "Recientes";
pub const COLOR_HEX: &str = "Hex";
pub const CAPA: &str = "Capa";
pub const COPIA: &str = "copia";
pub const CAPA_NUEVA: &str = "Nueva";
pub const CAPA_DUPLICAR: &str = "Duplicar";
pub const CAPA_BORRAR: &str = "Borrar";
pub const CAPA_SUBIR: &str = "▲";
pub const CAPA_BAJAR: &str = "▼";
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
pub const N_AVISO_CAMBIOS: &str = "Se perderán los cambios sin guardar del documento actual.";

// Barra de estado
pub const E_ZOOM: &str = "Zoom";
pub const E_GIRO: &str = "Giro";
pub const E_ESPEJO: &str = "espejo";
pub const E_DOCUMENTO: &str = "Documento";
pub const E_MEMORIA: &str = "RAM";
pub const E_HISTORIAL: &str = "Historial";

pub const ATAJOS: &[(&str, &str)] = &[
    ("B / P / E", "Pincel / Lápiz / Borrador"),
    ("I", "Cuentagotas (o Alt mantenido)"),
    ("H / Z / R", "Mano / Lupa / Girar vista"),
    ("[  ]", "Reducir / aumentar el tamaño del pincel"),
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

// Avisos breves
pub const AV_CARPETA: &str = "Selecciona una capa: en una carpeta no se puede pintar.";
pub const AV_BLOQUEADA: &str = "La capa está bloqueada.";
pub const AV_OCULTA: &str = "La capa está oculta: muéstrala para pintar en ella.";
pub const AV_FALLO_EVITADO: &str =
    "Algo falló, pero Inkora siguió abierta. Se guardó una copia de seguridad por si acaso.";
pub const AV_ULTIMA_CAPA: &str = "El documento necesita al menos una capa de dibujo.";
pub const AV_FUSIONAR: &str = "No hay una capa debajo con la que combinar.";
pub const AV_SIN_SELECCION: &str = "No hay ninguna selección.";
pub const AV_NADA_QUE_TRANSFORMAR: &str = "No hay nada que transformar en esta capa.";
pub const AV_PORTAPAPELES_VACIO: &str = "El portapapeles no contiene una imagen.";
pub const AV_COPIADO: &str = "Copiado al portapapeles.";
pub const AV_PINCELES_IMPORTADOS: &str = "Pinceles importados";
pub const AV_GUARDADO: &str = "Guardado";

pub const CARPETA: &str = "Carpeta";
pub const FONDO: &str = "Fondo";
pub const FUSIONADA: &str = "Combinada";
pub const REFERENCIA: &str = "Referencia";

// Más pasos del historial
pub const HIS_NUEVA_CARPETA: &str = "Nueva carpeta";
pub const HIS_AGRUPAR: &str = "Agrupar capas";
pub const HIS_DESAGRUPAR: &str = "Deshacer carpeta";
pub const HIS_FUSION: &str = "Modo de fusión";
pub const HIS_PROPIEDADES: &str = "Propiedades de capa";
pub const HIS_ACOPLAR: &str = "Acoplar imagen";
pub const HIS_FUSIONAR_VISIBLES: &str = "Combinar visibles";
pub const HIS_SELECCION: &str = "Selección";
pub const HIS_DESELECCIONAR: &str = "Deseleccionar";
pub const HIS_RELLENAR: &str = "Rellenar";
pub const HIS_BORRAR_CONTENIDO: &str = "Borrar";
pub const HIS_DEGRADADO: &str = "Degradado";
pub const HIS_PLUMA: &str = "Trazado de pluma";
pub const HIS_MESA: &str = "Mesa de trabajo";
pub const HIS_EXTRAS: &str = "Guías, trazados y mesas";
pub const HIS_PAPEL: &str = "Color del papel";
pub const HIS_TRANSFORMAR: &str = "Transformar";
pub const HIS_MOVER: &str = "Mover";
pub const HIS_TAMANO_IMAGEN: &str = "Tamaño de imagen";
pub const HIS_TAMANO_LIENZO: &str = "Tamaño del lienzo";
pub const HIS_RECORTAR: &str = "Recortar";
pub const HIS_GIRAR_LIENZO: &str = "Girar lienzo";
pub const HIS_VOLTEAR_LIENZO: &str = "Voltear lienzo";
pub const HIS_VOLTEAR_CAPA: &str = "Voltear capa";
pub const HIS_PEGAR: &str = "Pegar";
pub const HIS_CORTAR: &str = "Cortar";
pub const PEGADO: &str = "Pegado";

pub const E_FORMATO: &str = "Inkora no reconoce este tipo de archivo";
pub const E_PINCELES: &str = "No se pudieron importar algunos pinceles";
pub const F_PINCELES: &str = "Pinceles (Photoshop, Krita, Clip Studio, GIMP)";
pub const F_FUENTES: &str = "Fuentes (TTF, OTF)";
pub const F_TODOS: &str = "Todos los archivos";
pub const CAT_IMPORTADOS: &str = "Importados";
pub const AV_EXPORTANDO: &str = "Exportando…";
pub const AV_NADA_QUE_COPIAR: &str = "No hay nada que copiar.";
pub const AV_PINCEL_GUARDADO: &str = "Pincel guardado.";
pub const CREDITOS: &str = "Iconos: Phosphor Icons (licencia MIT).\n\
Pinceles y texturas generados por Inkora; importa los tuyos con Archivo, Importar pinceles.";

/// Gestos del ratón y del lápiz (no se pueden cambiar).
pub const GESTOS: &[(&str, &str)] = &[
    (
        "Espacio + arrastrar",
        "Desplazar la vista (también botón central o botón del lápiz)",
    ),
    ("Ctrl + Espacio + arrastrar", "Zoom"),
    ("Mayús + Espacio + arrastrar", "Girar la vista"),
    ("Rueda", "Zoom hacia el cursor"),
    ("Mayús + rueda", "Girar la vista"),
    ("Alt + rueda", "Tamaño del pincel"),
    ("Alt + clic", "Tomar un color con cualquier pincel"),
    ("Mayús + clic", "Recta desde el último punto pintado"),
    ("1 … 9, 0", "Opacidad del pincel del 10 al 100 %"),
    (
        "Mayús / Alt al seleccionar",
        "Añadir / restar a la selección (las dos: intersecar)",
    ),
    ("Intro / Esc", "Aplicar / cancelar la transformación"),
    (
        "Arrastrar archivos",
        "Imágenes como capa (con Alt, como referencia); .ink se abre; pinceles se instalan",
    ),
];

// ----- Texto ---------------------------------------------------------------
pub const CAPA_TEXTO: &str = "Texto";
pub const HIS_TEXTO: &str = "Texto";
pub const HIS_EDITAR_TEXTO: &str = "Editar texto";
pub const HIS_RASTERIZAR: &str = "Rasterizar texto";
pub const AV_TEXTO_RASTERIZADO: &str = "La capa de texto se ha convertido en píxeles.";
pub const AV_FUENTES_CARGANDO: &str = "Las fuentes aún se están cargando…";
pub const AV_NO_ES_TEXTO: &str = "La capa activa no es de texto.";
