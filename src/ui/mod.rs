pub mod app;
pub mod banner;
pub mod bloat_view;
pub mod conductor;
pub mod dialogs;
pub mod grid_view;
pub mod header;
pub mod i18n;
pub mod logs_view;
pub mod model;
pub mod sidebar;
pub mod table_view;
pub mod theme;
pub mod toolbar;
pub mod uninstaller_view;
pub mod views;
pub mod widgets;

pub use app::SystemCleanerApp;

fn window_size_path() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .map(|path| path.join("nullcleaner").join("window-size-v2.json"))
}

fn saved_window_size() -> Option<[f32; 2]> {
    let path = window_size_path()?;
    let old_dir = path.parent()?.parent()?.join("open-cleaner");
    let (data, widen) = std::fs::read(&path)
        .or_else(|_| std::fs::read(old_dir.join("window-size-v2.json")))
        .map(|data| (data, false))
        .or_else(|_| std::fs::read(old_dir.join("window-size.json")).map(|data| (data, true)))
        .ok()?;
    let size: [f32; 2] = serde_json::from_slice(&data).ok()?;
    (size[0].is_finite() && size[1].is_finite() && size[0] >= 960.0 && size[1] >= 600.0).then_some(
        [
            (size[0] + if widen { 100.0 } else { 0.0 }).max(1060.0),
            size[1],
        ],
    )
}

pub fn launch_gui() {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(saved_window_size().unwrap_or([1280.0, 760.0]))
            .with_min_inner_size([1060.0, 600.0])
            .with_decorations(false) // Frameless window: custom 48px header acts as title bar
            .with_transparent(false)
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png"))
                    .expect("valid application icon"),
            )
            .with_title("nullcleaner"),
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            present_mode: eframe::wgpu::PresentMode::AutoNoVsync,
            ..Default::default()
        },
        ..Default::default()
    };

    let _ = eframe::run_native(
        "nullcleaner",
        native_options,
        Box::new(|cc| Ok(Box::new(SystemCleanerApp::new(cc)))),
    );
}
