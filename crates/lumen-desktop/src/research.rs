use super::*;
use gpui::component::{WindowExt, input::Input};
use lumen_core::SourceDetails;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Copy)]
pub(super) enum Edit {
    Note,
    Source(Option<usize>),
    Detach(usize),
}

impl Editor {
    pub(super) fn open_citation(
        &mut self,
        event: &gpui::component::input::InlineTokenClickEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.token().id() != "source" {
            return;
        }
        let Some(project) = self.project.as_ref().filter(|p| p.kind == Kind::Book) else {
            return;
        };
        let Some(index) = project.source_for_marker(event.token().text()) else {
            return;
        };
        if matches!(event.click(), ClickEvent::Mouse(_))
            && let Some(position) = self.before_citation.take()
        {
            self.field
                .update(cx, |field, cx| position.restore(field, cx));
        }
        self.cited_source = Some(index);
        self.research = true;
        self.focus = false;
        self.field.update(cx, |field, cx| field.focus(w, cx));
        cx.notify();
    }

    pub(super) fn toggle_research(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.project.as_ref().is_none_or(|p| p.kind != Kind::Book) {
            return;
        }
        self.cited_source = None;
        self.research = !self.research || self.focus;
        self.focus = false;
        self.field.update(cx, |input, cx| input.focus(w, cx));
        cx.notify();
    }

    fn insert_marker(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project.as_ref().filter(|p| p.writable()) else {
            return;
        };
        if self.readonly() {
            return;
        }
        let Some(marker) = project.source_marker(index) else {
            return;
        };
        if self.field.read(cx).is_composing() {
            return;
        }
        self.field.update(cx, |input, cx| {
            let end = input.selected_range().end;
            input.set_selected_range(end..end, cx);
            input.replace(marker, w, cx);
            input.focus(w, cx);
        });
        self.edited(cx);
    }

