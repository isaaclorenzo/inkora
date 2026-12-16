//! Ejecución de los comandos (menús, atajos y botones pasan todos por aquí).

use inkora_core::filters::{Ajuste, Filtro};
use inkora_core::{Afin, MaskOp};

use crate::app::Activa;
use crate::comandos::Comando;
use crate::dialogos::{Dialogo, ModSeleccion};
use crate::herramientas::{FormaMarco, Herramienta, ModoLazo};
use crate::textos as t;

impl Activa {
    /// ¿Tiene sentido el comando ahora? (para atenuarlo en los menús).
    pub(crate) fn habilitado(&self, c: Comando) -> bool {
        use Comando::*;
        if !self.permitido_con_dialogo(c) {
            return false;
        }
        let l = &self.lienzo;
        let d = &l.doc;
        let capa = d.active_layer();
        match c {
            Deshacer => l.historial.can_undo(),
            Rehacer => l.historial.can_redo(),
            SelNada | SelInvertir | SelExpandir | SelContraer | SelCalar | RecortarSeleccion => {
                l.hay_seleccion()
            }
            CapaFusionarAbajo => d.active > 0,
            CapaBorrar => d.layers.len() > 1,
            CapaDesagrupar => capa.is_group(),
            RasterizarTexto => capa.texto.is_some() || l.texto.is_some(),
            QuitarGuias => d.guias.is_some(),
            RepetirFiltro => self.ultimo_filtro.is_some(),
            Niveles | TonoSaturacion | BalanceColor | BrilloContraste | Desaturar | Invertir
            | Posterizar | Umbral | LuminosidadAOpacidad | Colorear | Desenfoque | Enfocar
            | Ruido | Mosaico | Borrar | RellenarPrincipal | RellenarSecundario | Transformar
            | CapaVoltearH | CapaVoltearV | Cortar => !capa.is_group(),
            _ => true,
        }
    }

    /// Los comandos que abren diálogos nativos se dejan para el final del fotograma.
    fn nativo(c: Comando) -> bool {
        use Comando::*;
        matches!(
            c,
            Abrir
                | Guardar
                | GuardarComo
                | ImportarCapa
                | ImportarReferencia
                | ImportarPinceles
                | ImportarFuente
                | ExportarPng
                | ExportarJpg
                | Salir
        )
    }

    /// Con un diálogo abierto solo se permiten comandos que no tocan el
    /// documento ni abren otro diálogo: si no, la vista previa del diálogo
    /// (filtros, tramas, viñetas…) quedaría sobre otra capa o se perdería.
    pub(crate) fn permitido_con_dialogo(&self, c: Comando) -> bool {
        use crate::comandos::Categoria as K;
        self.dialogo.is_none()
            || (matches!(
                c.categoria(),
                K::Vista | K::Herramienta | K::Pincel | K::Ayuda
            ) && !matches!(c, Comando::Preferencias | Comando::EditarAtajos))
    }

    /// Comandos que no tocan el documento: se pueden usar durante una transformación.
    fn no_edita(c: Comando) -> bool {
        use crate::comandos::Categoria as K;
        matches!(
            c.categoria(),
            K::Vista | K::Herramienta | K::Pincel | K::Ayuda
        ) || matches!(c, Comando::Preferencias | Comando::EditarAtajos)
    }

    pub(crate) fn pedir(&mut self, c: Comando) {
        self.accion = Some(c);
        self.window.request_redraw();
    }

