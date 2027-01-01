use super::*;
use gpui::component::{checkbox::Checkbox, input::Input};
use lumen_core::compile::{Headings, Sections, Settings, Spacing, Style, Typeface};

pub(super) struct Panel {
    pub visible: bool,
    contents: bool,
    saved: Settings,
    pub settings: Settings,
    author: Entity<InputState>,
    pub page_starts: Vec<usize>,
    summary: String,
    pub error: Option<String>,
}

impl Panel {
    pub fn new(
        project: &Project,
        w: &mut Window,
        cx: &mut Context<Editor>,
    ) -> std::io::Result<Self> {
        let saved = project.compile_settings()?;
        let author = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("Author or pen name")
                .default_value(saved.author.clone())
        });
        cx.subscribe(&author, |editor, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let author = input.read(cx).value().to_string();
                editor.configure(cx, |s| s.author = author);
            }
        })
        .detach();
        Ok(Self {
            visible: true,
            contents: false,
            settings: saved.clone(),
            saved,
            author,
            page_starts: Vec::new(),
            summary: String::new(),
            error: None,
        })
    }
}

impl Editor {
    pub(super) fn configure(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        let Some(preview) = self.preview.as_mut().filter(|p| !p.saving) else {
            return;
        };
        let Some(panel) = &mut preview.panel else {
            return;
        };
        change(&mut panel.settings);
        preview.status = None;
        let project = self.project.as_ref().unwrap();
        match project.compile(&panel.settings, preview.chapter.then_some(self.current)) {
            Ok(output) => {
                panel.summary = format!(
                    "{} chapter{}  ·  {} words",
                    output.chapters,
                    if output.chapters == 1 { "" } else { "s" },
                    output.words
                );
                panel.error = None;
                preview.text = output.markdown.into();
                panel.page_starts = output.page_starts;
            }
            Err(e) => {
                panel.summary = "Export unavailable".into();
                panel.error = Some(e.to_string());
                preview.text = "".into();
                panel.page_starts.clear();
            }
        }
        cx.notify();
    }

