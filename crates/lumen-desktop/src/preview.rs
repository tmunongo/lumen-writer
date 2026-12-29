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
    ShootingCopy,
}

pub(super) struct Preview {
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
        let text = match &self.project {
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
            saving: false,
            status: None,
            text,
            chapter,
            focus,
        });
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
        bar = bar.child(
            div()
                .flex_1()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child("Preview"),
        );
        if self.project.as_ref().is_some_and(|p| p.kind == Kind::Book) {
            for (chapter, label) in [(false, "Manuscript"), (true, "Chapter")] {
                bar = bar.child(
                    Button::new(label)
                        .small()
                        .ghost()
                        .disabled(preview.saving)
                        .selected(preview.chapter == chapter)
                        .label(label)
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.open_preview(chapter, w, cx)),
                        ),
                );
            }
        }
        bar.child(div().flex_1())
            .child(self.export_menu(preview, cx))
            .child(
                div().mx_3().child(
                    Button::new("done-preview")
                        .small()
                        .primary()
                        .label("Done")
                        .disabled(preview.saving)
                        .on_click(cx.listener(|this, _, w, cx| this.close_preview(w, cx))),
                ),
            )
    }

    pub(super) fn preview_page(&self, preview: &Preview, cx: &App) -> Div {
        self.paper(cx)
            .track_focus(&preview.focus)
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
                    .font_family("Georgia")
                    .text_size(px(18.))
                    .line_height(px(30.))
                    .when(preview.text.trim().is_empty(), |v| {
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
            )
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
            .disabled(preview.saving)
            .label("Export")
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                let choices = if script {
                    [
                        (Export::Copy, "Copy Narration"),
                        (Export::Text, "Save Narration as Text…"),
                        (Export::ShootingCopy, "Save Shooting Copy as HTML…"),
                    ]
                } else {
                    [
                        (Export::Copy, "Copy Markdown"),
                        (Export::Text, "Save Markdown…"),
                        (Export::Pdf, "Save Reading PDF…"),
                    ]
                };
                for (action, label) in choices {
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
        let text = preview.text.clone();
        let project = self.project.as_ref();
        let script = project.is_some_and(|p| p.kind == Kind::YoutubeScript);
        let mut name = project
            .map_or("Practice draft", |p| {
                if preview.chapter {
                    &p.drafts[self.current].chapter
                } else {
                    &p.title
                }
            })
            .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-");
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
                        editor.project.as_ref().unwrap().shooting_copy()
                    })
                    .map_err(std::io::Error::other)??
                    .into()
                } else {
                    text
                };
                cx.background_executor()
                    .spawn(async move {
                        let pdf;
                        let bytes = if matches!(action, Export::Pdf) {
                            pdf = lumen_core::export::reading_pdf(&content)?;
                            &pdf[..]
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