    pub(crate) fn ejecutar(&mut self, c: Comando) {
        use Comando::*;
        if self.gesto.is_some() {
            return;
        }
        if !self.permitido_con_dialogo(c) {
            self.lienzo
                .avisar("Cierra el diálogo abierto para seguir editando");
            return;
        }
        if !Self::no_edita(c) {
            // Una transformación pendiente se aplica antes de cualquier otra edición
            // (como en Photoshop al elegir otro comando).
            if self.lienzo.transformacion.is_some() && !matches!(c, Deshacer | Transformar) {
                self.lienzo.aplicar_transformacion();
            }
            if !self.poligono.is_empty() {
                self.poligono.clear();
            }
        }
        if Self::nativo(c) {
            self.pedir(c);
            return;
        }
        self.window.request_redraw();
        let h = &mut self.herramientas;
        match c {
            Inicio => {
                if self.pagina_inicio.abierta {
                    self.cerrar_inicio();
                } else {
                    self.abrir_inicio();
                }
            }
            Nuevo => self.dialogo = Some(Dialogo::nuevo(&self.prefs, &self.lienzo)),
            Deshacer => {
                if self.lienzo.transformacion.is_some() {
                    self.lienzo.cancelar_transformacion();
                } else {
                    self.lienzo.deshacer();
                }
            }
            Rehacer => self.lienzo.rehacer(),
            Cortar => {
                if self.copiar_portapapeles(false) {
                    self.lienzo.borrar_contenido();
                }
            }
            Copiar => {
                self.copiar_portapapeles(false);
            }
            CopiarCombinado => {
                self.copiar_portapapeles(true);
            }
            Pegar => self.pegar_portapapeles(false),
            PegarReferencia => self.pegar_portapapeles(true),
            Borrar => self.lienzo.borrar_contenido(),
            RellenarPrincipal => {
                let c = h.color;
                self.lienzo.rellenar_seleccion(c);
            }
            RellenarSecundario => {
                let c = h.color_secundario;
                self.lienzo.rellenar_seleccion(c);
            }
            Transformar => {
                if self
                    .lienzo
                    .transformacion
                    .as_ref()
                    .is_some_and(|t| t.solo_mover)
                {
                    self.lienzo.aplicar_transformacion();
                }
                self.lienzo.empezar_transformacion(false);
            }
            Preferencias => self.abrir_preferencias(),
            EditarAtajos => self.dialogo = Some(Dialogo::atajos()),

            Niveles => self.abrir_filtro(Filtro::Ajuste(Ajuste::Niveles {
                negro: 0.0,
                blanco: 1.0,
                gamma: 1.0,
                salida_negro: 0.0,
                salida_blanco: 1.0,
            })),
            TonoSaturacion => self.abrir_filtro(Filtro::Ajuste(Ajuste::TonoSaturacion {
                tono: 0.0,
                saturacion: 0.0,
                luminosidad: 0.0,
                colorear: false,
            })),
            BalanceColor => self.abrir_filtro(Filtro::Ajuste(Ajuste::BalanceColor {
                cian_rojo: 0.0,
                magenta_verde: 0.0,
                amarillo_azul: 0.0,
            })),
            BrilloContraste => self.abrir_filtro(Filtro::Ajuste(Ajuste::BrilloContraste {
                brillo: 0.0,
                contraste: 0.0,
            })),
            Posterizar => self.abrir_filtro(Filtro::Ajuste(Ajuste::Posterizar { niveles: 4 })),
            Umbral => self.abrir_filtro(Filtro::Ajuste(Ajuste::Umbral { valor: 0.5 })),
            Desaturar => self.filtro_directo(Filtro::Ajuste(Ajuste::Desaturar), c.nombre()),
            Invertir => self.filtro_directo(Filtro::Ajuste(Ajuste::Invertir), c.nombre()),
            LuminosidadAOpacidad => {
                self.filtro_directo(Filtro::Ajuste(Ajuste::LuminosidadAOpacidad), c.nombre())
            }
            Colorear => {
                let [r, g, b, _] = [h.color.r, h.color.g, h.color.b, 1.0];
                self.filtro_directo(Filtro::Ajuste(Ajuste::Colorear { r, g, b }), c.nombre());
            }
            Desenfoque => self.abrir_filtro(Filtro::Desenfoque { radio: 4.0 }),
            Enfocar => self.abrir_filtro(Filtro::Enfocar {
                cantidad: 0.8,
                radio: 2.0,
            }),
            Ruido => self.abrir_filtro(Filtro::Ruido {
                cantidad: 0.1,
                mono: true,
                semilla: 1,
            }),
            Mosaico => self.abrir_filtro(Filtro::Mosaico { lado: 12 }),
            NuevaTrama => self.abrir_generador(crate::manga_ui::Gen::trama_por_defecto()),
            LineasConcentracion => {
                let g = crate::manga_ui::Gen::concentracion(&self.lienzo);
                self.abrir_generador(g);
            }
            LineasVelocidad => self.abrir_generador(crate::manga_ui::Gen::velocidad()),
            Vinetas => {
                let g = crate::manga_ui::Gen::vinetas(&self.lienzo, 9);
                self.abrir_generador(g);
            }
            VerGuias => self.prefs.ver_guias = !self.prefs.ver_guias,
            QuitarGuias => self.lienzo.poner_guias(None),
            PanelComic => self.prefs.panel_comic = !self.prefs.panel_comic,
            RepetirFiltro => {
                if let Some((f, n)) = self.ultimo_filtro {
                    self.lienzo.aplicar_filtro(&f, n);
                }
            }

            TamanoImagen => self.dialogo = Some(Dialogo::tamano_imagen(&self.lienzo)),
            TamanoLienzo => self.dialogo = Some(Dialogo::tamano_lienzo(&self.lienzo)),
            RecortarSeleccion => self.lienzo.recortar_a_seleccion(),
            Girar90 => self.lienzo.girar_lienzo(1),
            Girar90Izq => self.lienzo.girar_lienzo(3),
            Girar180 => self.lienzo.girar_lienzo(2),
            VoltearLienzoH => self.lienzo.voltear_lienzo(true),
            VoltearLienzoV => self.lienzo.voltear_lienzo(false),

            CapaNueva => self.lienzo.nueva_capa(),
            CapaCarpeta => self.lienzo.nueva_carpeta(),
            CapaDuplicar => self.lienzo.duplicar_capa(),
            CapaBorrar => self.lienzo.borrar_capa(),
            CapaAgrupar => self.lienzo.agrupar(),
            CapaDesagrupar => self.lienzo.desagrupar(),
            CapaRecorte => {
                let i = self.lienzo.doc.active;
                self.lienzo.cambiar_props(i, |p| p.clip = !p.clip);
            }
            CapaBloqueoAlfa => {
                let i = self.lienzo.doc.active;
                self.lienzo
                    .cambiar_props(i, |p| p.lock_alpha = !p.lock_alpha);
            }
            CapaBloquear => {
                let i = self.lienzo.doc.active;
                self.lienzo.cambiar_props(i, |p| p.locked = !p.locked);
            }
            CapaReferencia => {
                let i = self.lienzo.doc.active;
                self.lienzo.cambiar_props(i, |p| p.reference = !p.reference);
            }
            CapaFusionarAbajo => self.lienzo.fusionar_abajo(),
            CapaFusionarVisibles => self.lienzo.fusionar_visibles(false),
            CapaAcoplar => self.lienzo.fusionar_visibles(true),
            CapaSubir => self.lienzo.mover_capa(1),
            CapaBajar => self.lienzo.mover_capa(-1),
            CapaAlFrente => self.lienzo.mover_capa_extremo(true),
            CapaAlFondo => self.lienzo.mover_capa_extremo(false),
            CapaArriba => self.lienzo.activar_vecina(1),
            CapaAbajo => self.lienzo.activar_vecina(-1),
            CapaVoltearH | CapaVoltearV => {
                let (cx, cy) = self.lienzo.centro_contenido();
                let (sx, sy) = if c == CapaVoltearH {
                    (-1.0, 1.0)
                } else {
                    (1.0, -1.0)
                };
                // Centro redondeado al medio píxel para que el volteo sea exacto.
                let (cx, cy) = ((cx * 2.0).round() / 2.0, (cy * 2.0).round() / 2.0);
                let m = Afin::traslacion(cx, cy)
                    .tras(&Afin::escala(sx, sy))
                    .tras(&Afin::traslacion(-cx, -cy));
                self.lienzo.transformar_capa(m, t::HIS_VOLTEAR_CAPA);
            }
            CapaPropiedades => self.dialogo = Some(Dialogo::propiedades(&self.lienzo)),
            RasterizarTexto => {
                self.lienzo.asentar();
                let i = self.lienzo.doc.active;
                if !self.lienzo.rasterizar_texto(i) {
                    self.lienzo.avisar(t::AV_NO_ES_TEXTO);
                }
            }

            SelTodo => self.lienzo.seleccionar_todo(),
            SelNada => self.lienzo.deseleccionar(),
            SelReseleccionar => self.lienzo.reseleccionar(),
            SelInvertir => self.lienzo.invertir_seleccion(),
            SelDeCapa => {
                let op = match (self.mods.shift_key(), self.mods.alt_key()) {
                    (true, true) => MaskOp::Intersect,
                    (true, false) => MaskOp::Add,
                    (false, true) => MaskOp::Subtract,
                    _ => MaskOp::Replace,
                };
                self.lienzo.seleccionar_capa(op);
            }
            SelExpandir => self.abrir_seleccion(ModSeleccion::Expandir),
            SelContraer => self.abrir_seleccion(ModSeleccion::Contraer),
            SelCalar => self.abrir_seleccion(ModSeleccion::Calar),

            Acercar => self.zoom_centro(Some(1.25)),
            Alejar => self.zoom_centro(Some(0.8)),
            Ajustar => self.lienzo.ajustar_vista(),
            TamanoReal => self.zoom_centro(None),
            Espejo => self.alternar_espejo(),
            Simetria => self.lienzo.simetria = !self.lienzo.simetria,
            GirarVistaIzq => self.girar_vista(-15.0),
            GirarVistaDer => self.girar_vista(15.0),
            Enderezar => self.enderezar(),
            Paneles => self.paneles = !self.paneles,
            PantallaCompleta => self.alternar_pantalla_completa(),
            VerReferencias => self.ver_referencias = !self.ver_referencias,
            Depuracion => self.ver_depuracion = !self.ver_depuracion,

            HMover | HMarco | HLazo | HVarita | HPincel | HBorrador | HRelleno | HDegradado
            | HCuentagotas | HMano | HLupa | HGirar | HPluma | HMesa | HTexto | HRecortar => {
                let nueva = match c {
                    HMover => Herramienta::Mover,
                    HMarco => Herramienta::Marco,
                    HLazo => Herramienta::Lazo,
                    HVarita => Herramienta::Varita,
                    HPincel => Herramienta::Pincel,
                    HBorrador => Herramienta::Borrador,
                    HRelleno => Herramienta::Relleno,
                    HDegradado => Herramienta::Degradado,
                    HCuentagotas => Herramienta::Cuentagotas,
                    HMano => Herramienta::Mano,
                    HLupa => Herramienta::Lupa,
                    HPluma => Herramienta::Pluma,
                    HTexto => Herramienta::Texto,
                    HRecortar => Herramienta::Recortar,
                    HMesa => Herramienta::Mesa,
                    _ => Herramienta::GirarVista,
                };
                self.elegir_herramienta(nueva, true);
            }

            PincelMenor => self.cambiar_tamano(1.0 / 1.12),
            PincelMayor => self.cambiar_tamano(1.12),
            DurezaMenor => self.cambiar_dureza(-0.1),
            DurezaMayor => self.cambiar_dureza(0.1),
            PincelAnterior => h.ciclar_pincel(-1),
            PincelSiguiente => h.ciclar_pincel(1),
            EditorPincel => self.editor_pincel = !self.editor_pincel,
            ColoresDefecto => h.colores_defecto(),
            IntercambiarColores => h.intercambiar_colores(),
            MasClaro => h.variar_valor(0.05),
            MasOscuro => h.variar_valor(-0.05),

            VerAtajos => self.ver_atajos = !self.ver_atajos,
            Acerca => self.ver_acerca = true,
            BuscarActualizaciones => {
                let f = self.fuente_actualizaciones();
                self.actualizador.buscar(f, true);
            }

            Abrir | Guardar | GuardarComo | ImportarCapa | ImportarReferencia
            | ImportarPinceles | ImportarFuente | ExportarPng | ExportarJpg | Salir => {
                unreachable!("se piden con `pedir`")
            }
        }
    }

