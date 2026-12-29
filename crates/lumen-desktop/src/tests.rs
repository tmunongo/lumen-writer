use super::{Editor, Project, SAMPLE};
use gpui::test::TestWindowExt;
use gpui::{Entity, EntityInputHandler, TestAppContext, WindowHandle, base, prelude::*};
use std::path::Path;

fn editor(
    cx: &mut TestAppContext,
    project: Option<Project>,
    sample: &str,
) -> (WindowHandle<base::Root>, Entity<Editor>) {
    cx.update(gpui::init);
    let mut editor = None;
    let handle = cx.add_window(|window, cx| {
        let view = cx.new(|cx| Editor::new(project, sample, window, cx));
        editor = Some(view.clone());
        base::Root::new(view, window, cx)
    });
    (handle, editor.unwrap())
}

#[gpui_kit::test]
fn presentation_preserves_selection_and_undo(cx: &mut TestAppContext) {
    let (handle, view) = editor(cx, None, SAMPLE);
    cx.update_window(handle.into(), |_, window, cx| {
        let field = view.read(cx).field.clone();
        window.render_frame(cx);
        assert!(
            field
                .read(cx)
                .tokens()
                .iter()
                .any(|t| t.token().label().as_ref() == "[1]")
        );
        assert!(
            field
                .read(cx)
                .decorations()
                .iter()
                .any(|d| d.style.background_color.is_some())
        );
        let start = SAMPLE.find("harbour").unwrap();
        let selected = start..start + "harbour".len();
        field.update(cx, |input, cx| {
            input.set_selected_range(selected.clone(), cx)
        });
        window.click("markup", cx);
        assert!(field.read(cx).tokens().is_empty());
        window.click("focus", cx);
        assert!(view.read(cx).focus);
        assert_eq!(field.read(cx).selected_range(), selected);
        window.click("focus", cx);
        window.click("markup", cx);
        window.click("bold", cx);
        assert_eq!(
            field.read(cx).value().as_ref(),
            SAMPLE.replacen("harbour", "**harbour**", 1)
        );
        assert_eq!(field.read(cx).selected_value().as_ref(), "harbour");
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-z"
            } else {
                "ctrl-z"
            },
            cx,
        );
        assert_eq!(field.read(cx).value().as_ref(), SAMPLE);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-shift-z"
            } else {
                "ctrl-y"
            },
            cx,
        );
        assert!(field.read(cx).value().contains("**harbour**"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn composition_replaces_marked_text_once(cx: &mut TestAppContext) {
    let (handle, view) = editor(cx, None, "🌊 ");
    cx.update_window(handle.into(), |_, window, cx| {
        let field = view.read(cx).field.clone();
        field.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(Some(3..3), "に", Some(1..1), window, cx);
            assert!(input.is_composing());
            input.replace_text_in_range(None, "日本", window, cx);
            assert!(!input.is_composing());
            assert_eq!(input.value().as_ref(), "🌊 日本");
            input.replace_and_mark_text_in_range(None, "仮", Some(1..1), window, cx);
            input.replace_text_in_range(None, "", window, cx);
            assert_eq!(input.value().as_ref(), "🌊 日本");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn projects_are_read_only_and_browsable(cx: &mut TestAppContext) {
    let post =
        Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Post")).unwrap();
    let (handle, view) = editor(cx, Some(post), "");
    cx.update_window(handle.into(), |_, window, cx| {
        let field = view.read(cx).field.clone();
        window.render_frame(cx);
        window.input("Do not save", cx);
        assert_eq!(field.read(cx).value().as_ref(), "Then follow the line.");
        window.click("next", cx);
        assert!(field.read(cx).value().contains("An authored list"));
        window.click("prev", cx);
        assert_eq!(field.read(cx).value().as_ref(), "Then follow the line.");
    })
    .unwrap();
}

#[gpui_kit::test]
fn long_chapter(cx: &mut TestAppContext) {
    let text = vec!["The tide rose at noon."; 5000].join("\n");
    let (handle, view) = editor(cx, None, &text);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let field = view.read(cx).field.clone();
        assert_eq!(view.read(cx).words, 25000);
        field.update(cx, |input, cx| {
            input.set_selected_range(text.len()..text.len(), cx);
            let start = std::time::Instant::now();
            input.replace_text_in_range(None, " End.", window, cx);
            eprintln!(
                "GPUI headless insert into 25,000 words: {:?}",
                start.elapsed()
            );
        });
        window.render_frame(cx);
        assert!(field.read(cx).value().ends_with(" End."));
    })
    .unwrap();
}

#[gpui_kit::test]
fn paste_and_format_a_wrapped_selection(cx: &mut TestAppContext) {
    use gpui::test::TestQueryExt;
    let (handle, view) = editor(cx, None, "");
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let field = view.read(cx).field.clone();
        let body = "First tide 🌊 and second tide. ".repeat(12);
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(body.clone()));
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-v"
            } else {
                "ctrl-v"
            },
            cx,
        );
        assert_eq!(
            window.find_by_label("Manuscript text").value(),
            Some(body.as_str())
        );
        let end = body.trim_end().len();
        field.update(cx, |input, cx| input.set_selected_range(0..end, cx));
        window.click("italic", cx);
        assert_eq!(field.read(cx).selected_value().as_ref(), body.trim_end());
        assert_eq!(
            field.read(cx).value().as_ref(),
            format!("_{}_ ", body.trim_end())
        );
        window.click("italic", cx);
        assert_eq!(field.read(cx).value().as_ref(), body);
    })
    .unwrap();
}
