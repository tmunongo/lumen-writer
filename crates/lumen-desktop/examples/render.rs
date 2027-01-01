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
    cx.update(lumen_desktop::menus::init);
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
        let tmp = tempfile::tempdir().unwrap();
        for (name, width, height) in [
            ("wizard", 1080., 740.),
            ("compact", 800., 590.),
            ("workspace", 1080., 740.),
            ("writing", 1080., 740.),
            ("structure", 800., 590.),
            ("history", 1080., 740.),
            ("history-narrow", 800., 590.),
            ("chapter", 800., 590.),
        ] {
            let handle = cx
                .open_window(size(px(width), px(height)), |window, cx| {
                    let editor = if name == "structure" || name == "writing" || name == "chapter" || name.starts_with("history") {
                        let mut book = lumen_core::Project::create(
                            tmp.path(),
                            if name=="structure"||name.starts_with("history"){name} else if name == "chapter" {
                                "Night watch"
                            } else {
                                "The Crossing"
                            },
                            lumen_core::Kind::Book,
                            "The harbour\nA change of wind\nLandfall",
                            (name == "writing").then_some(1200),
                        )
                        .unwrap();
                        let sample = lumen_core::Project::open(
                            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Book"),
                        )
                        .unwrap();
                        book.save_note(0, &sample.notes[&sample.drafts[0].chapter_id])
                            .unwrap();
                        book.keep_source(
                            0,
                            None,
                            sample.sources[0].details.clone(),
                            "Compare the two observations.",
                        )
                        .unwrap();
                        let text = SAMPLE.replace(
                            &sample.source_marker(0).unwrap(),
                            &book.source_marker(0).unwrap(),
                        );
                        book.save_draft(0, &text).unwrap();
                        if name=="writing" {
                            let note=&sample.comments[0];
                            book.add_comment(0,note.anchor.locate(&text).unwrap(),&note.comment).unwrap();
                        }
                        if name=="structure" {
                            let mut other:serde_json::Value=serde_json::from_str(&std::fs::read_to_string(book.root().join("Manuscript.json")).unwrap()).unwrap();
                            other["chapters"][0]["title"]="Departure".into();
                            other["chapters"].as_array_mut().unwrap().swap(1,2);
                            std::fs::write(book.root().join("Manuscript (conflict).json"),other.to_string()).unwrap();
                        }
                        book.enable_history(&tmp.path().join("history-data")).unwrap();
                        if name.starts_with("history"){
                            book.save_draft(0,"The harbour was quiet.\n\nShe waited until sunrise before boarding the ferry.").unwrap();
                            book.checkpoint(0,"Session").unwrap();
                            let mut other=lumen_core::Project::open(book.root()).unwrap();
                            other.save_draft(0,"The harbour was quiet.\n\nShe waited until the last ferry had disappeared.").unwrap();
                            book.check_draft(0).unwrap();
                        }
                        if name == "writing" {
                            book.update_goal(Some(0), Some(180),Some("2028-03-01")).unwrap();
                        }
                        cx.new(|cx| Editor::new(Some(book), "", window, cx))
                    } else if name == "workspace" {
                        let book = lumen_core::Project::open(
                            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Book"),
                        )
                        .unwrap();
                        cx.new(|cx| Editor::new(Some(book), "", window, cx))
                    } else {
                        cx.new(|cx| Editor::welcome(window, cx))
                    };
                    cx.new(|cx| base::Root::new(editor, window, cx))
                })
                .unwrap()
                .into();
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                if name == "structure" {
                    window.click("review-structure", cx);
                } else if name.starts_with("history") {
                    window.click("review", cx);
                } else if name == "compact" {
                    window.click("script", cx);
                } else if name == "chapter" {
                    window.click("add-chapter", cx);
                    window.input("The last crossing", cx);
                }
                window.render_frame(cx);
            })
            .unwrap();
            cx.run_until_parked();
            cx.update_window(handle, |_, window, cx| window.render_frame(cx))
                .unwrap();
            let frame = cx.capture_screenshot(handle).unwrap();
            if name == "structure" || name.starts_with("history") {
                frame.save(path.join(format!("{name}.png"))).unwrap();
                continue;
            }
            // In headless mode the single theme surface must run uninterrupted around the paper.
            let surface = frame.get_pixel(6, 12);
            assert_eq!(surface, frame.get_pixel(frame.width() / 2, 3));
            assert!((12..80).all(|y| frame.get_pixel(6, y) == surface));
            let paper = frame.get_pixel(frame.width() - 20, frame.height() / 2);
            assert_ne!(paper, surface);
            assert_eq!(paper[3], 255);
            frame.save(path.join(format!("{name}.png"))).unwrap();
            if name == "workspace" || name == "chapter" {
                cx.update_window(handle, |_, w, cx| {
                    if name == "chapter" {
                        w.click("cancel-chapter", cx);
                    }
                    w.click("preview", cx);
                })
                .unwrap();
                cx.run_until_parked();
                cx.update_window(handle, |_, w, cx| w.render_frame(cx))
                    .unwrap();
                cx.capture_screenshot(handle)
                    .unwrap()
                    .save(path.join(format!("preview-{name}.png")))
                    .unwrap();
                if name == "workspace" {
                    cx.update_window(handle, |_, w, cx| w.click("export", cx))
                        .unwrap();
                    cx.run_until_parked();
                    cx.update_window(handle, |_, w, cx| w.render_frame(cx))
                        .unwrap();
                    cx.capture_screenshot(handle)
                        .unwrap()
                        .save(path.join("export.png"))
                        .unwrap();
                    cx.update_window(handle, |_, w, cx| w.press("escape", cx))
                        .unwrap();
                    cx.run_until_parked();
                }
                if name == "workspace" {
                    for label in ["Preset", "Chapters"] {
                        cx.update_window(handle, |_, w, cx| {
                            w.click(label, cx);
                            w.click(1usize, cx);
                        })
                        .unwrap();
                        cx.run_until_parked();
                    }
                    cx.update_window(handle, |_, w, cx| {
                        w.click("compile-author", cx);
                        w.input("A. Writer", cx);
                    })
                    .unwrap();
                    cx.run_until_parked();
                    cx.update_window(handle, |_, w, cx| {
                        w.click("Table of contents", cx);
                        w.render_frame(cx);
                    })
                    .unwrap();
                    cx.advance_clock(std::time::Duration::from_millis(400));
                    cx.run_until_parked();
                    cx.update_window(handle, |_, w, cx| w.render_frame(cx))
                        .unwrap();
                    cx.capture_screenshot(handle)
                        .unwrap()
                        .save(path.join("compile.png"))
                        .unwrap();
                    cx.update_window(handle, |_, w, cx| {
                        w.click("Contents", cx);
                        w.click(("include-chapter", 0usize), cx);
                        w.render_frame(cx);
                    })
                    .unwrap();
                    cx.capture_screenshot(handle)
                        .unwrap()
                        .save(path.join("selection.png"))
                        .unwrap();
                }
                cx.update_window(handle, |_, w, cx| {
                    w.click("read-through", cx);
                    w.click("checks", cx);
                    w.render_frame(cx);
                })
                .unwrap();
                cx.capture_screenshot(handle)
                    .unwrap()
                    .save(path.join(format!("reading-{name}.png")))
                    .unwrap();
                cx.update_window(handle, |_, w, cx| w.click("done-preview", cx))
                    .unwrap();
                cx.run_until_parked();
            }
            if name == "writing" {
                cx.update_window(handle, |_, w, cx| {
                    cx.set_reduce_motion(true);
                    w.click("format", cx);
                    w.render_frame(cx);
                })
                .unwrap();
                cx.run_until_parked();
                cx.update_window(handle, |_, w, cx| w.render_frame(cx))
                    .unwrap();
                cx.capture_screenshot(handle)
                    .unwrap()
                    .save(path.join("format.png"))
                    .unwrap();
                cx.update_window(handle, |_, w, cx| w.press("escape", cx))
                    .unwrap();
                cx.run_until_parked();
            }
            if matches!(name, "writing" | "chapter") {
                if name == "chapter" {
                    cx.update_window(handle, |_, w, cx| {
                        w.render_frame(cx);
                    })
                    .unwrap();
                    cx.capture_screenshot(handle)
                        .unwrap()
                        .save(path.join("unset-goals.png"))
                        .unwrap();
                }
                cx.update_window(handle, |_, w, cx| {
                    w.click("research", cx);
                    w.render_frame(cx);
                })
                .unwrap();
                cx.capture_screenshot(handle)
                    .unwrap()
                    .save(path.join(format!("research-{name}.png")))
                    .unwrap();
                if name == "writing" {
                    for tab in ["comments", "sources"] {
                        cx.update_window(handle, |_, w, cx| {
                            w.click(tab, cx);
                            w.render_frame(cx);
                        })
                        .unwrap();
                        cx.capture_screenshot(handle)
                            .unwrap()
                            .save(path.join(format!("{tab}.png")))
                            .unwrap();
                    }
                }
                if name == "chapter" {
                    cx.update_window(handle, |_, w, cx| {
                        cx.set_reduce_motion(true);
                        w.click(("edit-source", 0usize), cx);
                        w.render_frame(cx);
                    })
                    .unwrap();
                    cx.advance_clock(std::time::Duration::from_millis(400));
                    cx.run_until_parked();
                    cx.update_window(handle, |_, w, cx| w.render_frame(cx))
                        .unwrap();
                    cx.capture_screenshot(handle)
                        .unwrap()
                        .save(path.join("source-form.png"))
                        .unwrap();
                    continue;
                }
                cx.update_window(handle, |_, w, cx| w.click("close-research", cx))
                    .unwrap();
            }
            if name == "writing" {
                cx.update_window(handle, |_, w, cx| {
                    w.hover("draft-actions", cx);
                    w.render_frame(cx);
                })
                .unwrap();
                cx.capture_screenshot(handle)
                    .unwrap()
                    .save(path.join("draft-actions.png"))
                    .unwrap();
                let row = cx
                    .update_window(handle, |_, w, cx| {
                        w.hover(("draft", 0usize), cx);
                        w.find(("draft", 0usize)).bounds()
                    })
                    .unwrap();
                let hovered = cx.capture_screenshot(handle).unwrap();
                let x = f32::from(row.left() + px(6.)) as u32;
                let y = f32::from(row.center().y) as u32;
                assert_eq!(frame.get_pixel(x, y), hovered.get_pixel(x, y));
                cx.update(|cx| {
                    gpui::component::Theme::change(gpui::component::ThemeMode::Dark, None, cx)
                });
                cx.update_window(handle, |_, w, cx| w.render_frame(cx))
                    .unwrap();
                let dark = cx.capture_screenshot(handle).unwrap();
                let paper = dark.get_pixel(dark.width() - 20, dark.height() / 2);
                assert_eq!(paper[3], 255);
                assert!((32..=48).contains(&paper[0]));
                dark.save(path.join("dark.png")).unwrap();
            }
        }
    }
    assert!(
        amber > 100,
        "Missing amber comment underline ({amber} pixels)"
    );
}
