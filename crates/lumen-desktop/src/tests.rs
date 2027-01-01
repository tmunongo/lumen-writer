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
    cx.update(super::menus::init);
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
        assert!(!view.read(cx).focus);
        window.click("preview", cx);
        window.click("done-preview", cx);
        assert!(view.read(cx).preview.is_none());
        assert_eq!(field.read(cx).selected_range(), selected);
        window.click("markup", cx);
        window.click("format", cx);
        window.click(0usize, cx);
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
fn swift_projects_are_read_only_and_browsable(cx: &mut TestAppContext) {
    let post =
        Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Post")).unwrap();
    let (handle, view) = editor(cx, Some(post), "");
    cx.update_window(handle.into(), |_, window, cx| {
        let field = view.read(cx).field.clone();
        window.render_frame(cx);
        {
            use super::menus::*;
            assert!(window.is_action_available(&SearchProject, cx));
            assert!(!window.is_action_available(&Save, cx));
            assert!(!window.is_action_available(&AddDraft, cx));
            assert!(!window.is_action_available(&Heading, cx));
        }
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
    let text = vec!["The tide rose at noon."; 30000].join("\n");
    let (handle, view) = editor(cx, None, &text);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let field = view.read(cx).field.clone();
        assert_eq!(view.read(cx).words, 150000);
        field.update(cx, |input, cx| {
            input.set_selected_range(text.len()..text.len(), cx);
            let start = std::time::Instant::now();
            input.replace_text_in_range(None, " End.", window, cx);
            eprintln!(
                "GPUI headless insert into 150,000 words: {:?}",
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
    let body = "First tide 🌊 and second tide. ".repeat(12);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let field = view.read(cx).field.clone();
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
        window.click("format", cx);
        window.click(1usize, cx);
        assert_eq!(field.read(cx).selected_value().as_ref(), body.trim_end());
        assert_eq!(
            field.read(cx).value().as_ref(),
            format!("*{}* ", body.trim_end())
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        let field = view.read(cx).field.clone();
        window.click("format", cx);
        window.click(1usize, cx);
        assert_eq!(field.read(cx).value().as_ref(), body);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-b"
            } else {
                "ctrl-b"
            },
            cx,
        );
        assert_eq!(
            field.read(cx).value().as_ref(),
            format!("**{}** ", body.trim_end())
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn launch_wizard_creates_each_kind_and_focuses_the_first_draft(cx: &mut TestAppContext) {
    use lumen_core::Kind;
    let tmp = tempfile::tempdir().unwrap();
    cx.update(gpui::init);
    cx.update(super::menus::init);
    let handle = cx.add_window(|window, cx| {
        let view = cx.new(|cx| Editor::welcome(window, cx));
        view.update(cx, |v, cx| {
            v.folder_selected(tmp.path().into(), true, window, cx)
        });
        base::Root::new(view, window, cx)
    });
    for (id, kind) in [
        ("book", Kind::Book),
        ("post", Kind::BlogPost),
        ("script", Kind::YoutubeScript),
    ] {
        cx.update_window(handle.into(), |_, w, cx| {
            w.render_frame(cx);
            if kind != Kind::Book {
                w.click("new", cx);
            }
            w.input(id, cx);
            w.click(id, cx);
            w.click("create", cx);
            w.input("First line", cx);
            w.press(
                if cfg!(target_os = "macos") {
                    "cmd-s"
                } else {
                    "ctrl-s"
                },
                cx,
            );
        })
        .unwrap();
        let p = Project::open(&tmp.path().join(id)).unwrap();
        assert_eq!(p.kind, kind);
        assert_eq!(p.drafts.len(), 1);
        assert_eq!(p.drafts[0].text, "First line");
    }
}

#[gpui_kit::test]
fn wizard_creates_searches_saves_and_reopens(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let (handle, view) = editor(cx, None, SAMPLE);
    let path = tmp.path().join("Coast");
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("new", cx);
        window.click("script", cx);
        window.click("create", cx);
        assert!(view.read(cx).error.is_some());
        view.update(cx, |v, cx| {
            v.folder_selected(tmp.path().to_owned(), true, window, cx)
        });
        window.click("name", cx);
        window.input("Coast", cx);
        let outline = view.read(cx).wizard.as_ref().unwrap().outline.clone();
        outline.update(cx, |input, cx| {
            input.set_value("Opening\nLow tide", window, cx)
        });
        window.click("create", cx);
        assert!(view.read(cx).wizard.is_none(), "{:?}", view.read(cx).error);
        assert_eq!(
            view.read(cx).project.as_ref().unwrap().kind,
            lumen_core::Kind::YoutubeScript
        );
        window.input("The sea 🌊", cx);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-p"
            } else {
                "ctrl-p"
            },
            cx,
        );
        window.input("tide", cx);
        assert_eq!(view.read(cx).results(cx).collect::<Vec<_>>(), vec![1]);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        assert_eq!(view.read(cx).current, 1);
        assert_eq!(Project::open(&path).unwrap().drafts[0].text, "The sea 🌊");
        window.input("Water at dawn", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.run_until_parked();
    assert_eq!(
        Project::open(&path).unwrap().drafts[1].text,
        "Water at dawn"
    );
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("new", cx);
        window.click("name", cx);
        window.input("Coast", cx);
        window.click("create", cx);
        assert!(
            view.read(cx)
                .error
                .as_ref()
                .unwrap()
                .contains("already exists")
        );
        window.click("cancel", cx);
        assert_eq!(view.read(cx).current, 1);
        view.update(cx, |v, cx| v.folder_selected(path, false, window, cx));
        window.render_frame(cx);
        window.click("search", cx);
        window.input("dawn", cx);
        assert_eq!(view.read(cx).results(cx).collect::<Vec<_>>(), vec![1]);
        window.click(("draft", 1usize), cx);
        assert_eq!(
            view.read(cx).field.read(cx).selected_value().as_ref(),
            "dawn"
        );
        assert_eq!(
            view.read(cx).field.read(cx).value().as_ref(),
            "Water at dawn"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn draft_positions_and_project_switches_are_independent(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = Project::create(tmp.path(), "A", super::Kind::Book, "One\nTwo", None).unwrap();
    let mut b = Project::create(tmp.path(), "B", super::Kind::Book, "", None).unwrap();
    a.save_draft(0, &"Tide rises.\n".repeat(200)).unwrap();
    a.save_draft(1, "Second").unwrap();
    b.save_draft(0, "Original B").unwrap();
    let (handle, view) = editor(cx, Some(a), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let field = view.read(cx).field.clone();
        field.update(cx, |f, cx| {
            f.set_selected_range(120..124, cx);
            f.set_scroll_offset(gpui::point(gpui::px(0.), gpui::px(-240.)), cx);
        });
        w.render_frame(cx);
        let scroll = field.read(cx).scroll_offset();
        assert!(scroll.y < gpui::px(0.));
        w.click("next", cx);
        assert_eq!(field.read(cx).selected_range(), 0..0);
        w.click("prev", cx);
        w.render_frame(cx);
        assert_eq!(field.read(cx).selected_range(), 120..124);
        assert_eq!(field.read(cx).scroll_offset(), scroll);
        w.click("next", cx);
        w.input("Edited A", cx);
        view.update(cx, |v, cx| v.folder_selected(b.root().into(), false, w, cx));
        w.render_frame(cx);
        assert_eq!(field.read(cx).value().as_ref(), "Original B");
        assert_eq!(field.read(cx).selected_range(), 0..0);
        assert!(view.update(cx, |v, cx| v.flush(cx)));
    })
    .unwrap();
    assert_eq!(
        Project::open(b.root()).unwrap().drafts[0].text,
        "Original B"
    );
}

#[gpui_kit::test]
fn quit_action_leaves_a_failed_save_available_for_retry(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let book = Project::create(tmp.path(), "A", super::Kind::Book, "", None).unwrap();
    let root = book.root().to_owned();
    let guard = std::fs::File::options()
        .read(true)
        .write(true)
        .open(root.join("Lumen.project"))
        .unwrap();
    guard.try_lock().unwrap();
    let (handle, view) = editor(cx, Some(book), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("Keep me", cx);
    })
    .unwrap();
    cx.dispatch_action(handle.into(), super::Quit);
    cx.update_window(handle.into(), |_, w, cx| {
        assert!(view.read(cx).dirty);
        assert!(view.read(cx).error.is_some());
        drop(guard);
        w.render_frame(cx);
        w.click("retry", cx);
    })
    .unwrap();
    assert_eq!(Project::open(&root).unwrap().drafts[0].text, "Keep me");
}

#[gpui_kit::test]
fn citation_click_uses_source_identity_and_keeps_selection(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut book = Project::create(tmp.path(), "A", super::Kind::Book, "", None).unwrap();
    book.keep_source(
        0,
        None,
        lumen_core::SourceDetails {
            title: "Atlas".into(),
            excerpt: "Low tide".into(),
            ..Default::default()
        },
        "",
    )
    .unwrap();
    let marker = book.source_marker(0).unwrap().replace("^1-", "^9-");
    book.save_draft(0, &format!("At sea{marker}")).unwrap();
    let (handle, view) = editor(cx, Some(book), "");
    let pos = cx
        .update_window(handle.into(), |_, w, cx| {
            let field = view.read(cx).field.clone();
            field.update(cx, |f, cx| f.set_selected_range(0..2, cx));
            w.render_frame(cx);
            field
                .read(cx)
                .range_to_bounds(&(6..6 + marker.len()))
                .unwrap()
                .center()
        })
        .unwrap();
    gpui::VisualTestContext::from_window(handle.into(), cx).simulate_click(pos, Default::default());
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(view.read(cx).cited_source, Some(0));
        w.click("close-research", cx);
        assert_eq!(view.read(cx).field.read(cx).selected_range(), 0..2);
    })
    .unwrap();
}

#[gpui_kit::test]
fn conflicting_edit_can_be_reopened_without_overwriting_the_other_writer(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut other = Project::create(tmp.path(), "Coast", super::Kind::Book, "", None).unwrap();
    let (handle, view) = editor(cx, Some(Project::open(other.root()).unwrap()), "");
    other.save_draft(0, "On disk").unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("Local edit", cx);
        w.click("new", cx);
        assert!(view.read(cx).wizard.is_none());
        assert!(view.read(cx).project.as_ref().unwrap().needs_review(0));
        assert!(view.read(cx).project.as_ref().unwrap().writable());
        assert_eq!(
            Project::open(other.root()).unwrap().drafts[0].text,
            "On disk"
        );
        w.click("review", cx);
        w.click("use-other", cx);
        w.click("history-back", cx);
        view.update(cx, |v, cx| {
            v.folder_selected(other.root().into(), false, w, cx)
        });
        w.render_frame(cx);
        assert_eq!(view.read(cx).field.read(cx).value().as_ref(), "On disk");
        w.click("review", cx);
        w.click("save-resolution", cx);
        assert!(view.read(cx).history.is_none());
        assert_eq!(
            Project::open(other.root()).unwrap().drafts[0].text,
            "Local edit"
        );
        assert!(!view.read(cx).project.as_ref().unwrap().needs_review(0));
    })
    .unwrap();
}

#[gpui_kit::test]
fn project_and_draft_goals_follow_the_active_text(cx: &mut TestAppContext) {
    use gpui::test::TestQueryExt;
    let tmp = tempfile::tempdir().unwrap();
    let (handle, view) = editor(cx, None, SAMPLE);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("new", cx);
        view.update(cx, |v, cx| {
            v.folder_selected(tmp.path().into(), true, w, cx)
        });
        w.input("Tides", cx);
        w.click("word-goal", cx);
        w.input("25", cx);
        w.click("create", cx);
        w.input("At sea", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.find_by_label("Edit Project word goal, 2 / 25");
        w.click("draft-goal", cx);
        w.input("0", cx);
        w.click("save-goal", cx);
        assert!(view.read(cx).sidebar_form.as_ref().unwrap().error.is_some());
        w.click("cancel-goal", cx);
        w.click("draft-goal", cx);
        w.input("2", cx);
        w.press("enter", cx);
        w.render_frame(cx);
        w.find_by_label("Edit Draft word goal, 2 / 2");
        w.click("project-goal", cx);
        w.input("10", cx);
        w.click("save-goal", cx);
    })
    .unwrap();
    let book = Project::open(&tmp.path().join("Tides")).unwrap();
    assert_eq!(book.goal.words(), Some(10));
    assert_eq!(book.drafts[0].goal.words(), Some(2));
}

