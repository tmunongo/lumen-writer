mod compile;
use super::*;
use gpui::{
    base::text::TextView,
    component::{
        Disableable, Selectable, TitleBar,
        menu::{DropdownMenu, PopupMenuItem},
    },
};

#[derive(Clone, Copy)]
enum Export {
    Copy,
    Text,
    Pdf,
    Word,
    Epub,
    ShootingCopy,
}

pub(super) struct Preview {
    panel: Option<compile::Panel>,
    reading: Option<Reading>,
    saving: bool,
    status: Option<String>,
    pub(super) text: SharedString,
    chapter: bool,
    focus: FocusHandle,
}

impl Editor {
    pub(super) fn open_preview(&mut self, chapter: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.field.read(cx).is_composing() || !self.flush(cx) {
            return;
        }
        if let Some(preview) = &mut self.preview {
            preview.chapter = chapter;
            preview.focus.focus(w, cx);
            self.configure(cx, |_| {});
            return;
        }
        let mut panel = None;
        let text = match &self.project {
            Some(p) if p.kind == Kind::Book => {
                match compile::Panel::new(p, w, cx) {
                    Ok(state) => panel = Some(state),
                    Err(e) => {
                        self.error = Some(format!("Cannot read compile settings. {e}"));
                        cx.notify();
                        return;
                    }
                }
                "".into()
            }
            Some(p) => match p.publication(chapter.then_some(self.current)) {
                Ok(text) => text.into(),
                Err(e) => {
                    self.preview = None;
                    self.error = Some(e.to_string());
                    self.field.update(cx, |input, cx| input.focus(w, cx));
                    cx.notify();
                    return;
                }
            },
            None => {
                let mut text = self.field.read(cx).value().to_string();
                for (range, style) in spans(&text).into_iter().rev() {
                    if let Style::Source(number) = style {
                        text.replace_range(range, &format!("[{number}]"));
                    }
                }
                text.into()
            }
        };
        let focus = cx.focus_handle();
        focus.focus(w, cx);
        self.preview = Some(Preview {
            panel,
            reading: None,
            saving: false,
            status: None,
            text,
            chapter,
            focus,
        });
        self.configure(cx, |_| {});
        cx.notify();
    }

    pub(super) fn close_preview(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.preview.as_ref().is_some_and(|p| p.saving) {
            return;
        }
        self.preview = None;
        self.field.update(cx, |input, cx| input.focus(w, cx));
        cx.notify();
    }

