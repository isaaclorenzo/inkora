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

/// ¿Sigue en marcha el proceso `pid`? Sirve para no tomar como «perdido» el
/// autoguardado de otra ventana de Inkora abierta a la vez.
#[cfg(windows)]
pub fn proceso_vivo(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, GetLastError, STILL_ACTIVE,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: el handle se comprueba y se cierra; `codigo` es una variable local.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            // Sin permiso para consultarlo: existe, pero es de otro usuario.
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        let mut codigo = 0u32;
        let vivo = GetExitCodeProcess(h, &mut codigo) != 0 && codigo == STILL_ACTIVE as u32;
        CloseHandle(h);
        vivo
    }
}

#[cfg(not(windows))]
pub fn proceso_vivo(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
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
