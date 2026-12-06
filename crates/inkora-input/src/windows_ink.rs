//! Lápiz en Windows mediante la API de punteros (`WM_POINTER`), la que usa
//! Windows Ink. Funciona con Wacom, Huion, XP-Pen y Surface siempre que el
//! controlador tenga Windows Ink activado.

use std::mem::{size_of, zeroed};
use std::sync::{Arc, Mutex, OnceLock};

use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_sys::Win32::UI::Controls::{
    FEEDBACK_PEN_BARRELVISUALIZATION, FEEDBACK_PEN_DOUBLETAP, FEEDBACK_PEN_PRESSANDHOLD,
    FEEDBACK_PEN_RIGHTTAP, FEEDBACK_PEN_TAP, SetWindowFeedbackSetting,
};
use windows_sys::Win32::UI::Input::Pointer::{
    GetPointerDeviceRects, GetPointerPenInfo, GetPointerPenInfoHistory, GetPointerType,
    POINTER_FLAG_CANCELED, POINTER_FLAG_DOWN, POINTER_FLAG_INCONTACT, POINTER_FLAG_UP,
    POINTER_PEN_INFO,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PEN_FLAG_BARREL, PEN_FLAG_ERASER, PEN_FLAG_INVERTED, PEN_MASK_PRESSURE, PEN_MASK_ROTATION,
    PEN_MASK_TILT_X, PEN_MASK_TILT_Y, POINTER_INPUT_TYPE, PT_PEN, RemovePropW, SetPropW,
    WM_NCDESTROY, WM_POINTERCAPTURECHANGED, WM_POINTERDOWN, WM_POINTERLEAVE, WM_POINTERUP,
    WM_POINTERUPDATE,
};
use windows_sys::core::BOOL;

use crate::{PenPhase, PenSample, PointerKind};

const SUBCLASS_ID: usize = 0x494E_4B4F; // "INKO"
const WM_TABLET_QUERYSYSTEMGESTURESTATUS: u32 = 0x02CC;

// Banderas de `WM_TABLET_QUERYSYSTEMGESTURESTATUS`: sin «mantener pulsado = clic
// derecho», sin ondas al tocar, sin gestos rápidos (flicks).
const TABLET_DISABLE_PRESSANDHOLD: u32 = 0x0000_0001;
const TABLET_DISABLE_PENTAPFEEDBACK: u32 = 0x0000_0008;
const TABLET_DISABLE_PENBARRELFEEDBACK: u32 = 0x0000_0010;
const TABLET_DISABLE_FLICKS: u32 = 0x0001_0000;
const TABLET_DISABLE_FLICKFALLBACKKEYS: u32 = 0x0010_0000;
const TABLET_FLAGS: u32 = TABLET_DISABLE_PRESSANDHOLD
    | TABLET_DISABLE_PENTAPFEEDBACK
    | TABLET_DISABLE_PENBARRELFEEDBACK
    | TABLET_DISABLE_FLICKS
    | TABLET_DISABLE_FLICKFALLBACKKEYS;

/// Nombre de la propiedad de ventana que consulta el servicio de lápiz de Windows.
const PEN_SERVICE_PROP: &str = "MicrosoftTabletPenServiceProperty";

type WakeFn = Box<dyn Fn() + Send>;

struct Shared {
    queue: Vec<PenSample>,
    scratch: Vec<POINTER_PEN_INFO>,
    /// (dispositivo, rectángulo del dispositivo en HIMETRIC, rectángulo de pantalla en píxeles)
    device_rects: Vec<(usize, RECT, RECT)>,
    pen_down: bool,
    last: Option<PenSample>,
    wake: Option<WakeFn>,
    /// Número total de muestras recibidas (para el panel de depuración).
    received: u64,
}

// SAFETY: `POINTER_PEN_INFO` lleva `HANDLE`s (punteros crudos) que aquí solo
// son identificadores del dispositivo copiados como datos: nunca se
// desreferencian. El resto de campos ya es `Send`, y el acceso va siempre
// tras el `Mutex`.
unsafe impl Send for Shared {}

/// Enganche del lápiz a una ventana. Al soltarlo se retira la subclase.
pub struct PenInput {
    hwnd: HWND,
    shared: Arc<Mutex<Shared>>,
    refdata: *const Mutex<Shared>,
}