    pub(super) fn compile_panel(
        &self,
        preview: &Preview,
        panel: &Panel,
        cx: &mut Context<Self>,
    ) -> Div {
        let project = self.project.as_ref().unwrap();
        let s = &panel.settings;
        let border = cx.theme().border;
        let heading =
            |label: &'static str| div().pt_2().font_weight(FontWeight::SEMIBOLD).child(label);
        let tabs = div()
            .flex()
            .gap_1()
            .children(
                [(false, "Format"), (true, "Contents")].map(|(contents, label)| {
                    Button::new(label)
                        .small()
                        .flex_1()
                        .ghost()
                        .selected(panel.contents == contents)
                        .label(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.preview
                                .as_mut()
                                .unwrap()
                                .panel
                                .as_mut()
                                .unwrap()
                                .contents = contents;
                            cx.notify();
                        }))
                }),
            );
        let mut body = div()
            .id(("compile-options", usize::from(panel.contents)))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .py_2()
            .pr_1();
        let is_chapter = preview.chapter;
        if panel.contents {
            body = body.child(heading("Include in manuscript"));
            if is_chapter {
                body = body.child(
                    div()
                        .text_xs()
                        .child("Switch to Manuscript to change the selection."),
                );
            } else {
                body =
                    body.child(
                        Button::new("include-all")
                            .small()
                            .label("Include all chapters")
                            .disabled(preview.saving || s.excluded.is_empty())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.configure(cx, |s| s.excluded.clear())
                            })),
                    );
            }
            for (index, drafts) in project.chapters().enumerate() {
                let first = &drafts[0];
                let id = first.chapter_id;
                let included = if is_chapter {
                    id == project.drafts[self.current].chapter_id
                } else {
                    !s.excluded.contains(&id)
                };
                body = body.child(
                    Checkbox::new(("include-chapter", index))
                        .small()
                        .checked(included)
                        .label(first.chapter.clone())
                        .disabled(is_chapter || preview.saving)
                        .on_change(cx.listener(move |this, checked, _, cx| {
                            this.configure(cx, |s| {
                                if *checked {
                                    s.excluded.remove(&id);
                                } else {
                                    s.excluded.insert(id);
                                }
                            })
                        })),
                );
            }
        } else {
            let check = |label: &'static str, value: bool, update: fn(&mut Settings, bool)| {
                Checkbox::new(label)
                    .small()
                    .label(label)
                    .checked(value)
                    .disabled(preview.saving)
                    .on_change(cx.listener(move |this, checked, _, cx| {
                        this.configure(cx, |s| update(s, *checked))
                    }))
            };
            body = body
                .child(option(
                    "Preset",
                    s.style,
                    [
                        (Style::Reading, "Reading copy"),
                        (Style::Submission, "Submission"),
                        (Style::LargePrint, "Large print"),
                    ],
                    Settings::preset,
                    preview.saving,
                    cx,
                ))
                .child(heading("Structure"))
                .child(option(
                    "Chapters",
                    s.headings,
                    [
                        (Headings::Titles, "Titles"),
                        (Headings::Numbered, "Number and title"),
                        (Headings::Numbers, "Numbers only"),
                    ],
                    |s, v| s.headings = v,
                    preview.saving,
                    cx,
                ));
            if project.chapters().any(|drafts| drafts.len() > 1) {
                body = body.child(option(
                    "Sheets",
                    s.sections,
                    [
                        (Sections::Titles, "Sheet titles"),
                        (Sections::Scenes, "Scene breaks"),
                        (Sections::Continuous, "Continuous"),
                    ],
                    |s, v| s.sections = v,
                    preview.saving,
                    cx,
                ));
            }
            if !is_chapter {
                body = body
                    .child(
                        Input::new(&panel.author)
                            .small()
                            .id("compile-author")
                            .aria_label("Author or pen name")
                            .disabled(preview.saving),
                    )
                    .child(check("Table of contents", s.contents, |s, v| {
                        s.contents = v
                    }));
            }
            body = body
                .child(heading("PDF layout"))
                .child(option(
                    "Font",
                    s.typeface,
                    [
                        Typeface::Georgia,
                        Typeface::Times,
                        Typeface::Courier,
                        Typeface::Arial,
                    ]
                    .map(|face| (face, face.name())),
                    |s, v| s.typeface = v,
                    preview.saving,
                    cx,
                ))
                .child(option(
                    "Size",
                    s.points,
                    [
                        (10, "10 pt"),
                        (11, "11 pt"),
                        (12, "12 pt"),
                        (14, "14 pt"),
                        (16, "16 pt"),
                        (18, "18 pt"),
                    ],
                    |s, v| s.points = v,
                    preview.saving,
                    cx,
                ))
                .child(option(
                    "Paper",
                    s.letter,
                    [(false, "A4"), (true, "US Letter")],
                    |s, v| s.letter = v,
                    preview.saving,
                    cx,
                ))
                .child(option(
                    "Spacing",
                    s.spacing,
                    [
                        (Spacing::Single, "Single"),
                        (Spacing::OneHalf, "1.5 lines"),
                        (Spacing::Double, "Double"),
                    ],
                    |s, v| s.spacing = v,
                    preview.saving,
                    cx,
                ));
            if !is_chapter {
                body = body
                    .child(check("Separate title page", s.title_page, |s, v| {
                        s.title_page = v
                    }))
                    .child(check(
                        "Start chapters on new pages",
                        s.chapter_breaks,
                        |s, v| s.chapter_breaks = v,
                    ));
            }
            body = body
                .child(check("Indent first lines", s.indent, |s, v| s.indent = v))
                .child(check("Page numbers", s.page_numbers, |s, v| {
                    s.page_numbers = v
                }));
        }
        div()
            .w(px(300.))
            .flex_shrink_0()
            .h_full()
            .px_5()
            .py_4()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(tabs)
            .child(body)
            .child(
                div()
                    .border_t_1()
                    .border_color(border)
                    .pt_3()
                    .text_xs()
                    .child(panel.summary.clone()),
            )
            .when(project.writable(), |v| {
                v.child(
                    Button::new("save-compile")
                        .small()
                        .label("Save settings for this book")
                        .disabled(
                            preview.saving
                                || panel.error.is_some()
                                || panel.saved == panel.settings,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let preview = this.preview.as_mut().unwrap();
                            let panel = preview.panel.as_mut().unwrap();
                            preview.status = Some(
                                match this
                                    .project
                                    .as_ref()
                                    .unwrap()
                                    .save_compile_settings(&panel.saved, &panel.settings)
                                {
                                    Ok(()) => {
                                        panel.saved = panel.settings.clone();
                                        "Compile settings saved".into()
                                    }
                                    Err(e) => e.to_string(),
                                },
                            );
                            cx.notify();
                        })),
                )
            })
    }
}

fn option<T: Copy + PartialEq + 'static, const N: usize>(
    label: &'static str,
    value: T,
    choices: [(T, &'static str); N],
    apply: fn(&mut Settings, T),
    disabled: bool,
    cx: &Context<Editor>,
) -> Div {
    let editor = cx.entity();
    let selected = choices.iter().find(|(v, _)| *v == value).unwrap().1;
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(label)
        .child(
            Button::new(label)
                .small()
                .label(selected)
                .accessibility_label(format!("{label}, {selected}"))
                .disabled(disabled)
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for (v, name) in choices {
                        let editor = editor.clone();
                        menu = menu.item(PopupMenuItem::new(name).checked(value == v).on_click(
                            move |_, _, cx| {
                                editor.update(cx, |this, cx| this.configure(cx, |s| apply(s, v)));
                            },
                        ));
                    }
                    menu
                }),
        )
}