#[gpui_kit::test]
fn new_script_beat_survives_reopening_and_exports_in_order(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let script = Project::create(tmp.path(), "Tide", super::Kind::YoutubeScript, "", None).unwrap();
    let (handle, view) = editor(cx, Some(script), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("The tide rises.", cx);
        w.click("add-beat", cx);
        w.input("Closing shot", cx);
        w.press("enter", cx);
        assert_eq!(view.read(cx).current, 1);
        w.input("The boat leaves.", cx);
        w.click("preview", cx);
    })
    .unwrap();
    let script = Project::open(&tmp.path().join("Tide")).unwrap();
    assert_eq!(
        script.publication(None).unwrap(),
        "The tide rises.\n\nThe boat leaves."
    );
    let copy = script.shooting_copy().unwrap();
    let (opening, closing) = copy.split_once("<h2>Closing shot</h2>").unwrap();
    assert!(opening.contains("The tide rises."));
    assert!(closing.contains("The boat leaves."));
}

#[gpui_kit::test]
fn blog_section_is_appended_and_saved_in_outline_order(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let post = Project::create(tmp.path(), "Tide", super::Kind::BlogPost, "", None).unwrap();
    let mut other = Project::open(post.root()).unwrap();
    let (handle, view) = editor(cx, Some(post), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("First paragraph.", cx);
        w.click("add-section", cx);
        w.click("create-section", cx);
        assert!(view.read(cx).sidebar_form.as_ref().unwrap().error.is_some());
        w.click("cancel-section", cx);
        w.click("add-section", cx);
        w.input("  Next point  ", cx);
        w.click("create-section", cx);
        assert_eq!(view.read(cx).current, 1);
        w.input("Second paragraph.", cx);
        w.click(("draft", 0usize), cx);
    })
    .unwrap();
    assert!(other.add_draft("Stale").is_err());
    let post = Project::open(other.root()).unwrap();
    assert_eq!(post.drafts.len(), 2);
    assert_eq!(post.drafts[1].title, "Next point");
    assert_eq!(
        post.publication(None).unwrap(),
        "# Tide\n\nFirst paragraph.\n\nSecond paragraph.\n"
    );
}

