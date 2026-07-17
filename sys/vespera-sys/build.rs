use std::env;
use std::path::PathBuf;


const HEADERS: &[&str] = &[
    "sysstd.h",
    "crepusculum_protocol.h",
    "stdio.h",
    "stdlib.h",
    "string.h",
    "errno.h",
    "futex.h",
    "stat.h",
    "fflags.h",
    "dirent.h",
    "unit.h",
    "time.h",
    "signal.h",
    "poll.h",
    "termios.h",
    "realm.h",
    "channel.h",
    "vbus.h",
    "sys/mman.h",
    "sys/shm.h",
    "vespera/dev/mice.h"
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let sysroot =
        env::var("VESPERA_SYSROOT").unwrap_or_else(|_| "../../../VesperaSysroot".to_string());
    let include_dir = format!("{sysroot}/usr/include");

    println!("cargo:rerun-if-env-changed=VESPERA_SYSROOT");
    println!("cargo:rerun-if-changed={include_dir}");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let allowlist_pattern = format!("{}/.*", include_dir);

    for header in HEADERS {

        let header_path = format!("{include_dir}/{header}");

        println!("cargo:rerun-if-changed={header_path}");

        let bindings = bindgen::Builder::default()
            .blocklist_var("errno")
            .blocklist_function(".*errno.*")
            .header(header_path)
            .use_core()
            .ctypes_prefix("core::ffi")
            .clang_arg("-nostdinc")
            .clang_arg(format!("-I{include_dir}"))
            .clang_arg("--target=x86_64-unknown-none")
            // Verallgemeinerter Filter: Zieht verschachtelte C-Includes (wie <vespera/vbus.h>) mit
            .allowlist_file(&allowlist_pattern)
            .derive_default(true)
            .generate()
            .unwrap_or_else(|e| panic!("bindgen fehlgeschlagen fuer {header}: {e}"));

        let out_name = header.replace(".h", ".rs");
        let out_path = out_dir.join(&out_name);

        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).unwrap_or_else(|e| {
                panic!("Konnte Ordnerstruktur {:?} nicht erstellen: {}", parent, e)
            });
        }

        bindings
            .write_to_file(out_dir.join(&out_name))
            .unwrap_or_else(|e| panic!("Konnte {out_name} nicht schreiben: {e}"));
    }

    println!("cargo:rustc-link-search=native={sysroot}/usr/lib");
    println!("cargo:rustc-link-lib=static=vesp");
}