impl PenInput {
    /// Engancha la entrada del lápiz a `hwnd` (la ventana de winit).
    ///
    /// # Safety
    /// `hwnd` debe ser una ventana válida creada en el hilo actual, y este
    /// `PenInput` debe soltarse en el mismo hilo antes de destruir la ventana
    /// (si la ventana se destruye antes, la subclase se retira sola en
    /// `WM_NCDESTROY`).
    pub unsafe fn install(hwnd: isize) -> Option<Self> {
        let hwnd = hwnd as HWND;
        let shared = Arc::new(Mutex::new(Shared {
            queue: Vec::with_capacity(256),
            scratch: Vec::with_capacity(64),
            device_rects: Vec::new(),
            pen_down: false,
            last: None,
            wake: None,
            received: 0,
        }));
        let refdata = Arc::into_raw(shared.clone());
        // SAFETY: la ventana es válida (contrato de la función) y `refdata`
        // vive mientras dure la subclase.
        let ok =
            unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, refdata as usize) };
        if ok == 0 {
            // SAFETY: recuperamos la referencia que acabamos de filtrar.
            unsafe { drop(Arc::from_raw(refdata)) };
            log::error!("No se pudo enganchar la entrada del lápiz a la ventana");
            return None;
        }
        unsafe { disable_windows_ink_feedback(hwnd) };
        log::info!("Entrada de lápiz (Windows Ink) enganchada");
        Some(Self {
            hwnd,
            shared,
            refdata,
        })
    }

    /// Función a la que se llama, desde el hilo de la ventana, cada vez que
    /// llegan muestras nuevas (por ejemplo, `window.request_redraw()`).
    pub fn set_wake(&self, wake: impl Fn() + Send + 'static) {
        self.shared.lock().unwrap().wake = Some(Box::new(wake));
    }

    /// Mueve a `out` todas las muestras pendientes, de la más antigua a la más nueva.
    pub fn drain(&self, out: &mut Vec<PenSample>) {
        let mut s = self.shared.lock().unwrap();
        out.append(&mut s.queue);
    }

    /// Hay muestras pendientes de leer.
    pub fn has_pending(&self) -> bool {
        !self.shared.lock().unwrap().queue.is_empty()
    }

    /// Última muestra recibida del lápiz (aunque ya se haya leído).
    pub fn last_sample(&self) -> Option<PenSample> {
        self.shared.lock().unwrap().last
    }

    /// Muestras recibidas desde el arranque.
    pub fn received(&self) -> u64 {
        self.shared.lock().unwrap().received
    }
}

impl Drop for PenInput {
    fn drop(&mut self) {
        // SAFETY: mismo hilo y misma ventana que en `install`. Si la ventana ya
        // no existe, la llamada falla sin efectos.
        unsafe {
            RemoveWindowSubclass(self.hwnd, Some(subclass_proc), SUBCLASS_ID);
            let name = wide(PEN_SERVICE_PROP);
            RemovePropW(self.hwnd, name.as_ptr());
            drop(Arc::from_raw(self.refdata));
        }
    }
}

unsafe fn disable_windows_ink_feedback(hwnd: HWND) {
    let off: BOOL = 0;
    for feedback in [
        FEEDBACK_PEN_BARRELVISUALIZATION,
        FEEDBACK_PEN_TAP,
        FEEDBACK_PEN_DOUBLETAP,
        FEEDBACK_PEN_PRESSANDHOLD,
        FEEDBACK_PEN_RIGHTTAP,
    ] {
        // SAFETY: puntero a un BOOL válido durante la llamada.
        unsafe {
            SetWindowFeedbackSetting(
                hwnd,
                feedback,
                0,
                size_of::<BOOL>() as u32,
                (&off as *const BOOL).cast(),
            )
        };
    }
    let name = wide(PEN_SERVICE_PROP);
    // SAFETY: cadena terminada en cero; el valor es un entero, no un puntero.
    unsafe { SetPropW(hwnd, name.as_ptr(), TABLET_FLAGS as usize as HANDLE) };
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    refdata: usize,
) -> LRESULT {
    match msg {
        WM_POINTERDOWN
        | WM_POINTERUPDATE
        | WM_POINTERUP
        | WM_POINTERLEAVE
        | WM_POINTERCAPTURECHANGED => {
            let pointer_id = (wparam & 0xFFFF) as u32;
            let mut ty: POINTER_INPUT_TYPE = 0;
            // SAFETY: puntero válido a la variable local.
            let is_pen = unsafe { GetPointerType(pointer_id, &mut ty) } != 0 && ty == PT_PEN;
            if is_pen {
                // SAFETY: `refdata` apunta al `Mutex<Shared>` que mantiene vivo `PenInput`.
                let shared = unsafe { &*(refdata as *const Mutex<Shared>) };
                unsafe { handle_pen(hwnd, msg, pointer_id, shared) };
                // Mensaje atendido: Windows no lo convierte en eventos de ratón y
                // winit no lo transforma en un evento táctil.
                return 0;
            }
        }
        WM_TABLET_QUERYSYSTEMGESTURESTATUS => return TABLET_FLAGS as LRESULT,
        WM_NCDESTROY => {
            // SAFETY: retirar nuestra propia subclase de esta ventana.
            unsafe { RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID) };
        }
        _ => {}
    }
    // SAFETY: reenviar al procedimiento de ventana original (winit).
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