#[gpui_kit::test]
fn add_chapter_saves_current_text_and_opens_new_sheet(cx: &mut TestAppContext) {
    use gpui::test::TestQueryExt;
    let tmp = tempfile::tempdir().unwrap();
    let book = Project::create(tmp.path(), "Shore", super::Kind::Book, "Arrival", Some(5)).unwrap();
    let mut other = Project::open(book.root()).unwrap();
    let (handle, view) = editor(cx, Some(book), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("A first line", cx);
        w.click("add-chapter", cx);
        w.click("create-chapter", cx);
        assert!(view.read(cx).sidebar_form.as_ref().unwrap().error.is_some());
        w.click("cancel-chapter", cx);
        w.click("add-chapter", cx);
        w.input("Low tide 🌊", cx);
        w.press("enter", cx);
        assert_eq!(view.read(cx).current, 1);
        assert_eq!(view.read(cx).words, 0);
        w.input("Sun up", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.find_by_label("Edit Project word goal, 5 / 5");
        w.hover(("draft", 0usize), cx);
        let hovered = w.find(("draft", 0usize)).bounds();
        let selected = w.find(("draft", 1usize)).bounds();
        assert!(
            hovered.bottom() < selected.top(),
            "Chapter highlights touch"
        );
        w.click(("draft", 0usize), cx);
        assert_eq!(
            view.read(cx).field.read(cx).value().as_ref(),
            "A first line"
        );
    })
    .unwrap();
    assert!(other.add_draft("Stale").is_err());
    let reopened = Project::open(other.root()).unwrap();
    assert_eq!(reopened.drafts.len(), 2);
    assert_eq!(reopened.drafts[0].text, "A first line");
    assert_eq!(reopened.drafts[1].chapter, "Low tide 🌊");
    assert_eq!(reopened.drafts[1].text, "Sun up");
    assert_eq!(reopened.goal.words(), Some(5));
}