    /// Cambia de herramienta. Pulsar otra vez la tecla de la que ya está activa
    /// alterna su variante (rectángulo/elipse, lazo libre/poligonal).
    pub(crate) fn elegir_herramienta(&mut self, nueva: Herramienta, por_teclado: bool) {
        let h = &mut self.herramientas;
        if por_teclado && h.activa == nueva {
            match nueva {
                Herramienta::Marco => {
                    h.marco = match h.marco {
                        FormaMarco::Rectangulo => FormaMarco::Elipse,
                        FormaMarco::Elipse => FormaMarco::Rectangulo,
                    }
                }
                Herramienta::Lazo => {
                    h.lazo = match h.lazo {
                        ModoLazo::Libre => ModoLazo::Poligonal,
                        ModoLazo::Poligonal => ModoLazo::Libre,
                    }
                }
                _ => {}
            }
        }
        if nueva != Herramienta::Mover
            && self
                .lienzo
                .transformacion
                .as_ref()
                .is_some_and(|t| t.solo_mover)
        {
            self.lienzo.aplicar_transformacion();
        }
        if nueva != Herramienta::Lazo {
            self.poligono.clear();
        }
        if nueva != Herramienta::Texto {
            self.lienzo.confirmar_texto();
        }
        // Al volver a Recortar, el marco empieza cubriendo todo el lienzo.
        if nueva == Herramienta::Recortar && self.herramientas.activa != nueva {
            self.herramientas.recorte.marco = None;
        }
        let h = &mut self.herramientas;
        if h.activa != nueva {
            h.previa = h.activa;
            h.activa = nueva;
        }
    }

