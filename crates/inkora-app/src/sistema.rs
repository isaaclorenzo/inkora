//! Datos del proceso para la barra de estado y el panel de depuración.

/// Memoria del proceso en bytes: (conjunto de trabajo, memoria privada).
#[cfg(windows)]
pub fn memoria() -> (u64, u64) {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: estructura local que rellena la API; el seudo-handle del proceso actual no se cierra.
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS_EX = zeroed();
        c.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        if K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            c.cb,
        ) != 0
        {
            (c.WorkingSetSize as u64, c.PrivateUsage as u64)
        } else {
            (0, 0)
        }
    }
}

#[cfg(not(windows))]
pub fn memoria() -> (u64, u64) {
    (0, 0)
}

pub fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// Muestra un mensaje de error nativo (se usa cuando aún no hay interfaz).
#[cfg(windows)]
pub fn mensaje_error(texto: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let titulo: Vec<u16> = "Inkora".encode_utf16().chain(Some(0)).collect();
    let cuerpo: Vec<u16> = texto.encode_utf16().chain(Some(0)).collect();
    // SAFETY: cadenas terminadas en cero que viven durante la llamada.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            cuerpo.as_ptr(),
            titulo.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}

#[cfg(not(windows))]
pub fn mensaje_error(texto: &str) {
    eprintln!("{texto}");
}
