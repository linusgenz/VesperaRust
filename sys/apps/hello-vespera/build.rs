use std::env;

fn main() {
    slint_build::compile_with_config(
        "ui/app-window.slint",
        vespera_build::slint_config(),
    )
        .unwrap();

    let sysroot = env::var("VESPERA_SYSROOT")
        .unwrap_or_else(|_| "../../../VesperaSysroot".to_string());

    vespera_build::link_vespera_app(&sysroot);
}