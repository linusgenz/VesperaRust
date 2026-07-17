use std::path::{Path, PathBuf};

pub fn workspace_root() -> PathBuf {

    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("vespera-build muss direkt unter dem Workspace-Root liegen")
        .to_path_buf()
}

pub fn slint_config() -> slint_build::CompilerConfiguration {
    let ui_dir = workspace_root().join("vespera-ui");

    assert!(
        ui_dir.exists(),
        "vespera-ui/ui nicht gefunden: {}",
        ui_dir.display()
    );

    slint_build::CompilerConfiguration::new()
        .with_library_paths([("vespera-ui".to_string(), ui_dir)].into())
}

pub fn link_vespera_app(sysroot: &str) {
    println!("cargo:rustc-link-arg=-e");
    println!("cargo:rustc-link-arg=_start");
    println!("cargo:rustc-link-arg={sysroot}/usr/lib/crt0.o");
    println!("cargo:rustc-link-search=native={sysroot}/usr/lib");
    println!("cargo:rustc-link-lib=static=vesp");
}