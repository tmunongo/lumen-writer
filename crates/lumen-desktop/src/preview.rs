use super::*;
use gpui::{
    base::text::TextView,
    component::{Selectable, TitleBar},
};

pub(super) struct Preview {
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
            text,
            chapter,
            focus,
        });
        cx.notify();
    }

    pub(super) fn close_preview(&mut self, w: &mut Window, cx: &mut Context<Self>) {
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
                        .selected(preview.chapter == chapter)
                        .label(label)
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.open_preview(chapter, w, cx)),
                        ),
                );
            }
        }
        bar.child(div().flex_1()).child(
            div().mx_3().child(
                Button::new("done-preview")
                    .small()
                    .primary()
                    .label("Done")
                    .on_click(cx.listener(|this, _, w, cx| this.close_preview(w, cx))),
            ),
        )
    }

    pub(super) fn preview_page(&self, preview: &Preview, cx: &App) -> Div {
        self.paper(cx)
            .track_focus(&preview.focus)
            .min_h_0()
            .flex()
            .justify_center()
            .px_8()
            .py_6()
            .child(
                div()
                    .max_w(px(680.))
                    .size_full()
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