    pub(super) fn research_panel(&self, p: &Project, cx: &mut Context<Self>) -> Div {
        let chapter = &p.drafts[self.current];
        let note = p.notes.get(&chapter.chapter_id).filter(|s| !s.is_empty());
        let muted = cx.theme().muted_foreground;
        let line = cx.theme().border;
        let heading = |text: &'static str| {
            div().flex().items_center().justify_between().child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text),
            )
        };
        let mut body = div()
            .id(("research-body", self.current))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .text_sm()
            .child(heading("Chapter notes").when(p.writable(), |v| {
                v.child(
                    Button::new("edit-note")
                        .small()
                        .ghost()
                        .label(if note.is_some() { "Edit" } else { "Add" })
                        .on_click(
                            cx.listener(|this, _, w, cx| this.research_dialog(Edit::Note, w, cx)),
                        ),
                )
            }))
            .child(
                div()
                    .mt_2()
                    .pb_4()
                    .border_b_1()
                    .border_color(line)
                    .when(note.is_none(), |v| v.text_color(muted))
                    .child(
                        note.cloned()
                            .unwrap_or_else(|| "No private notes for this chapter.".into()),
                    ),
            )
            .child(heading("Sources").mt_4().when(p.writable(), |v| {
                v.child(
                    Button::new("add-source")
                        .small()
                        .ghost()
                        .label("Add source")
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.research_dialog(Edit::Source(None), w, cx)
                        })),
                )
            }));
        let mut available = Vec::new();
        for (index, source) in p.sources.iter().enumerate() {
            let Some(takeaway) = source.takeaway(chapter.chapter_id) else {
                available.push(index);
                continue;
            };
            let details = &source.details;
            body = body.child(
                div()
                    .mt_3()
                    .pb_3()
                    .border_b_1()
                    .border_color(line)
                    .child(div().text_xs().text_color(muted).child(format!(
                        "[{}] {}",
                        index + 1,
                        source.attribution()
                    )))
                    .when(!details.excerpt.is_empty(), |d| {
                        d.child(div().mt_2().child(format!("“{}”", details.excerpt)))
                    })
                    .when(!takeaway.is_empty(), |d| {
                        d.child(
                            div()
                                .mt_2()
                                .pl_2()
                                .border_l_2()
                                .border_color(cx.theme().ring)
                                .child(takeaway.to_owned()),
                        )
                    })
                    .when(p.writable(), |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .mt_3()
                                .gap_1()
                                .child(
                                    Button::new(("cite", index))
                                        .small()
                                        .label("Insert citation")
                                        .on_click(cx.listener(move |this, _, w, cx| {
                                            this.insert_marker(index, w, cx)
                                        })),
                                )
                                .child(
                                    Button::new(("edit-source", index))
                                        .small()
                                        .ghost()
                                        .label("Edit")
                                        .on_click(cx.listener(move |this, _, w, cx| {
                                            this.research_dialog(Edit::Source(Some(index)), w, cx)
                                        })),
                                )
                                .child(
                                    Button::new(("detach", index))
                                        .small()
                                        .ghost()
                                        .label("Remove")
                                        .on_click(cx.listener(move |this, _, w, cx| {
                                            this.research_dialog(Edit::Detach(index), w, cx)
                                        })),
                                ),
                        )
                    }),
            );
        }
        if available.len() == p.sources.len() {
            body = body.child(
                div()
                    .mt_2()
                    .text_color(muted)
                    .child("No sources for this chapter."),
            );
        }
        if p.writable() && !available.is_empty() {
            body = body.child(heading("Use existing source").mt_4().mb_2());
            for index in available {
                body = body.child(
                    Button::new(("reuse", index))
                        .small()
                        .ghost()
                        .w_full()
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .child(p.sources[index].details.title.clone()),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.research_dialog(Edit::Source(Some(index)), w, cx)
                        })),
                );
            }
        }
        div()
            .flex()
            .flex_col()
            .w(px(300.))
            .flex_shrink_0()
            .bg(cx.theme().background)
            .border_l_1()
            .border_color(line)
            .child(
                div()
                    .p_4()
                    .border_b_1()
                    .border_color(line)
                    .child(
                        heading("Research").child(
                            Button::new("close-research")
                                .small()
                                .ghost()
                                .label("Done")
                                .on_click(
                                    cx.listener(|this, _, w, cx| this.toggle_research(w, cx)),
                                ),
                        ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .truncate()
                            .text_color(muted)
                            .child(chapter.chapter.clone()),
                    ),
            )
            .child(
                if let Some(index) = self.cited_source
                    && let Some(source) = p.sources.get(index)
                {
                    div()
                        .id(("cited-source", index))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p_4()
                        .text_sm()
                        .child(source.details.excerpt.clone())
                        .when_some(source.takeaway(chapter.chapter_id), |v, reason| {
                            v.child(div().mt_3().child(reason.to_owned()))
                        })
                        .child(
                            div()
                                .mt_3()
                                .text_xs()
                                .text_color(muted)
                                .child(source.attribution()),
                        )
                        .child(
                            Button::new("all-research")
                                .mt_4()
                                .small()
                                .label("All research")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cited_source = None;
                                    cx.notify();
                                })),
                        )
                        .into_any_element()
                } else {
                    body.into_any_element()
                },
            )
    }

    pub(super) fn research_dialog(&mut self, edit: Edit, w: &mut Window, cx: &mut Context<Self>) {
        if !self.flush(cx) {
            return;
        }
        let Some(p) = self.project.as_ref().filter(|p| p.writable()) else {
            return;
        };
        let draft = self.current;
        let chapter = p.drafts[draft].chapter_id;
        let sheet = p.drafts[draft].id;
        let script = p.kind == Kind::YoutubeScript;
        let fields = match edit {
            Edit::Note => {
                let note = if script {
                    p.drafts[draft].shot_notes.clone()
                } else {
                    p.notes.get(&chapter).cloned()
                }
                .unwrap_or_default();
                Fields::Note(cx.new(|cx| {
                    TextareaState::new(w, cx)
                        .soft_wrap(true)
                        .default_value(note)
                }))
            }
            Edit::Detach(i) => Fields::Detach(i),
            Edit::Source(index) => {
                let source = index.map(|i| &p.sources[i]);
                let details = source.map(|s| s.details.clone()).unwrap_or_default();
                let takeaway = source
                    .and_then(|s| s.takeaway(chapter))
                    .unwrap_or_default()
                    .to_owned();
                let info = [details.title, details.author, details.locator, details.url]
                    .map(|v| cx.new(|cx| InputState::new(w, cx).default_value(v)));
                let [excerpt, takeaway] = [details.excerpt, takeaway].map(|v| {
                    cx.new(|cx| TextareaState::new(w, cx).soft_wrap(true).default_value(v))
                });
                Fields::Source {
                    index,
                    info,
                    excerpt,
                    takeaway,
                }
            }
        };
        let (title, action) = match edit {
            Edit::Note if script => ("Shot notes", "Save notes"),
            Edit::Note => ("Chapter notes", "Save notes"),
            Edit::Source(None) => ("New source", "Save source"),
            Edit::Source(Some(_)) => ("Shared source", "Save source"),
            Edit::Detach(_) => ("Remove from chapter?", "Remove"),
        };
        let editor = cx.entity();
        let initial = Cell::new(true);
        let fields = Rc::new(fields);
        let error = Rc::new(RefCell::new(None::<String>));
        w.open_dialog(cx, move |dialog, w, cx| {
            if initial.replace(false) {
                fields.focus(w, cx);
            }
            let message = error.borrow().clone();
            let error = error.clone();
            let editor = editor.clone();
            let fields = fields.clone();
            let body = fields.body(title, cx).when_some(message, |d, e| {
                d.child(div().text_color(cx.theme().danger).child(e))
            });
            let save = Button::new("save-research")
                .label(action)
                .primary()
                .on_click(move |_, w, cx| {
                    let result = editor.update(cx, |this, cx| {
                        let project = this
                            .project
                            .as_mut()
                            .filter(|p| {
                                p.drafts
                                    .get(draft)
                                    .is_some_and(|d| d.chapter_id == chapter && d.id == sheet)
                            })
                            .ok_or_else(|| {
                                std::io::Error::other("This chapter is no longer open.")
                            })?;
                        fields.save(project, draft, cx)?;
                        cx.notify();
                        Ok::<_, std::io::Error>(())
                    });
                    match result {
                        Ok(()) => w.close_dialog(cx),
                        Err(e) => {
                            *error.borrow_mut() = Some(e.to_string());
                            w.refresh();
                        }
                    }
                });
            dialog
                .title(title)
                .w(px(500.))
                .overlay_closable(false)
                .child(body)
                .footer(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("cancel-research")
                                .label("Cancel")
                                .ghost()
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(save),
                )
        });
    }
}