#[gpui_kit::test]
fn chapter_research_saves_privately_and_cites_at_caret(cx: &mut TestAppContext) {
    use gpui::component::WindowExt;
    let tmp = tempfile::tempdir().unwrap();
    let book =
        Project::create(tmp.path(), "Tide", super::Kind::Book, "First\nSecond", None).unwrap();
    let (handle, view) = editor(cx, Some(book), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("At sea", cx);
        w.click("research", cx);
        w.click("edit-note", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        w.input("Private reminder", cx);
        w.click("save-research", cx);
        assert!(!w.has_active_dialog(cx));
    })
    .unwrap();
    cx.run_until_parked();
    let book = Project::open(&tmp.path().join("Tide")).unwrap();
    assert_eq!(book.notes[&book.drafts[0].chapter_id], "Private reminder");
    assert_eq!(book.drafts[0].text, "At sea");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("add-source", cx);
        w.render_frame(cx);
        w.click("save-research", cx);
        assert!(w.has_active_dialog(cx));
        w.click("source-title", cx);
        w.input("Atlas", cx);
        w.click("source-url", cx);
        w.press("tab", cx);
        w.input("An excerpt", cx);
        w.click("save-research", cx);
        assert!(!w.has_active_dialog(cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click(("cite", 0usize), cx);
        w.click("next", cx);
        assert_eq!(view.read(cx).current, 1);
        w.click(("reuse", 0usize), cx);
        w.render_frame(cx);
        w.input("Local takeaway", cx);
        w.click("save-research", cx);
    })
    .unwrap();
    let book = Project::open(&tmp.path().join("Tide")).unwrap();
    assert_eq!(
        book.drafts[0].text,
        format!("At sea{}", book.source_marker(0).unwrap())
    );
    assert!(book.drafts[1].text.is_empty());
    assert_eq!(
        book.sources[0].takeaway(book.drafts[1].chapter_id),
        Some("Local takeaway")
    );
}

#[gpui_kit::test]
fn changing_block_style_keeps_the_selection_and_citation(cx: &mut TestAppContext) {
    let text = "🌊 Harbour[^1-src-CE620E3D-8BE7-4405-883A-02F986BE0E2B]\nLow tide";
    let (handle, view) = editor(cx, None, text);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        view.read(cx).field.clone().update(cx, |input, cx| {
            input.set_selected_range("🌊 ".len().."🌊 Harbour".len(), cx);
        });
    })
    .unwrap();
    for (item, prefix) in [(4usize, "# "), (5, "## "), (6, "> "), (3, "")] {
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.click("format", cx);
            w.click(item, cx);
            let field = view.read(cx).field.read(cx);
            assert_eq!(field.value().as_ref(), format!("{prefix}{text}"));
            assert_eq!(field.selected_value().as_ref(), "Harbour");
            assert!(
                field
                    .tokens()
                    .iter()
                    .any(|t| t.token().label().as_ref() == "[1]")
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn format_menu_applies_lists_continues_and_saves(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let book = Project::create(tmp.path(), "Coast", super::Kind::Book, "One\nTwo", None).unwrap();
    let (handle, view) = editor(cx, Some(book), "");
    cx.update_window(handle.into(), |_, w, cx| {
        let field = view.read(cx).field.clone();
        w.render_frame(cx);
        let text = "🌊 Harbour\nLow tide";
        w.input(text, cx);
        field.update(cx, |input, cx| input.set_selected_range(0..text.len(), cx));
        w.click("format", cx);
        w.click(7usize, cx);
        assert_eq!(field.read(cx).value().as_ref(), "- 🌊 Harbour\n- Low tide");
        assert_eq!(field.read(cx).tokens().len(), 2);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        let field = view.read(cx).field.clone();
        let end = field.read(cx).value().len();
        field.update(cx, |input, cx| input.set_selected_range(end..end, cx));
        w.press("enter", cx);
        assert_eq!(
            field.read(cx).value().as_ref(),
            "- 🌊 Harbour\n- Low tide\n- "
        );
        w.press("enter", cx);
        assert!(field.read(cx).value().ends_with("tide\n"));
        w.click("next", cx);
    })
    .unwrap();
    assert_eq!(
        Project::open(&tmp.path().join("Coast")).unwrap().drafts[0].text,
        "- 🌊 Harbour\n- Low tide\n"
    );
}

#[gpui_kit::test]
fn preview_includes_current_edits_and_preserves_the_selection(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let book = Project::create(
        tmp.path(),
        "Coast",
        super::Kind::Book,
        "Harbour\nLandfall",
        None,
    )
    .unwrap();
    let (handle, view) = editor(cx, Some(book), "");
    cx.update_window(handle.into(), |_, w, cx| {
        let field = view.read(cx).field.clone();
        w.render_frame(cx);
        w.input("The **tide** rises.", cx);
        field.update(cx, |input, cx| input.set_selected_range(6..10, cx));
        w.click("preview", cx);
        assert!(
            view.read(cx)
                .preview
                .as_ref()
                .unwrap()
                .text
                .contains("The **tide** rises.\n\n## Landfall")
        );
        w.click("Chapter", cx);
        assert!(
            !view
                .read(cx)
                .preview
                .as_ref()
                .unwrap()
                .text
                .contains("Landfall")
        );
        w.press("escape", cx);
        assert!(view.read(cx).preview.is_none());
        w.click("preview", cx);
        w.click("done-preview", cx);
        assert!(view.read(cx).preview.is_none());
        assert_eq!(field.read(cx).selected_value().as_ref(), "tide");
        w.input("wind", cx);
        assert_eq!(field.read(cx).value().as_ref(), "The **wind** rises.");
    })
    .unwrap();
}

#[gpui_kit::test]
fn export_menu_copies_and_saves_the_preview(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let book =
        Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Book")).unwrap();
    let (handle, _) = editor(cx, Some(book), "");
    let expected = include_str!("../../../fixtures/Book.md");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("preview", cx);
        w.click("export", cx);
        w.click(0usize, cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some(expected)
        );
    })
    .unwrap();
    for cancel in [true, false] {
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.click("export", cx);
            w.click(1usize, cx);
        })
        .unwrap();
        cx.simulate_new_path_selection(|_| (!cancel).then(|| tmp.path().join("Book")));
        cx.run_until_parked();
        assert_eq!(tmp.path().join("Book.md").exists(), !cancel);
    }
    assert_eq!(
        std::fs::read_to_string(tmp.path().join("Book.md")).unwrap(),
        expected
    );
}

