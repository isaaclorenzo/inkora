use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=inkora.rc");
    println!("cargo:rerun-if-changed=../../assets/inkora.ico");
    println!("cargo:rerun-if-changed=../../assets/inkora_documento.ico");
    println!("cargo:rerun-if-changed=../../assets/inkora.manifest");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    // Con MinGW, gcc enlaza siempre `default-manifest.o`, que choca con nuestro
    // manifiesto (DPI PerMonitorV2, controles comunes v6, UTF-8). Le damos a gcc
    // un `default-manifest.o` vacío (COFF x86-64 sin secciones) que encuentra antes
    // que el suyo gracias a `-B`.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("sin-manifiesto");
        std::fs::create_dir_all(&out).unwrap();
        let mut coff = Vec::with_capacity(20);
        coff.extend_from_slice(&0x8664u16.to_le_bytes()); // Machine: AMD64
        coff.extend_from_slice(&[0u8; 18]); // sin secciones, símbolos ni cabecera opcional
        std::fs::write(out.join("default-manifest.o"), coff).unwrap();
        println!("cargo:rustc-link-arg-bins=-B{}", out.display());
    }
    // Con MSVC, que el enlazador no genere un manifiesto aparte: va incrustado.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    }

    embed_resource::compile("inkora.rc", embed_resource::NONE)
        .manifest_required()
        .expect("no se pudieron incrustar los recursos de Windows");
}
