#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn main() {
    eprintln!("GPUI offscreen rendering requires macOS or Linux");
}
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn main() {
    use gpui_kit::{self as gpui, base, prelude::*, test::TestWindowExt};
    use lumen_desktop::{Editor, SAMPLE};
    use std::path::Path;

    use gpui::{HeadlessAppContext, assets::Assets, platform, px, size};
    let mut cx = HeadlessAppContext::with_platform(
        platform::current_platform(true).text_system(),
        std::sync::Arc::new(Assets),
        platform::current_headless_renderer,
    );
    cx.update(gpui::init);
    let handle = cx
        .open_window(size(px(1000.), px(740.)), |window, cx| {
            let editor = cx.new(|cx| Editor::new(None, SAMPLE, window, cx));
            cx.new(|cx| base::Root::new(editor, window, cx))
        })
        .unwrap()
        .into();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
    let plain = cx.capture_screenshot(handle).unwrap();
    cx.update_window(handle, |_, window, cx| window.click("markup", cx))
        .unwrap();
    let markup = cx.capture_screenshot(handle).unwrap();
    let amber = plain
        .pixels()
        .filter(|p| p[0] > 180 && p[1] > 95 && p[1] < 175 && p[2] < 55)
        .count();
    assert!(plain != markup);
    if let Some(path) = std::env::var_os("LUMEN_SCREENSHOTS") {
        let path = Path::new(&path);
        std::fs::create_dir_all(path).unwrap();
        plain.save(path.join("prose.png")).unwrap();
        markup.save(path.join("markdown.png")).unwrap();
    }
    assert!(
        amber > 100,
        "Missing amber comment underline ({amber} pixels)"
    );
}