    fn abrir_filtro(&mut self, f: Filtro) {
        if self.lienzo.doc.active_layer().is_group() {
            self.lienzo.avisar(t::AV_CARPETA);
            return;
        }
        self.dialogo = Some(Dialogo::filtro(f));
    }

    fn filtro_directo(&mut self, f: Filtro, nombre: &'static str) {
        self.lienzo.aplicar_filtro(&f, nombre);
        self.ultimo_filtro = Some((f, nombre));
    }

    fn abrir_seleccion(&mut self, m: ModSeleccion) {
        if !self.lienzo.hay_seleccion() {
            self.lienzo.avisar(t::AV_SIN_SELECCION);
            return;
        }
        self.dialogo = Some(Dialogo::Seleccion { modo: m, px: 4.0 });
    }

    /// Comandos con diálogo nativo, al final del fotograma.
    pub(crate) fn ejecutar_pendiente(&mut self) {
        let Some(c) = self.accion.take() else {
            return;
        };
        self.lienzo.terminar_trazo();
        self.gesto = None;
        self.captura = crate::app::Captura::Ninguna;
        // Los diálogos nativos se tragan la tecla soltada.
        self.espacio = false;
        use Comando::*;
        match c {
            Abrir => self.accion_abrir(),
            Guardar => {
                self.guardar(false);
            }
            GuardarComo => {
                self.guardar(true);
            }
            ImportarCapa => self.importar_capa(),
            ImportarReferencia => self.importar_referencia(),
            ImportarPinceles => self.importar_pinceles(),
            ImportarFuente => self.importar_fuente(),
            ExportarPng => self.exportar(false),
            ExportarJpg => self.exportar(true),
            Salir => {
                if self.confirmar_cambios() {
                    self.salir = true;
                }
            }
            otro => self.ejecutar(otro),
        }
        self.titulo();
    }
}
