#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod app;
mod gui;
mod presentation;
mod settings;

use std::path::PathBuf;

pub use infekt_core as core;

use app::InfektApp;
use iced::window::{self, icon};

pub fn main() -> iced::Result {
    let startup_file = std::env::args_os().nth(1).map(|arg| {
        let path = PathBuf::from(arg);
        std::path::absolute(&path).unwrap_or(path)
    });

    let application = iced::application(
        move || InfektApp::new(startup_file.clone()),
        InfektApp::update,
        InfektApp::view,
    );

    application
        .window(initial_window_settings())
        .settings(iced::Settings {
            antialiasing: true,
            fonts: vec![
                include_bytes!("../../../assets/fonts/CascadiaMono.ttf").into(), // font name: Cascadia Mono
                include_bytes!("../../../assets/fonts/Andale Mono.ttf").into(), // font name: Andale Mono
                include_bytes!(
                    "../../../assets/fonts/Menlo-Regular-NormalMono.ttf" // font name: Menlo Nerd Font Mono
                )
                .into(),
                include_bytes!("../../../assets/fonts/FiraMono-Regular.ttf").into(), // font name: Fira Mono
            ],
            ..iced::Settings::default()
        })
        .scale_factor(|_| 1.0) // https://github.com/iced-rs/iced/issues/2657#issuecomment-2566536858
        .window_size(iced::Size::new(1200.0, 800.0))
        .centered()
        .title(InfektApp::title)
        .theme(InfektApp::theme)
        .subscription(InfektApp::subscription)
        .run()
}

fn initial_window_settings() -> window::Settings {
    window::Settings {
        icon: window_settings_application_icon(),
        size: iced::Size::new(1200.0, 800.0),
        min_size: Some(iced::Size::new(900.0, 600.0)),
        ..iced::window::Settings::default()
    }
}

fn window_settings_application_icon() -> Option<icon::Icon> {
    let bytes = std::io::Cursor::new(include_bytes!("../../../assets/icons/iNFekt.ico"));
    let icon_dir = ico::IconDir::read(bytes).unwrap();

    let idx = icon_dir.entries().iter().find(|e| e.width() == 48);

    if let Some(entry) = idx {
        let img = entry.decode().unwrap().rgba_data().to_vec();
        let icon = iced::window::icon::from_rgba(img, entry.width(), entry.height()).unwrap();

        Some(icon)
    } else {
        eprintln!("Could not find 48x48 icon in iNFekt.ico");

        None
    }
}