#[gpui_kit::test]
fn script_export_separates_narration_and_shooting_copy(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let script =
        Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Script"))
            .unwrap();
    let (handle, view) = editor(cx, Some(script), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("preview", cx);
    })
    .unwrap();
    for (item, file, expected) in [
        (
            1usize,
            "narration.txt",
            include_str!("../../../fixtures/Script.txt"),
        ),
        (
            2,
            "shooting.html",
            include_str!("../../../fixtures/Script.html"),
        ),
    ] {
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.click("export", cx);
            w.click(item, cx);
            view.update(cx, |v, cx| {
                v.folder_selected(
                    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Book"),
                    false,
                    w,
                    cx,
                );
            });
            assert_eq!(
                view.read(cx).project.as_ref().unwrap().kind,
                super::Kind::YoutubeScript
            );
        })
        .unwrap();
        let path = tmp.path().join(file);
        cx.simulate_new_path_selection(|_| Some(path.clone()));
        cx.run_until_parked();
        assert_eq!(std::fs::read_to_string(path).unwrap(), expected);
    }
}

#[gpui_kit::test]
fn compile_options_follow_the_saved_book_without_editing_sheets(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut book = Project::create(
        tmp.path(),
        "Coast",
        super::Kind::Book,
        "First\nSecond",
        None,
    )
    .unwrap();
    book.save_draft(0, "Private draft").unwrap();
    book.save_draft(1, "Ready for review.").unwrap();
    let (handle, view) = editor(cx, Some(book), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("preview", cx);
        w.click("Preset", cx);
        w.click(1usize, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("compile-author", cx);
        w.input("A. Bell", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.click("Table of contents", cx);
        w.click("Contents", cx);
        w.click(("include-chapter", 0usize), cx);
        let text = view.read(cx).preview.as_ref().unwrap().text.clone();

        assert!(
            text.contains("By A. Bell")
                && text.contains("## Contents")
                && text.contains("Ready for review.")
        );
        assert!(!text.contains("Private draft"));
        w.click(("include-chapter", 1usize), cx);
        assert!(view.read(cx).preview.as_ref().unwrap().text.is_empty());
        w.click(("include-chapter", 1usize), cx);
        w.click("save-compile", cx);
        w.click("done-preview", cx);
        w.click("preview", cx);
        assert_eq!(view.read(cx).preview.as_ref().unwrap().text, text);
        w.click("export", cx);
        w.click(0usize, cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some(text.as_ref())
        );
    })
    .unwrap();
    let p = Project::open(&tmp.path().join("Coast")).unwrap();
    assert_eq!(p.drafts[0].text, "Private draft");
    let s = p.compile_settings().unwrap();
    assert!(s.letter && s.title_page && s.indent && s.chapter_breaks);
}

#[gpui_kit::test]
fn draft_menu_keeps_the_active_section_and_publishes_its_heading(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let post = Project::create(
        tmp.path(),
        "Tide",
        super::Kind::BlogPost,
        "First\nSecond",
        None,
    )
    .unwrap();
    let (handle, view) = editor(cx, Some(post), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("One", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("draft-actions", cx);
        w.click(0usize, cx);
        w.input("Closing", cx);
        w.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("draft-actions", cx);
        w.click(3usize, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("draft-actions", cx);
        w.click(2usize, cx);
        assert_eq!(view.read(cx).current, 1);
        w.input(" more", cx);
        w.click(("draft", 0usize), cx);
        w.input("Two", cx);
        w.click("preview", cx);
    })
    .unwrap();
    let post = Project::open(&tmp.path().join("Tide")).unwrap();
    assert_eq!(
        post.article().unwrap(),
        "# Tide\n\nTwo\n\n## Closing\n\nOne more\n"
    );
}

#[gpui_kit::test]
fn shot_notes_follow_the_beat_and_stay_out_of_narration(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let script = Project::create(
        tmp.path(),
        "Tide",
        super::Kind::YoutubeScript,
        "First\nSecond",
        None,
    )
    .unwrap();
    let (handle, _) = editor(cx, Some(script), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click(("draft", 1usize), cx);
        w.input("Waves", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("draft-actions", cx);
        w.click(3usize, cx);
        w.render_frame(cx);
        w.input("Wide shot", cx);
        w.click("save-research", cx);
        w.click("research", cx);
        w.click("edit-note", cx);
        w.render_frame(cx);
        w.input("Private background", cx);
        w.click("save-research", cx);
        w.click("close-research", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("draft-actions", cx);
        w.click(1usize, cx);
    })
    .unwrap();
    let script = Project::open(&tmp.path().join("Tide")).unwrap();
    assert_eq!(script.drafts[0].shot_notes.as_deref(), Some("Wide shot"));
    assert_eq!(script.publication(None).unwrap(), "Waves");
    assert_eq!(
        script.notes[&script.drafts[0].chapter_id],
        "Private background"
    );
    let copy = script.shooting_copy().unwrap();
    assert!(copy.contains("Wide shot"));
    assert!(!copy.contains("Private background"));
}

#[gpui_kit::test]
fn history_can_restore_a_passage_and_leave_the_other_change_intact(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut post =
        Project::create(tmp.path(), "Passages", super::Kind::BlogPost, "", None).unwrap();
    let original = "🌊 First\n\nBetween\n\n**Last**";
    post.save_draft(0, original).unwrap();
    let (handle, view) = editor(cx, Some(post), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let field = view.read(cx).field.clone();
        field.update(cx, |input, cx| {
            input.set_selected_range(0..original.len(), cx);
            input.replace("New\n\nBetween\n\nEnd", w, cx);
        });
        w.click("draft-actions", cx);
        w.click(5usize, cx);
        assert!(view.read(cx).history.is_some());
        w.click("next-change", cx);
        w.click("use-other", cx);
        w.click("save-resolution", cx);
        assert_eq!(
            view.read(cx).field.read(cx).value().as_ref(),
            "New\n\nBetween\n\n**Last**"
        );
        view.update(cx, |this, cx| this.open_history(0, w, cx));
        w.click("restore-version", cx);
        assert_eq!(
            view.read(cx).field.read(cx).value().as_ref(),
            "New\n\nBetween\n\nEnd"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn post_comments_and_sources_jump_back_to_the_passage(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Project::create(
        tmp.path(),
        "Post",
        super::Kind::BlogPost,
        "Start\nEnd",
        None,
    )
    .unwrap();
    p.keep_source(
        0,
        None,
        lumen_core::SourceDetails {
            title: "Atlas".into(),
            ..Default::default()
        },
        "Private",
    )
    .unwrap();
    let marker = p.source_marker(0).unwrap();
    p.save_draft(0, &format!("Sea{marker}")).unwrap();
    let (handle, view) = editor(cx, Some(p), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("research", cx);
        w.click("comments", cx);
        view.read(cx)
            .field
            .clone()
            .update(cx, |v, cx| v.set_selected_range(0..3, cx));
        w.render_frame(cx);
        w.click("add-comment", cx);
        w.render_frame(cx);
        w.input("Check this", cx);
        w.click("save-research", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let open = || Project::open(&tmp.path().join("Post")).unwrap();
    assert_eq!(open().comments[0].comment, "Check this");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("next", cx);
        assert_eq!(view.read(cx).current, 1);
        w.click(("jump-comment", 0usize), cx);
        assert_eq!(
            view.read(cx).field.read(cx).selected_value().as_ref(),
            "Sea"
        );
        w.click(("edit-comment", 0usize), cx);
        w.render_frame(cx);
        w.input("!", cx);
        w.click("save-research", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(open().comments[0].comment.contains('!'));
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click(("resolve-comment", 0usize), cx);
        w.click("save-research", cx);
        w.click("next", cx);
        w.click("sources", cx);
        w.click(("reference", 0usize), cx);
        assert_eq!(
            view.read(cx).field.read(cx).selected_value().as_ref(),
            marker
        );
    })
    .unwrap();
    assert!(open().comments.is_empty());
    assert_eq!(open().drafts[0].text, format!("Sea{marker}"));
}

#[gpui_kit::test]
fn templates_reuse_structure_without_copying_writing(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut source = Project::create(
        tmp.path(),
        "Original",
        super::Kind::YoutubeScript,
        "Hook\nCafé\nClose",
        Some(750),
    )
    .unwrap();
    source.save_draft(0, "Secret draft").unwrap();
    source.save_note(0, "Private research").unwrap();
    let (handle, view) = editor(cx, Some(source), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("new", cx);
        w.click("use-current", cx);
        w.click("template-name", cx);
        w.input("Interview", cx);
        w.click("save-template", cx);
        assert!(view.read(cx).error.is_none());
        w.click("cancel", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("new", cx);
        w.input("Next", cx);
        w.click(("template", 0usize), cx);
        w.click("create", cx);
        assert!(view.read(cx).wizard.is_none(), "{:?}", view.read(cx).error);
    })
    .unwrap();
    let next = Project::open(&tmp.path().join("Next")).unwrap();
    assert_eq!(next.kind, super::Kind::YoutubeScript);
    assert_eq!(next.goal.words(), Some(750));
    assert_eq!(
        next.drafts
            .iter()
            .map(|d| d.title.as_str())
            .collect::<Vec<_>>(),
        ["Hook", "Café", "Close"]
    );
    assert!(next.drafts.iter().all(|d| d.text.is_empty()));
    assert!(next.notes.is_empty());
    let data = super::app_data().unwrap();
    let saved = std::fs::read_to_string(data.join("Templates.json")).unwrap();
    for private in [
        "Original",
        "Secret draft",
        "Private research",
        tmp.path().to_str().unwrap(),
    ] {
        assert!(!saved.contains(private));
    }
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("new", cx);
        w.click(("template", 0usize), cx);
        w.click("delete-template", cx);
        assert_eq!(lumen_core::templates::load(&data).unwrap().len(), 1);
        w.click("delete-template", cx);
        assert!(lumen_core::templates::load(&data).unwrap().is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn reading_checks_open_the_original_passage_across_chapters(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Project::create(tmp.path(), "Tide", super::Kind::Book, "Start\nEnd", None).unwrap();
    p.save_draft(0, "One.").unwrap();
    p.save_draft(1, "🌊 The the tide.").unwrap();
    let (handle, view) = editor(cx, Some(p), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("preview", cx);
        w.click("read-through", cx);
        w.click("checks", cx);
        w.click(("finding", 0usize), cx);
        assert!(view.read(cx).preview.is_none());
        assert_eq!(view.read(cx).current, 1);
        assert_eq!(
            view.read(cx).field.read(cx).selected_value().as_ref(),
            "the"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn sheet_actions_split_and_focus_the_new_draft(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Project::create(tmp.path(), "Tide", super::Kind::Book, "Start\nEnd", None).unwrap();
    p.save_draft(0, "One. Two.").unwrap();
    let (handle, view) = editor(cx, Some(p), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        view.read(cx)
            .field
            .clone()
            .update(cx, |v, cx| v.set_selected_range(5..5, cx));
        w.click("draft-actions", cx);
        w.click(7usize, cx);
        w.input("Part two", cx);
        w.press("enter", cx);
        assert_eq!(view.read(cx).current, 1);
        assert_eq!(view.read(cx).field.read(cx).value().as_ref(), "Two.");
        w.input("More ", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let p = Project::open(&tmp.path().join("Tide")).unwrap();
    assert_eq!(p.drafts[0].text, "One. ");
    assert_eq!(p.drafts[1].title, "Part two");
}

#[gpui_kit::test]
fn selection_actions_preserve_highlights_and_keep_exports_clean(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Project::create(tmp.path(), "Essay", super::Kind::BlogPost, "First", None).unwrap();
    let text = "🌊 Blue water";
    p.save_draft(0, text).unwrap();
    let expected = p.article().unwrap();
    let (handle, view) = editor(cx, Some(p), "");
    let range = "🌊 ".len()..text.len();
    let open = || Project::open(&tmp.path().join("Essay")).unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let row = w.find(("draft", 0usize)).bounds();
        let more = w.find("draft-actions").bounds();
        assert!(more.left() > row.right());
        assert_eq!(row.size.height, more.size.height);
        assert_eq!(more.size.width, more.size.height);
        view.read(cx)
            .field
            .clone()
            .update(cx, |v, cx| v.set_selected_range(range.clone(), cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("highlight-passage", cx);
        assert!(
            view.read(cx)
                .field
                .read(cx)
                .decorations()
                .iter()
                .any(|d| d.style.background_color.is_some())
        );
        assert_eq!(view.read(cx).field.read(cx).selected_range(), range);
        w.render_frame(cx);
        w.click("comment-passage", cx);
        w.render_frame(cx);
        w.input("Check colour", cx);
        w.click("save-research", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let reopened = open();
    assert_eq!(reopened.comments.len(), 1);
    assert_eq!(reopened.comments[0].comment, "Check colour");
    assert!(reopened.comments[0].highlighted);
    assert_eq!(reopened.comments[0].anchor.quote, "Blue water");
    assert_eq!(reopened.article().unwrap(), expected);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click(("resolve-comment", 0usize), cx);
        w.click("save-research", cx);
        assert!(open().comments[0].comment.is_empty());
        w.click(("jump-comment", 0usize), cx);
        w.render_frame(cx);
        w.click("highlight-passage", cx);
    })
    .unwrap();
    assert!(open().comments.is_empty());
    assert_eq!(open().drafts[0].text, text);
}

#[gpui_kit::test]
fn deadlines_validate_persist_and_clear_without_removing_the_goal(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let p = Project::create(tmp.path(), "Dates", super::Kind::Book, "A", Some(500)).unwrap();
    let (handle, view) = editor(cx, Some(p), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("project-goal", cx);
        w.click("deadline", cx);
        w.input("2027-02-29", cx);
        w.press("enter", cx);
        assert!(view.read(cx).sidebar_form.as_ref().unwrap().error.is_some());
        w.click("cancel-goal", cx);
        w.click("project-goal", cx);
        w.click("deadline", cx);
        w.input("2028-02-29", cx);
        w.press("enter", cx);
        w.click("draft-goal", cx);
        w.input("200", cx);
        w.click("deadline", cx);
        w.input("2028-01-31", cx);
        w.click("save-goal", cx);
    })
    .unwrap();
    let open = || Project::open(&tmp.path().join("Dates")).unwrap();
    assert_eq!(open().goal.deadline().as_deref(), Some("2028-02-29"));
    assert_eq!(
        open().drafts[0].goal.deadline().as_deref(),
        Some("2028-01-31")
    );
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("project-goal", cx);
        w.click("deadline", cx);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        w.press("backspace", cx);
        w.click("save-goal", cx);
    })
    .unwrap();
    assert_eq!(open().goal.deadline(), None);
    assert_eq!(open().goal.words(), Some(500));
}

#[gpui_kit::test]
fn project_structure_dialog_preserves_active_sheet_after_reorder(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Project::create(tmp.path(), "Move", super::Kind::Book, "A\nB", None).unwrap();
    p.save_draft(0, "First draft").unwrap();
    let mut copy: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(p.root().join("Manuscript.json")).unwrap())
            .unwrap();
    copy["chapters"].as_array_mut().unwrap().reverse();
    std::fs::write(
        p.root().join("Manuscript (conflicted copy).json"),
        copy.to_string(),
    )
    .unwrap();
    let (handle, view) = editor(cx, Some(p), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("review-structure", cx);
        w.render_frame(cx);
        w.click("later-structure", cx);
        w.click("review-structure", cx);
        w.render_frame(cx);
        w.click(("use-structure", 1usize), cx);
        assert_eq!(view.read(cx).current, 1);
        assert_eq!(view.read(cx).field.read(cx).value().as_ref(), "First draft");
        assert!(
            view.read(cx)
                .project
                .as_ref()
                .unwrap()
                .structure_review()
                .is_none()
        );
    })
    .unwrap();
    assert_eq!(
        Project::open(&tmp.path().join("Move")).unwrap().drafts[0].chapter,
        "B"
    );
}

#[gpui_kit::test]
fn writing_session_and_bulk_edit(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let p = Project::create(tmp.path(), "Book", super::Kind::Book, "One\nTwo", None).unwrap();
    let (handle, view) = editor(cx, Some(p), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("first line", cx);
        w.click("session", cx);
        w.input("500", cx);
        w.click("save-session", cx);
        assert_eq!(view.read(cx).session_words, 2);
        assert_eq!(view.read(cx).session_goal, Some(500));
        w.click("typewriter", cx);
        assert!(view.read(cx).typewriter);
        w.drag_to(("draft", 0usize), ("draft", 1usize), cx);
        assert_eq!(view.read(cx).current, 1);
        view.update(cx, |e, cx| {
            e.open_form(super::workspace::SidebarAction::Replace(false), w, cx)
        });
        w.input("first", cx);
        w.click("replace", cx);
        w.input("second", cx);
        w.click("save-find", cx);
        assert_eq!(view.read(cx).field.read(cx).value().as_ref(), "first line");
        w.click("save-find", cx);
        assert_eq!(view.read(cx).field.read(cx).value().as_ref(), "second line");
    })
    .unwrap()
}

#[gpui_kit::test]
fn typewriter_at_edges(cx: &mut TestAppContext) {
    let text = "Line of prose.\n".repeat(120);
    let (handle, view) = editor(cx, None, &text);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        let input = view.read(cx).field.clone();
        let center = input.read(cx).input_bounds().center().y;
        w.click("typewriter", cx);
        for pos in [0, text.len() / 2, text.len()] {
            input.update(cx, |f, cx| f.set_selected_range(pos..pos, cx));
            for _ in 0..5 {
                w.render_frame(cx);
            }
            let caret = input
                .read(cx)
                .prepaint_caret_geometry()
                .unwrap()
                .cursor_bounds()
                .center()
                .y;
            assert!(
                (caret - center).abs() < gpui::px(20.),
                "caret {caret:?}, center {center:?}, shift {:?} at {pos}",
                view.read(cx).caret_shift
            );
        }
    })
    .unwrap()
}

#[cfg(unix)]
#[gpui_kit::test]
fn symlink_backup_warning_keeps_the_project_editable(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let p = Project::create(tmp.path(), "Book", super::Kind::Book, "First", None).unwrap();
    std::os::unix::fs::symlink("Manuscript.json", p.root().join("link")).unwrap();
    let (handle, view) = editor(cx, Some(p), "");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(
            view.read(cx)
                .error
                .as_deref()
                .unwrap()
                .contains("Backup failed")
        );
        assert!(!view.read(cx).readonly());
        w.input("still writing", cx);
        assert!(view.update(cx, |e, cx| e.flush(cx)));
    })
    .unwrap();
    assert_eq!(
        Project::open(&tmp.path().join("Book")).unwrap().drafts[0].text,
        "still writing"
    );
}

#[gpui_kit::test]
fn application_menus_follow_the_active_editor(cx: &mut TestAppContext) {
    use super::menus::*;
    let (handle, view) = editor(cx, None, "Draft");
    cx.update_window(handle.into(), |_, w, cx| {
        let menus = cx.get_menus().unwrap_or_default();
        let menus = if cx.platform_info().is_mac() {
            &menus[..]
        } else {
            gpui::component::GlobalState::global(cx).app_menus()
        };
        assert_eq!(
            menus.iter().map(|m| m.name.as_ref()).collect::<Vec<_>>(),
            [
                "Lumen",
                "File",
                "Edit",
                "Format",
                "View",
                "Manuscript",
                "Window",
                "Help"
            ]
        );
        w.render_frame(cx);
        assert!(!w.is_action_available(&Save, cx));
        assert!(!w.is_action_available(&Bold, cx));
        view.read(cx)
            .field
            .clone()
            .update(cx, |f, cx| f.set_selected_range(0..5, cx));
        w.render_frame(cx);
        assert!(w.is_action_available(&Bold, cx));
    })
    .unwrap();
    cx.dispatch_action(handle.into(), Bold);
    cx.update_window(handle.into(), |_, w, cx| {
        assert_eq!(view.read(cx).field.read(cx).value().as_ref(), "**Draft**");
        w.render_frame(cx);
    })
    .unwrap();
    cx.dispatch_action(handle.into(), NewProject);
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(view.read(cx).wizard.is_some());
        assert!(w.is_action_available(&OpenProject, cx));
        assert!(!w.is_action_available(&Heading, cx));
        assert!(!w.is_action_available(&PreviewExport, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn window_menu_bar_preserves_the_draft_selection(cx: &mut TestAppContext) {
    cx.set_platform_info(gpui::PlatformInfo {
        os: gpui::OperatingSystem::Windows,
        target: gpui::PlatformTarget::Native,
    });
    let (handle, view) = editor(cx, None, "Draft");
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        view.read(cx)
            .field
            .clone()
            .update(cx, |f, cx| f.set_selected_range(0..5, cx));
        w.render_frame(cx);
        w.within(3usize).click("menu", cx);
        w.render_frame(cx);
        let bold = w.within("popup-menu").find_by_label("Bold");
        assert_ne!(bold.disabled(), Some(true));
        w.within("popup-menu").click(0usize, cx);
        w.render_frame(cx);
    })
    .unwrap();
    cx.update_window(handle.into(), |_, _, cx| {
        assert_eq!(view.read(cx).field.read(cx).value().as_ref(), "**Draft**");
    })
    .unwrap();
}