    pub(super) fn preview_bar(
        &self,
        mut bar: TitleBar,
        preview: &Preview,
        cx: &mut Context<Self>,
    ) -> TitleBar {
        if let Some(reading) = &preview.reading {
            return bar
                .child(
                    layout::titlebar_button("back-preview")
                        .ghost()
                        .label("Back to preview")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.preview.as_mut().unwrap().reading = None;
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .text_center()
                        .text_sm()
                        .child(reading.duration.clone()),
                )
                .child(
                    layout::titlebar_button("checks")
                        .ghost()
                        .selected(reading.checks)
                        .label(format!("Prose checks ({})", reading.count))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let reading = this.preview.as_mut().unwrap().reading.as_mut().unwrap();
                            reading.checks = !reading.checks;
                            cx.notify();
                        })),
                )
                .child(
                    div().mx_3().child(
                        layout::titlebar_button("done-preview")
                            .primary()
                            .label("Done")
                            .on_click(cx.listener(|this, _, w, cx| this.close_preview(w, cx))),
                    ),
                );
        }
        bar = bar.child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .when_some(preview.panel.as_ref(), |v, panel| {
                    v.child(
                        layout::titlebar_button("compile")
                            .ghost()
                            .label("Compile")
                            .selected(panel.visible)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let panel = this.preview.as_mut().unwrap().panel.as_mut().unwrap();
                                panel.visible = !panel.visible;
                                cx.notify();
                            })),
                    )
                })
                .when(preview.panel.is_none(), |v| v.child("Preview")),
        );
        if self.project.as_ref().is_some_and(|p| p.kind == Kind::Book) {
            for (chapter, label) in [(false, "Manuscript"), (true, "Chapter")] {
                bar = bar.child(
                    layout::titlebar_button(label)
                        .ghost()
                        .disabled(preview.saving)
                        .selected(preview.chapter == chapter)
                        .label(
                            if !chapter
                                && preview
                                    .panel
                                    .as_ref()
                                    .is_some_and(|p| !p.settings.excluded.is_empty())
                            {
                                "Selection"
                            } else {
                                label
                            },
                        )
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.open_preview(chapter, w, cx)),
                        ),
                );
            }
        }
        if self.project.is_some() {
            bar = bar.child(
                layout::titlebar_button("read-through")
                    .ghost()
                    .disabled(preview.saving)
                    .label("Read through")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let (Some(p), Some(preview)) = (&this.project, &mut this.preview) {
                            preview.reading = Some(Reading::new(p));
                            cx.notify();
                        }
                    })),
            );
        }
        bar.child(div().flex_1())
            .child(div().occlude().child(self.export_menu(preview, cx)))
            .child(
                div().mx_3().child(
                    layout::titlebar_button("done-preview")
                        .primary()
                        .label("Done")
                        .disabled(preview.saving)
                        .on_click(cx.listener(|this, _, w, cx| this.close_preview(w, cx))),
                ),
            )
    }

    pub(super) fn preview_page(&self, preview: &Preview, cx: &mut Context<Self>) -> Div {
        if let Some(reading) = &preview.reading {
            return self.reading_page(preview, reading, cx);
        }
        let panel = preview.panel.as_ref();
        let visible = panel.filter(|p| p.visible);
        let error = panel.and_then(|p| p.error.clone());
        let (font, size, height) = panel.map_or(("Georgia", 18., 30.), |p| {
            let size = p.settings.points as f32 * 1.5;
            (
                p.settings.typeface.name(),
                size,
                size * p.settings.spacing.factor(),
            )
        });
        let paper = self
            .paper(cx)
            .when(visible.is_some(), |v| v.rounded_tl(px(16.)))
            .when_some(error.clone(), |v, e| {
                v.child(div().text_color(cx.theme().danger).text_sm().child(e))
            })
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .when_some(preview.status.clone(), |v, status| {
                v.child(div().text_sm().pb_3().child(status))
            })
            .px_8()
            .py_6()
            .child(
                div()
                    .max_w(px(680.))
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .font_family(font)
                    .text_size(px(size))
                    .line_height(px(height))
                    .when(error.is_none() && preview.text.trim().is_empty(), |v| {
                        v.child("Start writing to see your preview.")
                    })
                    .when(!preview.text.trim().is_empty(), |v| {
                        v.child(
                            TextView::markdown(
                                if preview.chapter {
                                    "preview-chapter"
                                } else {
                                    "preview-document"
                                },
                                preview.text.clone(),
                            )
                            .markdown_raw_html(false)
                            // Opening a manuscript must never fetch an external image.
                            .image_source(|_| ImageSource::Custom(std::sync::Arc::new(|_, _| None)))
                            .on_link_click(|url, _, _, cx| {
                                if url.starts_with("https://") || url.starts_with("http://") {
                                    cx.open_url(url);
                                }
                            })
                            .scrollable(true)
                            .selectable(true)
                            .size_full(),
                        )
                    }),
            );
        div()
            .track_focus(&preview.focus)
            .flex()
            .flex_1()
            .min_h_0()
            .when_some(visible, |v, panel| {
                v.child(self.compile_panel(preview, panel, cx))
            })
            .child(paper)
    }
}

