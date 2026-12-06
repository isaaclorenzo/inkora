//! Herramienta de desarrollo: dibuja trazos sintéticos de lápiz (con presión,
//! inclinación y rotación) sobre la ventana de Inkora usando la inyección de
//! punteros de Windows. Sirve para probar toda la cadena de Windows Ink sin
//! una tableta física.
//!
//! Uso: `cargo run -p inkora-input --example penbot -- [trazos] [ms_por_muestra]`
//!
//! Solo actúa si la ventana de Inkora está en primer plano.

#[cfg(windows)]
fn main() {
    imp::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("penbot solo funciona en Windows");
}

#[cfg(windows)]
mod imp {
    use std::mem::zeroed;
    use std::thread::sleep;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::Controls::{
        CreateSyntheticPointerDevice, DestroySyntheticPointerDevice, POINTER_FEEDBACK_DEFAULT,
        POINTER_TYPE_INFO,
    };
    use windows_sys::Win32::UI::Input::Pointer::{
        InjectSyntheticPointerInput, POINTER_FLAG_DOWN, POINTER_FLAG_INCONTACT,
        POINTER_FLAG_INRANGE, POINTER_FLAG_PRIMARY, POINTER_FLAG_UP, POINTER_FLAG_UPDATE,
        POINTER_FLAGS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetForegroundWindow, GetWindowTextW, IsWindowVisible,
        PEN_MASK_PRESSURE, PEN_MASK_ROTATION, PEN_MASK_TILT_X, PEN_MASK_TILT_Y, PT_PEN,
    };

    unsafe extern "system" fn find(hwnd: HWND, lparam: LPARAM) -> i32 {
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), 256) };
        let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        if title.starts_with("Inkora") && unsafe { IsWindowVisible(hwnd) } != 0 {
            unsafe { *(lparam as *mut HWND) = hwnd };
            return 0;
        }
        1
    }

    struct Pen {
        dev: windows_sys::Win32::UI::Controls::HSYNTHETICPOINTERDEVICE,
        delay: Duration,
    }

    impl Pen {
        fn inject(
            &self,
            x: i32,
            y: i32,
            flags: POINTER_FLAGS,
            pressure: f32,
            tilt: (i32, i32),
            rot: u32,
        ) {
            let mut info: POINTER_TYPE_INFO = unsafe { zeroed() };
            info.r#type = PT_PEN;
            let pen = unsafe { &mut info.Anonymous.penInfo };
            pen.pointerInfo.pointerType = PT_PEN;
            pen.pointerInfo.pointerId = 0;
            pen.pointerInfo.pointerFlags = flags | POINTER_FLAG_PRIMARY;
            pen.pointerInfo.ptPixelLocation = POINT { x, y };
            pen.penMask = PEN_MASK_PRESSURE | PEN_MASK_ROTATION | PEN_MASK_TILT_X | PEN_MASK_TILT_Y;
            pen.pressure = (pressure.clamp(0.0, 1.0) * 1024.0) as u32;
            pen.tiltX = tilt.0;
            pen.tiltY = tilt.1;
            pen.rotation = rot;
            let ok = unsafe { InjectSyntheticPointerInput(self.dev, &info, 1) };
            if ok == 0 {
                eprintln!(
                    "InjectSyntheticPointerInput falló: {}",
                    std::io::Error::last_os_error()
                );
            }
            sleep(self.delay);
        }
    }

    pub fn run() {
        let args: Vec<String> = std::env::args().collect();
        let strokes: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(3);
        let ms: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);

        let mut hwnd: HWND = std::ptr::null_mut();
        unsafe { EnumWindows(Some(find), &mut hwnd as *mut HWND as LPARAM) };
        if hwnd.is_null() {
            eprintln!("No encuentro la ventana de Inkora");
            std::process::exit(1);
        }
        if unsafe { GetForegroundWindow() } != hwnd {
            eprintln!("Inkora no está en primer plano; no inyecto nada");
            std::process::exit(2);
        }
        let mut rc: RECT = unsafe { zeroed() };
        unsafe { GetClientRect(hwnd, &mut rc) };
        let mut o = POINT { x: 0, y: 0 };
        unsafe { ClientToScreen(hwnd, &mut o) };
        let (w, h) = ((rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32);

        let dev = unsafe { CreateSyntheticPointerDevice(PT_PEN, 1, POINTER_FEEDBACK_DEFAULT) };
        if dev.is_null() {
            eprintln!(
                "CreateSyntheticPointerDevice falló: {}",
                std::io::Error::last_os_error()
            );
            std::process::exit(3);
        }
        let pen = Pen {
            dev,
            delay: Duration::from_millis(ms),
        };

        for k in 0..strokes {
            // Onda senoidal con rampa de presión 0 → 1 → 0 e inclinación variable.
            let cy = h * (0.30 + 0.40 * (k as f32 + 0.5) / strokes as f32);
            let x0 = w * 0.30;
            let x1 = w * 0.70;
            let n = 160;
            let pt = |i: usize| {
                let t = i as f32 / n as f32;
                let x = x0 + (x1 - x0) * t;
                let y = cy + (t * std::f32::consts::TAU * 1.5).sin() * h * 0.05;
                (o.x + x as i32, o.y + y as i32, t)
            };
            let (x, y, _) = pt(0);
            pen.inject(
                x,
                y,
                POINTER_FLAG_INRANGE | POINTER_FLAG_UPDATE,
                0.0,
                (0, 0),
                0,
            );
            pen.inject(
                x,
                y,
                POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_DOWN,
                0.05,
                (0, 0),
                0,
            );
            for i in 1..=n {
                let (x, y, t) = pt(i);
                let p = (t * std::f32::consts::PI).sin();
                let tilt = ((t * 60.0 - 30.0) as i32, 20);
                pen.inject(
                    x,
                    y,
                    POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_UPDATE,
                    p,
                    tilt,
                    (t * 359.0) as u32,
                );
            }
            let (x, y, _) = pt(n);
            pen.inject(x, y, POINTER_FLAG_INRANGE | POINTER_FLAG_UP, 0.0, (0, 0), 0);
            pen.inject(x, y, POINTER_FLAG_UPDATE, 0.0, (0, 0), 0);
            sleep(Duration::from_millis(120));
        }
        unsafe { DestroySyntheticPointerDevice(dev) };
        println!("penbot: {strokes} trazos inyectados");
    }
}
