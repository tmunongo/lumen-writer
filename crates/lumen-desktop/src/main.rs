use gpui_kit::{self as gpui, *};
use lumen_core::Project;
use lumen_desktop::{Editor, SAMPLE};
use std::{env, io, path::Path};

fn main() -> io::Result<()> {
    let arg = env::args_os().nth(1);
    let long = arg.as_deref() == Some(std::ffi::OsStr::new("--long"));
    let project = if long {
        None
    } else {
        arg.map(|path| Project::open(Path::new(&path)))
            .transpose()?
    };
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            gpui::init(cx);
            let bounds = Bounds::centered(None, size(px(1000.), px(740.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            gpui::open_window(options, cx, move |window, cx| {
                window.set_window_title(if project.is_some() {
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