impl Editor {
    fn export_menu(&self, preview: &Preview, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let script = self
            .project
            .as_ref()
            .is_some_and(|p| p.kind == Kind::YoutubeScript);
        let editor = cx.entity();
        Button::new("export")
            .small()
            .ghost()
            .disabled(preview.saving || preview.panel.as_ref().is_some_and(|p| p.error.is_some()))
            .label("Export")
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                let choices: &[(Export, &str)] = if script {
                    &[
                        (Export::Copy, "Copy Narration"),
                        (Export::Text, "Save Narration as Text…"),
                        (Export::ShootingCopy, "Save Shooting Copy as HTML…"),
                    ]
                } else {
                    &[
                        (Export::Copy, "Copy Markdown"),
                        (Export::Text, "Save Markdown…"),
                        (Export::Pdf, "Save PDF…"),
                        (Export::Word, "Save Word document…"),
                        (Export::Epub, "Save EPUB…"),
                    ]
                };
                for &(action, label) in choices {
                    let editor = editor.clone();
                    menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                        editor.update(cx, |editor, cx| editor.export(action, cx));
                    }));
                }
                menu
            })
    }

    fn export(&mut self, action: Export, cx: &mut Context<Self>) {
        let Some(preview) = self.preview.as_mut().filter(|p| !p.saving) else {
            return;
        };
        if preview.panel.as_ref().is_some_and(|p| p.error.is_some()) {
            return;
        }
        let layout = preview.panel.as_ref().map(|p| {
            let mut settings = p.settings.clone();
            settings.title_page &= !preview.chapter;
            (settings, p.page_starts.clone())
        });
        let text = preview.text.clone();
        let project = self.project.as_ref();
        let script = project.is_some_and(|p| p.kind == Kind::YoutubeScript);
        let title = project
            .map_or("Practice draft", |p| {
                if preview.chapter {
                    &p.drafts[self.current].chapter
                } else {
                    &p.title
                }
            })
            .to_owned();
        let mut name = title.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-");
        let extension = match action {
            Export::Copy => {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                preview.status = Some("Copied to clipboard".into());
                cx.notify();
                return;
            }
            Export::Text if script => {
                name.push_str(" - Narration");
                "txt"
            }
            Export::Text => "md",
            Export::Pdf => "pdf",
            Export::Word => "docx",
            Export::Epub => "epub",
            Export::ShootingCopy => {
                name.push_str(" - Shooting Copy");
                "html"
            }
        };
        let directory = project
            .and_then(|p| p.root().parent())
            .map(|p| p.to_owned())
            .or_else(dirs::document_dir)
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let choice = cx.prompt_for_new_path(&directory, Some(&format!("{name}.{extension}")));
        preview.saving = true;
        preview.status = Some("Exporting…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result: std::io::Result<Option<String>> = async {
                let Some(mut path) = choice
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .ok_or_else(|| std::io::Error::other("Could not open the save dialog."))?
                else {
                    return Ok(None);
                };
                if path.extension().is_none() {
                    path.set_extension(extension);
                } else if !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(extension))
                {
                    return Err(std::io::Error::other(format!(
                        "Use the .{extension} file extension."
                    )));
                }
                let content = if matches!(action, Export::ShootingCopy) {
                    this.read_with(cx, |editor, _| {
                        editor
                            .project
                            .as_ref()
                            .ok_or_else(|| std::io::Error::other("The script is no longer open."))?
                            .shooting_copy()
                    })
                    .map_err(std::io::Error::other)??
                    .into()
                } else {
                    text
                };
                cx.background_executor()
                    .spawn(async move {
                        let pdf;
                        let package;
                        let bytes = if matches!(action, Export::Pdf) {
                            pdf = match layout {
                                Some((settings, starts)) => {
                                    lumen_core::export::formatted_pdf(&content, &settings, &starts)?
                                }
                                None => lumen_core::export::reading_pdf(&content)?,
                            };
                            &pdf[..]
                        } else if matches!(action, Export::Word | Export::Epub) {
                            package = if matches!(action, Export::Word) {
                                lumen_core::export::docx(
                                    &content,
                                    layout.as_ref().map_or(&[], |(_, s)| s.as_slice()),
                                )?
                            } else {
                                lumen_core::export::epub(&content, &title)?
                            };
                            &package[..]
                        } else {
                            content.as_bytes()
                        };
                        lumen_core::export::save(&path, bytes)?;
                        Ok(Some(format!(
                            "Saved {}",
                            path.file_name().unwrap_or_default().to_string_lossy()
                        )))
                    })
                    .await
            }
            .await;
            let _ = this.update(cx, |editor, cx| {
                if let Some(preview) = &mut editor.preview {
                    preview.saving = false;
                    preview.status = result.unwrap_or_else(|e| Some(e.to_string()));
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

struct Reading {
    drafts: Vec<(SharedString, Vec<lumen_core::revision::Finding>)>,
    checks: bool,
    count: usize,
    duration: String,
}

impl Reading {
    fn new(p: &Project) -> Self {
        let mut words = 0usize;
        let mut count = 0;
        let drafts = p
            .drafts
            .iter()
            .map(|d| {
                let text = d.reading_text();
                words += text.split_whitespace().count();
                let findings = lumen_core::revision::examine(&d.text);
                count += findings.len();
                (text.into(), findings)
            })
            .collect();
        let (speed, label) = if p.kind == Kind::YoutubeScript {
            (150, "narration")
        } else {
            (250, "read")
        };
        let seconds = (words * 60).div_ceil(speed);
        Self {
            drafts,
            checks: false,
            count,
            duration: format!(
                "{words} words · ~{}:{:02} {label}",
                seconds / 60,
                seconds % 60
            ),
        }
    }
}

impl Editor {
    fn reading_page(&self, preview: &Preview, reading: &Reading, cx: &mut Context<Self>) -> Div {
        let p = self.project.as_ref().unwrap();
        let mut body = div().max_w(px(680.)).w_full().py_6();
        let mut checks = div()
            .id("findings")
            .w(px(270.))
            .flex_shrink_0()
            .h_full()
            .overflow_y_scroll()
            .p_4()
            .text_sm();
        if reading.count == 0 {
            checks = checks.child("No long sentences, repeated wording or common adverbs found.");
        }
        let mut number = 0usize;
        for (i, (text, findings)) in reading.drafts.iter().enumerate() {
            let d = &p.drafts[i];
            let title = if p.kind == Kind::Book {
                format!("{} · {}", d.chapter, d.title)
            } else {
                d.title.clone()
            };
            body = body
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .mt_5()
                        .mb_3()
                        .child(
                            div()
                                .flex_1()
                                .child(title.clone())
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(
                            Button::new(("read-draft", i))
                                .ghost()
                                .small()
                                .label("Open draft")
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.close_preview(w, cx);
                                    this.navigate(i, w, cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .font_family("Georgia")
                        .text_size(px(18.))
                        .line_height(px(30.))
                        .child(text.clone()),
                );
            if reading.checks && !findings.is_empty() {
                checks = checks.child(
                    div()
                        .mt_3()
                        .mb_2()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                );
                for f in findings {
                    let range = f.range.clone();
                    let label = format!("{} · {}", f.label, &d.text[range.clone()]);
                    checks = checks.child(
                        Button::new(("finding", number))
                            .ghost()
                            .small()
                            .w_full()
                            .accessibility_label(label.clone())
                            .child(div().w_full().truncate().child(label))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.close_preview(w, cx);
                                let before = this.project.as_ref().unwrap().drafts[i].text.clone();
                                this.navigate(i, w, cx);
                                if this.current == i
                                    && this.field.read(cx).value().as_ref() == before
                                {
                                    this.field.update(cx, |v, cx| {
                                        v.set_selected_range(range.clone(), cx)
                                    });
                                }
                            })),
                    );
                    number += 1;
                }
            }
        }
        div()
            .track_focus(&preview.focus)
            .flex()
            .flex_1()
            .min_h_0()
            .when(reading.checks, |v| v.child(checks))
            .child(
                self.paper(cx).child(
                    div()
                        .id("continuous-reader")
                        .size_full()
                        .overflow_y_scroll()
                        .px_8()
                        .child(div().flex().justify_center().child(body)),
                ),
            )
    }
}