unsafe fn handle_pen(hwnd: HWND, msg: u32, pointer_id: u32, shared: &Mutex<Shared>) {
    let mut guard = shared.lock().unwrap();
    let s = &mut *guard;

    let mut origin = POINT { x: 0, y: 0 };
    // SAFETY: ventana válida y puntero a variable local.
    unsafe { ClientToScreen(hwnd, &mut origin) };

    if msg == WM_POINTERCAPTURECHANGED || msg == WM_POINTERLEAVE {
        if let Some(mut last) = s.last {
            last.phase = if msg == WM_POINTERCAPTURECHANGED && s.pen_down {
                PenPhase::Cancel
            } else {
                PenPhase::Leave
            };
            last.pressure = 0.0;
            last.time_us = qpc_to_us(qpc_now());
            s.pen_down = false;
            s.queue.push(last);
            s.last = Some(last);
        }
        drop(guard);
        wake(shared);
        return;
    }

    // SAFETY: estructuras C sin invariantes; se rellenan con la API.
    let mut info: POINTER_PEN_INFO = unsafe { zeroed() };
    if unsafe { GetPointerPenInfo(pointer_id, &mut info) } == 0 {
        return;
    }

    // Historial completo: el sistema agrupa varias muestras por mensaje y
    // sin él los trazos rápidos saldrían como polígonos.
    let wanted = info.pointerInfo.historyCount.max(1);
    s.scratch.clear();
    s.scratch.resize(wanted as usize, unsafe { zeroed() });
    let mut count = wanted;
    let ok = unsafe { GetPointerPenInfoHistory(pointer_id, &mut count, s.scratch.as_mut_ptr()) };
    if ok == 0 || count == 0 {
        s.scratch.clear();
        s.scratch.push(info);
        count = 1;
    }
    let count = (count as usize).min(s.scratch.len());

    if msg == WM_POINTERDOWN {
        // El monitor o el mapeo de la tableta pueden haber cambiado.
        s.device_rects.clear();
    }

    // El historial viene de la más reciente a la más antigua.
    for i in (0..count).rev() {
        let e = s.scratch[i];
        let (x, y) = unsafe { to_client(&e, origin, &mut s.device_rects) };
        let flags = e.pointerInfo.pointerFlags;
        let mut phase = if flags & POINTER_FLAG_CANCELED != 0 {
            PenPhase::Cancel
        } else if flags & POINTER_FLAG_DOWN != 0 {
            PenPhase::Down
        } else if flags & POINTER_FLAG_UP != 0 {
            PenPhase::Up
        } else if flags & POINTER_FLAG_INCONTACT != 0 {
            PenPhase::Move
        } else {
            PenPhase::Hover
        };
        // Coherencia: nunca un movimiento sin pulsación previa ni dos pulsaciones seguidas.
        phase = match (phase, s.pen_down) {
            (PenPhase::Move, false) => PenPhase::Down,
            (PenPhase::Down, true) => PenPhase::Move,
            (PenPhase::Up | PenPhase::Cancel, false) => PenPhase::Hover,
            (p, _) => p,
        };
        s.pen_down = matches!(phase, PenPhase::Down | PenPhase::Move);

        let mask = e.penMask;
        let contact = s.pen_down;
        let pressure = if !contact {
            0.0
        } else if mask & PEN_MASK_PRESSURE != 0 {
            (e.pressure as f32 / 1024.0).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let qpc = if e.pointerInfo.PerformanceCount != 0 {
            e.pointerInfo.PerformanceCount as i64
        } else {
            qpc_now()
        };
        let sample = PenSample {
            x,
            y,
            pressure,
            tilt_x: if mask & PEN_MASK_TILT_X != 0 {
                e.tiltX as f32
            } else {
                0.0
            },
            tilt_y: if mask & PEN_MASK_TILT_Y != 0 {
                e.tiltY as f32
            } else {
                0.0
            },
            rotation: if mask & PEN_MASK_ROTATION != 0 {
                e.rotation as f32
            } else {
                0.0
            },
            time_us: qpc_to_us(qpc),
            kind: PointerKind::Pen,
            phase,
            eraser: e.penFlags & (PEN_FLAG_INVERTED | PEN_FLAG_ERASER) != 0,
            barrel: e.penFlags & PEN_FLAG_BARREL != 0,
        };
        s.queue.push(sample);
        s.last = Some(sample);
        s.received += 1;
    }
    drop(guard);
    wake(shared);
}

fn wake(shared: &Mutex<Shared>) {
    // Se saca la función para no llamarla con el candado tomado.
    let w = shared.lock().unwrap().wake.take();
    if let Some(w) = w {
        w();
        let mut s = shared.lock().unwrap();
        if s.wake.is_none() {
            s.wake = Some(w);
        }
    }
}

/// Posición con precisión subpíxel: la coordenada HIMETRIC del lápiz se
/// proyecta sobre el rectángulo de pantalla al que está mapeada la tableta.
unsafe fn to_client(
    e: &POINTER_PEN_INFO,
    origin: POINT,
    cache: &mut Vec<(usize, RECT, RECT)>,
) -> (f64, f64) {
    let p = e.pointerInfo.ptPixelLocation;
    let (mut x, mut y) = (p.x as f64, p.y as f64);
    let dev = e.pointerInfo.sourceDevice as usize;
    let rects = match cache.iter().find(|(d, _, _)| *d == dev) {
        Some(&(_, r, s)) => Some((r, s)),
        None => {
            // SAFETY: estructuras locales que rellena la API.
            let mut r: RECT = unsafe { zeroed() };
            let mut s: RECT = unsafe { zeroed() };
            if unsafe { GetPointerDeviceRects(e.pointerInfo.sourceDevice, &mut r, &mut s) } != 0 {
                cache.push((dev, r, s));
                Some((r, s))
            } else {
                None
            }
        }
    };
    if let Some((r, s)) = rects {
        let dw = (r.right - r.left) as f64;
        let dh = (r.bottom - r.top) as f64;
        let sw = (s.right - s.left) as f64;
        let sh = (s.bottom - s.top) as f64;
        if dw > 0.0 && dh > 0.0 {
            let h = e.pointerInfo.ptHimetricLocation;
            let hx = s.left as f64 + (h.x - r.left) as f64 * sw / dw;
            let hy = s.top as f64 + (h.y - r.top) as f64 * sh / dh;
            // Solo si coincide con la posición entera: con mapeos raros
            // (varios monitores, área parcial) nos quedamos con la del sistema.
            if (hx - x).abs() < 1.5 && (hy - y).abs() < 1.5 {
                x = hx;
                y = hy;
            }
        }
    }
    (x - origin.x as f64, y - origin.y as f64)
}

pub(crate) fn qpc_now() -> i64 {
    let mut t = 0i64;
    // SAFETY: puntero a variable local.
    unsafe { QueryPerformanceCounter(&mut t) };
    t
}

pub(crate) fn qpc_to_us(t: i64) -> u64 {
    static FREQ: OnceLock<i64> = OnceLock::new();
    let f = *FREQ.get_or_init(|| {
        let mut f = 0i64;
        // SAFETY: puntero a variable local.
        unsafe { QueryPerformanceFrequency(&mut f) };
        f.max(1)
    });
    ((t as i128 * 1_000_000) / f as i128) as u64
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
