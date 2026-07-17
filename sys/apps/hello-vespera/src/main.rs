use std::env;
use slint_platform::VesperaPlatform;
use slint::fontique_010::fontique;

slint::include_modules!();

use vespera_ui::theme as persisted;

impl From<persisted::AccentColor> for AccentColor {
    fn from(c: persisted::AccentColor) -> Self {
        match c {
            persisted::AccentColor::Blue => AccentColor::Blue,
            persisted::AccentColor::Green => AccentColor::Green,
            persisted::AccentColor::Yellow => AccentColor::Yellow,
            persisted::AccentColor::Orange => AccentColor::Orange,
            persisted::AccentColor::Red => AccentColor::Red,
            persisted::AccentColor::Purple => AccentColor::Purple,
            persisted::AccentColor::Brown => AccentColor::Brown,
        }
    }
}

impl From<AccentColor> for persisted::AccentColor {
    fn from(c: AccentColor) -> Self {
        match c {
            AccentColor::Blue => persisted::AccentColor::Blue,
            AccentColor::Green => persisted::AccentColor::Green,
            AccentColor::Yellow => persisted::AccentColor::Yellow,
            AccentColor::Orange => persisted::AccentColor::Orange,
            AccentColor::Red => persisted::AccentColor::Red,
            AccentColor::Purple => persisted::AccentColor::Purple,
            AccentColor::Brown => persisted::AccentColor::Brown,
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let platform = VesperaPlatform::new();
    platform.set_next_window_size(900, 600);
    VesperaPlatform::init();
    slint::platform::set_platform(Box::new(platform))
        .expect("Failed to set VesperaPlatform as the global Slint platform");

    let font_bytes: Vec<u8> = include_bytes!("../../../slint-platform/assets/Inter.ttf").to_vec();
    let blob = fontique::Blob::new(std::sync::Arc::new(font_bytes));

    let mut collection = slint::fontique_010::shared_collection();
    let registered = collection.register_fonts(blob, None);

    let family_id = registered[0].0;

    for generic in fontique::GenericFamily::all() {
        collection.set_generic_families(*generic, std::iter::once(family_id));
    }

    let app = AppWindow::new()?;

    // Apply whatever was last saved before the window is shown.
    let cfg = persisted::load();
    println!("loaded cfg: {:#?}", cfg);
    let theme = app.global::<Theme>();
    theme.set_dark_mode(cfg.dark_mode);
    theme.set_accent_color(cfg.accent_color.into());

    // Dark/light toggle: update the global (-> repaints every bound
    // widget in this window) and persist to disk.
    app.on_dark_mode_changed({
        let app_weak = app.as_weak();
        move |enabled| {
            let app = app_weak.unwrap();
            app.global::<Theme>().set_dark_mode(enabled);

            let mut cfg = persisted::load();
            cfg.dark_mode = enabled;
            let _ = persisted::save(&cfg);

            // TODO: broadcast to other running apps so they pick up the
            // change live too (see the README section on cross-app sync).
        }
    });

    // Accent color: same pattern.
    app.on_accent_color_changed({
        let app_weak = app.as_weak();
        move |color| {
            let app = app_weak.unwrap();
            app.global::<Theme>().set_accent_color(color);

            let mut cfg = persisted::load();
            cfg.accent_color = color.into();
            let _ = persisted::save(&cfg);

            // TODO: same broadcast as above.
        }
    });

    app.run()
}