enum Fields {
    Note(Entity<TextareaState>),
    Source {
        index: Option<usize>,
        info: [Entity<InputState>; 4],
        excerpt: Entity<TextareaState>,
        takeaway: Entity<TextareaState>,
    },
    Detach(usize),
}

impl Fields {
    fn focus(&self, w: &mut Window, cx: &mut App) {
        let handle = match self {
            Self::Note(note) => note.focus_handle(cx),
            Self::Source {
                index: None, info, ..
            } => info[0].focus_handle(cx),
            Self::Source { takeaway, .. } => takeaway.focus_handle(cx),
            Self::Detach(_) => return,
        };
        handle.focus(w, cx);
    }

    fn save(&self, project: &mut Project, draft: usize, cx: &App) -> std::io::Result<()> {
        match self {
            Self::Note(note) if project.kind == Kind::YoutubeScript => project
                .edit_draft(draft, DraftEdit::ShotNotes(&note.read(cx).value()))
                .map(|_| ()),
            Self::Note(note) => project.save_note(draft, &note.read(cx).value()),
            Self::Detach(i) => project.detach_source(draft, *i),
            Self::Source {
                index,
                info,
                excerpt,
                takeaway,
            } => {
                let [title, author, locator, url] = info
                    .each_ref()
                    .map(|v| v.read(cx).value().trim().to_owned());
                let details = SourceDetails {
                    title,
                    author,
                    locator,
                    url,
                    excerpt: excerpt.read(cx).value().to_string(),
                };
                project.keep_source(draft, *index, details, &takeaway.read(cx).value())
            }
        }
    }

    fn body(&self, title: &'static str, cx: &App) -> Div {
        let mut fields = div().flex().flex_col().gap_2().text_sm();
        match self {
            Self::Note(note) => fields.child(Textarea::new(note).aria_label(title).h(px(200.)).w_full()),
            Self::Detach(_) => fields.child("This removes the chapter takeaway. Other chapters and existing citations keep the source."),
            Self::Source{index,info,excerpt,takeaway} => {
                if index.is_some() {
                    fields = fields.child(div().text_xs().text_color(cx.theme().muted_foreground)
                        .child("The source is shared. Your takeaway belongs to this chapter."));
                }
                let labels = [("source-title","Title"),("source-author","Author"),("source-locator","Page or location"),("source-url","Web address")];
                for (input, (id, label)) in info.iter().zip(labels) {
                    fields = fields.child(div().flex().items_center().gap_2()
                        .child(div().w(px(122.)).child(label))
                        .child(div().flex_1().min_w_0().child(Input::new(input).id(id).aria_label(label).small())));
                }
                for (input,label) in [(excerpt,"Excerpt"),(takeaway,"My takeaway")] {
                    fields = fields.child(label).child(Textarea::new(input).aria_label(label).h(px(64.)).w_full());
                }
                fields
            }
        }
    }
}
