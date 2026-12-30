#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use gpui_kit::{self as gpui, *};
use lumen_core::Project;
use lumen_desktop::{Editor, SAMPLE};
use std::{env, io, path::Path};

fn main() -> io::Result<()> {
    let arg = env::args_os().nth(1);
    let welcome = arg.is_none();
    let long = arg.as_deref() == Some(std::ffi::OsStr::new("--long"));
    let project = if long {
        None
    } else {
        arg.map(|path| lumen_desktop::open_project(Path::new(&path)))
            .transpose()?
    };
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            gpui::init(cx);
            #[cfg(target_os = "macos")]
            cx.set_menus([Menu::new("Lumen").items([
                MenuItem::action("Version History", lumen_desktop::VersionHistory),
                MenuItem::action("Quit Lumen", lumen_desktop::Quit),
            ])]);
            let bounds = Bounds::centered(None, size(px(1080.), px(740.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(800.), px(590.))),
                window_background: if cfg!(target_os = "macos") {
                    WindowBackgroundAppearance::Transparent
                } else {
                    WindowBackgroundAppearance::Opaque
                },
                window_decorations: Some(WindowDecorations::Client),
                ..component::TitleBar::window_options()
            };
            gpui::open_window(options, cx, move |window, cx| {
                if welcome {
                    return cx.new(|cx| Editor::welcome(window, cx));
                }
                window.set_window_title(if project.as_ref().is_some_and(Project::writable) {
                    "Lumen"
                } else if project.is_some() {
                    "Lumen · Read only"
                } else {
                    "Lumen · Unsaved practice draft"
                });
                let sample = if long {
                    vec!["The tide rose at noon."; 5000].join("\n")
                } else {
                    SAMPLE.into()
                };
                cx.new(|cx| Editor::new(project, &sample, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
    Ok(())
}
