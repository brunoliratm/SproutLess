// Debian installs the versioned SDL runtime without the -dev symlink.
// Keep dynamic linking to the system library, including SDL2 built on SDL3.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        let out = std::env::var("OUT_DIR").unwrap();
        std::fs::write(format!("{out}/libSDL2.so"), "INPUT ( libSDL2-2.0.so.0 )\n")
            .expect("Falha ao criar a referência à biblioteca SDL");
        println!("cargo:rustc-link-search=native={out}");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
