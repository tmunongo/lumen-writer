use super::*;
use gpui::component::{Disableable, Selectable, WindowExt, input::Input};
use lumen_core::SourceDetails;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Panel {
    Notes,
    Comments,
    Sources,
}

#[derive(Clone, Copy)]
pub(super) enum Edit {
    Note,
    Shot,
    Outline(lumen_core::OutlineTarget),
    Comment(Option<usize>),
    Resolve(usize),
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
        let Some(project) = self.project.as_ref() else {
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
        self.research = Some(Panel::Notes);
        self.focus = false;
        self.field.update(cx, |field, cx| field.focus(w, cx));
        cx.notify();
    }

    pub(super) fn toggle_research(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.project.is_none() {
            return;
        }
        self.cited_source = None;
        self.research = (self.research.is_none() || self.focus).then_some(Panel::Notes);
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
        let book = p.kind == Kind::Book;
        let mut tabs = div().flex().gap_1().mt_2();
        for (id, label, panel) in [
            ("notes", "Notes", Panel::Notes),
            ("comments", "Comments", Panel::Comments),
            ("sources", "Sources", Panel::Sources),
        ] {
            tabs = tabs.child(
                Button::new(id)
                    .small()
                    .ghost()
                    .label(label)
                    .selected(self.research == Some(panel) && self.cited_source.is_none())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.research = Some(panel);
                        this.cited_source = None;
                        cx.notify();
                    })),
            );
        }
        let muted = cx.theme().muted_foreground;
        let line = cx.theme().border;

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
                    .child(div().text_xs().truncate().text_color(muted).child(if book {
                        chapter.chapter.clone()
                    } else {
                        "Private · Excluded from exports".to_string()
                    }))
                    .child(tabs),
            )
            .child(if self.research == Some(Panel::Comments) {
                self.comments_panel(p, cx).into_any_element()
            } else if self.research == Some(Panel::Sources) {
                self.sources_panel(p, cx).into_any_element()
            } else if let Some(index) = self.cited_source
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
                self.notes_panel(p, cx).into_any_element()
            })
    }

    fn notes_panel(&self, p: &Project, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let book = p.kind == Kind::Book;
        let chapter = &p.drafts[self.current];
        let note = p.notes.get(&chapter.chapter_id).filter(|s| !s.is_empty());
        let muted = cx.theme().muted_foreground;
        let line = cx.theme().border;

        let mut body = div()
            .id(("research-body", self.current))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .text_sm()
            .child(
                heading(if book {
                    "Chapter notes"
                } else {
                    "Project notes"
                })
                .when(p.writable(), |v| {
                    v.child(
                        Button::new("edit-note")
                            .small()
                            .ghost()
                            .label(if note.is_some() { "Edit" } else { "Add" })
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.research_dialog(Edit::Note, w, cx)
                            })),
                    )
                }),
            )
            .child(
                div()
                    .mt_2()
                    .pb_4()
                    .border_b_1()
                    .border_color(line)
                    .when(note.is_none(), |v| v.text_color(muted))
                    .child(
                        note.cloned()
                            .unwrap_or_else(|| "No private notes yet.".into()),
                    ),
            )
            .child(self.source_heading(p, cx).mt_4());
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
                                        .disabled(self.readonly())
                                        .label(if book {
                                            "Insert citation"
                                        } else {
                                            "Add reference"
                                        })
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
            body = body.child(div().mt_2().text_color(muted).child("No sources attached."));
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
        body
    }

    pub(super) fn selected_note(&self, cx: &App) -> Option<usize> {
        let p = self.project.as_ref()?;
        let input = self.field.read(cx);
        p.annotation_at(self.current, &input.value(), input.selected_range())
    }

    pub(super) fn highlight_passage(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.readonly() || !self.flush(cx) {
            return;
        }
        let Some(p) = &mut self.project else { return };
        let range = self.field.read(cx).selected_range();
        if let Err(e) = p.toggle_highlight(self.current, range) {
            self.error = Some(e.to_string());
        } else {
            self.field.update(cx, |field, cx| {
                field.focus(w, cx);
            });
        }
        self.refresh(cx);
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
        let book = p.kind == Kind::Book;
        let edit = match edit {
            Edit::Comment(None) if !self.readonly() => Edit::Comment(self.selected_note(cx)),
            _ => edit,
        };
        let fields = match edit {
            Edit::Note | Edit::Shot | Edit::Outline(_) => {
                let note = if let Edit::Outline(target) = edit {
                    p.outline.get(&target.key(&p.drafts[draft])).cloned()
                } else if matches!(edit, Edit::Shot) {
                    p.drafts[draft].shot_notes.clone()
                } else {
                    p.notes.get(&chapter).cloned()
                }
                .unwrap_or_default();
                Fields::Text(
                    edit,
                    cx.new(|cx| {
                        TextareaState::new(w, cx)
                            .soft_wrap(true)
                            .default_value(note)
                    }),
                )
            }
            Edit::Comment(index) => {
                let selection = self.field.read(cx).selected_range();
                if index.is_none()
                    && (self.readonly() || self.field.read(cx).selected_value().trim().is_empty())
                {
                    return;
                }
                self.cited_source = None;
                self.research = Some(Panel::Comments);
                self.focus = false;
                cx.notify();
                let value = index
                    .map(|i| p.comments[i].comment.clone())
                    .unwrap_or_default();
                Fields::Comment(
                    index,
                    selection,
                    cx.new(|cx| {
                        TextareaState::new(w, cx)
                            .soft_wrap(true)
                            .default_value(value)
                    }),
                )
            }
            Edit::Resolve(i) => Fields::Resolve(i),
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
            Edit::Comment(Some(i)) if p.comments[i].comment.is_empty() => {
                ("New comment", "Add comment")
            }
            Edit::Comment(None) => ("New comment", "Add comment"),
            Edit::Comment(Some(_)) => ("Edit comment", "Save comment"),
            Edit::Resolve(i) if p.comments[i].comment.is_empty() => ("Remove highlight?", "Remove"),
            Edit::Resolve(_) => ("Resolve comment?", "Resolve"),
            Edit::Note if !book => ("Project notes", "Save notes"),
            Edit::Outline(target) => (
                match target {
                    lumen_core::OutlineTarget::Premise => "Manuscript premise",
                    lumen_core::OutlineTarget::Chapter => "Chapter synopsis",
                    lumen_core::OutlineTarget::Sheet => "Sheet synopsis",
                },
                "Save",
            ),
            Edit::Shot => ("Shot notes", "Save notes"),
            Edit::Note => ("Chapter notes", "Save notes"),
            Edit::Source(None) => ("New source", "Save source"),
            Edit::Source(Some(_)) => ("Edit source", "Save source"),
            Edit::Detach(_) => ("Remove source?", "Remove"),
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
                                std::io::Error::other("This draft is no longer open.")
                            })?;
                        fields.save(project, draft, cx)?;
                        this.refresh(cx);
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
    Text(Edit, Entity<TextareaState>),
    Comment(Option<usize>, std::ops::Range<usize>, Entity<TextareaState>),
    Resolve(usize),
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
            Self::Text(_, note) | Self::Comment(_, _, note) => note.focus_handle(cx),
            Self::Source {
                index: None, info, ..
            } => info[0].focus_handle(cx),
            Self::Source { takeaway, .. } => takeaway.focus_handle(cx),
            Self::Resolve(_) | Self::Detach(_) => return,
        };
        handle.focus(w, cx);
    }

    fn save(&self, project: &mut Project, draft: usize, cx: &App) -> std::io::Result<()> {
        match self {
            Self::Text(Edit::Outline(target), note) => {
                project.save_outline(draft, *target, &note.read(cx).value())
            }
            Self::Text(Edit::Shot, note) => project
                .edit_draft(draft, DraftEdit::ShotNotes(&note.read(cx).value()))
                .map(|_| ()),
            Self::Comment(None, range, note) => {
                project.add_comment(draft, range.clone(), &note.read(cx).value())
            }
            Self::Comment(Some(i), _, note) => {
                project.edit_comment(*i, Some(&note.read(cx).value()))
            }
            Self::Resolve(i) => project.edit_comment(*i, None),
            Self::Text(_, note) => project.save_note(draft, &note.read(cx).value()),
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
            Self::Resolve(_)=>fields.child("The manuscript text will stay unchanged."),
            Self::Text(_,note) | Self::Comment(_,_,note) => fields.child(Textarea::new(note).aria_label(title).h(px(200.)).w_full()),
            Self::Detach(_) => fields.child("This removes the takeaway. The source stays in Sources and existing references still work."),
            Self::Source{index,info,excerpt,takeaway} => {
                if index.is_some() {
                    fields = fields.child(div().text_xs().text_color(cx.theme().muted_foreground)
                        .child("Changes to source details apply everywhere in this project."));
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

impl Editor {
    fn comments_panel(&self, p: &Project, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let muted = cx.theme().muted_foreground;
        let mut body = div()
            .id("comments-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .text_sm();
        if !self.readonly() {
            body = body
                .child(
                    Button::new("add-comment")
                        .small()
                        .label("Add comment")
                        .disabled(self.field.read(cx).selected_value().trim().is_empty())
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.research_dialog(Edit::Comment(None), w, cx)
                        })),
                )
                .child(
                    div()
                        .mt_2()
                        .text_xs()
                        .text_color(muted)
                        .child("Select a passage in the draft to comment."),
                );
        }
        if p.comments.is_empty() {
            body = body.child(
                div()
                    .mt_3()
                    .text_color(muted)
                    .child("No comments or highlights."),
            );
        }
        let live = self.field.read(cx).value();
        for (i, note) in p.comments.iter().enumerate() {
            let draft = p.drafts.iter().position(|d| d.id == note.anchor.sheet_id);
            let found = draft.is_some_and(|j| {
                note.anchor
                    .locate(if j == self.current {
                        &live
                    } else {
                        &p.drafts[j].text
                    })
                    .is_some()
            });
            let mut actions = div().flex().gap_1().mt_2();
            if let Some(index) = draft
                && found
            {
                actions = actions.child(
                    Button::new(("jump-comment", i))
                        .small()
                        .label("Jump")
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.navigate(index, w, cx);
                            if this.current == index
                                && let Some(p) = &this.project
                                && let Some(range) =
                                    p.comments[i].anchor.locate(&this.field.read(cx).value())
                            {
                                this.field
                                    .update(cx, |field, cx| field.set_selected_range(range, cx));
                            }
                        })),
                );
            }
            if p.writable() {
                for (id, label, edit) in [
                    (
                        "edit-comment",
                        if note.comment.is_empty() {
                            "Comment"
                        } else {
                            "Edit"
                        },
                        Edit::Comment(Some(i)),
                    ),
                    (
                        "resolve-comment",
                        if note.comment.is_empty() {
                            "Remove"
                        } else {
                            "Resolve"
                        },
                        Edit::Resolve(i),
                    ),
                ] {
                    actions =
                        actions.child(Button::new((id, i)).small().ghost().label(label).on_click(
                            cx.listener(move |this, _, w, cx| this.research_dialog(edit, w, cx)),
                        ));
                }
            }
            body = body.child(
                div()
                    .mt_3()
                    .pb_3()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .when_some(draft, |v, j| {
                        v.child(
                            div()
                                .truncate()
                                .text_xs()
                                .text_color(muted)
                                .child(draft_label(p, j)),
                        )
                    })
                    .child(
                        div()
                            .mt_1()
                            .text_color(muted)
                            .truncate()
                            .child(format!("“{}”", note.anchor.quote)),
                    )
                    .when(!found, |v| {
                        v.child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child("Passage changed or ambiguous"),
                        )
                    })
                    .child(div().mt_2().child(if note.comment.is_empty() {
                        "Highlight".to_string()
                    } else {
                        note.comment.clone()
                    }))
                    .child(actions),
            );
        }
        body
    }

    fn source_heading(&self, p: &Project, cx: &mut Context<Self>) -> Div {
        let book = p.kind == Kind::Book;
        heading(if book { "Sources" } else { "Private sources" }).when(p.writable(), |v| {
            v.child(
                Button::new("add-source")
                    .small()
                    .ghost()
                    .label("Add source")
                    .on_click(cx.listener(|this, _, w, cx| {
                        this.research_dialog(Edit::Source(None), w, cx)
                    })),
            )
        })
    }

    fn sources_panel(&self, p: &Project, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut body = div()
            .id("sources-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .text_sm()
            .child(self.source_heading(p, cx).mb_3());
        if p.sources.is_empty() {
            return body.child("No sources yet.");
        }
        let live = self.field.read(cx).value();
        let mut uses = vec![Vec::new(); p.sources.len()];
        for (j, d) in p.drafts.iter().enumerate() {
            let text = if j == self.current {
                live.as_ref()
            } else {
                &d.text
            };
            for (source, range) in p.references(text) {
                uses[source].push((j, range));
            }
        }
        let mut number = 0usize;
        for (i, refs) in uses.into_iter().enumerate() {
            let mut card = div()
                .pb_3()
                .mb_3()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(format!("[{}] {}", i + 1, p.sources[i].attribution()))
                .child(
                    Button::new(("source-details", i))
                        .small()
                        .ghost()
                        .label("View details")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.research = Some(Panel::Notes);
                            this.cited_source = Some(i);
                            cx.notify();
                        })),
                )
                .when(refs.is_empty(), |v| {
                    v.child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child("No references"),
                    )
                });
            for (occurrence, (j, range)) in refs.into_iter().enumerate() {
                card = card.child(
                    Button::new(("reference", number))
                        .small()
                        .ghost()
                        .w_full()
                        .child(div().w_full().truncate().child(format!(
                            "{} · Reference {}",
                            draft_label(p, j),
                            occurrence + 1
                        )))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.navigate(j, w, cx);
                            if this.current == j
                                && let Some(p) = &this.project
                                && let Some(marker) = this.field.read(cx).value().get(range.clone())
                                && p.source_for_marker(marker) == Some(i)
                            {
                                this.field.update(cx, |field, cx| {
                                    field.set_selected_range(range.clone(), cx)
                                });
                            }
                        })),
                );
                number += 1;
            }
            body = body.child(card);
        }
        body
    }
}

fn draft_label(p: &Project, index: usize) -> String {
    let d = &p.drafts[index];
    if p.kind == Kind::Book {
        format!("{} · {}", d.chapter, d.title)
    } else {
        d.title.clone()
    }
}

fn heading(text: &'static str) -> Div {
    div().flex().items_center().justify_between().child(
        div()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .child(text),
    )
}
