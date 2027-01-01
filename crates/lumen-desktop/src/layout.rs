use super::*;
use gpui::{
    assets::IconName as Glyph,
    component::{
        Disableable, Icon, Selectable, Theme, TitleBar,
        button::ButtonCustomVariant,
        input::{Enter, Input, default_context_menu, spelling_context_menu},
        menu::{DropdownMenu, PopupMenuItem},
    },
};
use workspace::{SidebarAction, SidebarForm, Wizard};

pub(super) fn configure_theme(window: &mut Window, cx: &mut App) {
    Theme::sync_system_appearance(Some(window), cx);
    Theme::global_mut(cx).ring = rgb(0x218780).into();
}

#[cfg(target_os = "macos")]
pub(super) fn window_material(window: &mut Window, cx: &mut App) -> Option<NativeView> {
    use objc2::{MainThreadMarker, runtime::AnyClass};
    use objc2_app_kit::{
        NSGlassEffectView, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectView,
    };
    // A headless renderer can reserve a native view slot but cannot composite AppKit.
    raw_window_handle::HasWindowHandle::window_handle(window).ok()?;
    let mtm = MainThreadMarker::new()?;
    let view = if AnyClass::get(c"NSGlassEffectView").is_some() {
        let glass = NSGlassEffectView::new(mtm);
        // The window clips the outer corners. The opaque paper defines the inside edge.
        glass.setCornerRadius(0.);
        glass.into_super()
    } else {
        let frost = NSVisualEffectView::new(mtm);
        frost.setMaterial(NSVisualEffectMaterial::Sidebar);
        frost.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        frost.into_super()
    };
    // SAFETY: This fresh NSView has no parent. GPUI retains it and manages its frame and lifetime.
    unsafe { NativeView::new(std::ptr::NonNull::from(&*view).cast(), window, cx) }.ok()
}

#[derive(Clone)]
struct DragDraft(u128, String);
impl Render for DragDraft {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_2()
            .rounded_md()
            .bg(cx.theme().background)
            .text_sm()
            .child(self.1.clone())
    }
}

fn accent(cx: &App) -> Hsla {
    if cx.theme().is_dark() {
        rgb(0x9ceade)
    } else {
        rgb(0x06544e)
    }
    .into()
}

fn rail() -> Div {
    div()
        .flex()
        .flex_col()
        .w(px(264.))
        .h_full()
        .flex_shrink_0()
        .p_5()
        .gap_2()
}

fn sidebar_button(cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .hover(cx.theme().foreground.opacity(0.07))
        .active(cx.theme().foreground.opacity(0.12))
}

fn choice(
    id: impl Into<ElementId>,
    icon: Glyph,
    label: String,
    selected: bool,
    cx: &App,
) -> Button {
    let dark = cx.theme().is_dark();
    Button::new(id)
        .custom(sidebar_button(cx))
        .selected(selected)
        .w_full()
        .h(px(44.))
        .rounded_lg()
        .accessibility_label(label.clone())
        .when(selected, |b| {
            b.bg(rgba(if dark { 0xffffff24 } else { 0xffffffe0 }))
                .shadow_sm()
        })
        .child(
            div()
                .flex()
                .w_full()
                .items_center()
                .gap_3()
                .child(Icon::new(icon).with_size(px(18.)).text_color(accent(cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .child(label),
                )
                .when(selected, |d| {
                    d.child(Icon::new(Glyph::Check).small().text_color(accent(cx)))
                }),
        )
}

fn section(text: &'static str) -> Div {
    div().text_sm().font_weight(FontWeight::MEDIUM).child(text)
}

fn brand() -> Div {
    use std::sync::{Arc, LazyLock};
    static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../../docs/lumen-icon.png").to_vec(),
        ))
    });
    div()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .pt_2()
        .pb_5()
        .child(img(LOGO.clone()).size(px(38.)))
        .child(
            div()
                .font_family("Georgia")
                .text_size(px(25.))
                .child("Lumen"),
        )
}

fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Book => "Book",
        Kind::BlogPost => "Blog Post",
        Kind::YoutubeScript => "YouTube Script",
    }
}

pub(super) fn titlebar_button(id: &'static str) -> Button {
    // Keep Windows from treating button presses as title bar drags.
    Button::new(id).small().occlude()
}

impl Editor {
    fn titlebar(&self, cx: &mut Context<Self>) -> TitleBar {
        let wizard = self.wizard.is_some();
        let mut bar = TitleBar::new()
            .bg(transparent_black())
            .border_b_0()
            .h(px(46.))
            .on_close_window(cx.listener(|this, _, w, cx| {
                if this.flush(cx) {
                    w.remove_window()
                }
            }));
        if self.history.is_some() {
            return bar
                .child(div().flex_1().px_4().child("Version History"))
                .child(
                    div().mx_3().child(
                        titlebar_button("history-back")
                            .label("Back to writing")
                            .on_click(cx.listener(|this, _, w, cx| this.close_history(w, cx))),
                    ),
                );
        }
        if let Some(preview) = &self.preview {
            return self.preview_bar(bar, preview, cx);
        }
        if wizard {
            return bar
                .child(
                    div()
                        .flex_1()
                        .text_center()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("New Project"),
                )
                .child(self.open_button(cx));
        }
        if self.focus {
            return bar.child(div().flex_1()).child(
                div().mx_3().flex_shrink_0().child(
                    titlebar_button("focus")
                        .ghost()
                        .label("Exit Focus")
                        .on_click(cx.listener(|this, _, w, cx| this.toggle_focus(w, cx))),
                ),
            );
        }
        bar = bar.child(
            titlebar_button("new")
                .ghost()
                .icon(Icon::new(Glyph::Plus))
                .label("New Project")
                .on_click(cx.listener(|this, _, w, cx| this.new_project(w, cx))),
        );
        if self.project.is_some() {
            bar = bar.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .justify_center()
                    .px_4()
                    .child(
                        div().w_full().max_w(px(390.)).occlude().child(
                            Input::new(&self.query)
                                .id("search")
                                .aria_label("Search project")
                                .small()
                                .cleanable(true)
                                .prefix(Icon::new(Glyph::Search).small())
                                .rounded_lg(),
                        ),
                    ),
            )
        } else {
            bar = bar.child(
                div()
                    .flex_1()
                    .text_center()
                    .text_sm()
                    .child("Practice draft"),
            )
        }
        bar.child(self.open_button(cx))
    }

    fn open_button(&self, cx: &mut Context<Self>) -> Div {
        div().mx_3().flex_shrink_0().child(
            titlebar_button("open")
                .ghost()
                .icon(Icon::new(Glyph::FolderOpen))
                .label("Open Project")
                .on_click(cx.listener(|this, _, w, cx| this.choose_folder(false, w, cx))),
        )
    }

    fn wizard_view(&self, form: &Wizard, cx: &mut Context<Self>) -> Div {
        let mut sidebar = rail().child(brand()).child(
            div()
                .px_2()
                .pb_1()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(accent(cx))
                .child("PROJECT TYPE"),
        );
        for (id, kind, icon) in [
            ("book", Kind::Book, Glyph::BookOpen),
            ("post", Kind::BlogPost, Glyph::FileText),
            ("script", Kind::YoutubeScript, Glyph::Play),
        ] {
            sidebar = sidebar.child(
                choice(id, icon, kind_label(kind).into(), kind == form.kind, cx)
                    .on_click(cx.listener(move |this, _, w, cx| this.select_kind(kind, w, cx))),
            );
        }
        sidebar = sidebar.child(
            div()
                .mt_3()
                .px_2()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(accent(cx))
                .child("MY TEMPLATES"),
        );
        if self.project.is_some() {
            sidebar = sidebar.child(
                Button::new("use-current")
                    .small()
                    .ghost()
                    .label("Use current project outline")
                    .on_click(cx.listener(|this, _, w, cx| this.apply_template(None, w, cx))),
            );
        }
        for (i, t) in form.templates.iter().enumerate() {
            let icon = match t.kind {
                Kind::Book => Glyph::BookOpen,
                Kind::BlogPost => Glyph::FileText,
                Kind::YoutubeScript => Glyph::Play,
            };
            sidebar = sidebar.child(
                choice(
                    ("template", i),
                    icon,
                    t.name.clone(),
                    form.selected == Some(i),
                    cx,
                )
                .on_click(cx.listener(move |this, _, w, cx| this.apply_template(Some(i), w, cx))),
            );
            if form.selected == Some(i) {
                sidebar = sidebar.child(
                    div()
                        .flex()
                        .gap_1()
                        .child(
                            Button::new("delete-template")
                                .small()
                                .ghost()
                                .label(if form.deleting {
                                    "Confirm delete"
                                } else {
                                    "Delete template"
                                })
                                .on_click(
                                    cx.listener(|this, _, w, cx| this.change_template(true, w, cx)),
                                ),
                        )
                        .when(form.deleting, |v| {
                            v.child(
                                Button::new("keep-template")
                                    .small()
                                    .ghost()
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(form) = &mut this.wizard {
                                            form.deleting = false;
                                        }
                                        cx.notify();
                                    })),
                            )
                        }),
                );
            }
        }
        sidebar = sidebar
            .child(
                div()
                    .px_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Save this type, outline and word goal on this device."),
            )
            .child(
                Input::new(&form.template_name)
                    .id("template-name")
                    .aria_label("Template name"),
            )
            .child(
                Button::new("save-template")
                    .small()
                    .label("Save as template")
                    .on_click(cx.listener(|this, _, w, cx| this.change_template(false, w, cx))),
            );
        let (hint, outline) = match form.kind {
            Kind::Book => (
                "Organize a manuscript into chapters and sheets.",
                "Chapters",
            ),
            Kind::BlogPost => (
                "Draft each point separately, then bring the post together.",
                "Outline points",
            ),
            Kind::YoutubeScript => (
                "Write the narration for each beat in playback order.",
                "Script beats",
            ),
        };
        let muted = cx.theme().muted_foreground;
        let fields = div()
            .flex()
            .flex_col()
            .max_w(px(540.))
            .w_full()
            .gap_5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(28.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(kind_label(form.kind)),
                    )
                    .child(div().text_sm().text_color(muted).child(hint)),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(section("Project name"))
                            .child(
                                Input::new(&form.name)
                                    .id("name")
                                    .aria_label("Project name")
                                    .h(px(38.)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(130.))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(section("Word goal"))
                            .child(
                                Input::new(&form.goal)
                                    .id("word-goal")
                                    .aria_label("Project word goal")
                                    .h(px(38.)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section("Location"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&form.parent)
                                        .id("location")
                                        .aria_label("Location")
                                        .h(px(38.)),
                                ),
                            )
                            .child(Button::new("browse").label("Browse…").on_click(
                                cx.listener(|this, _, w, cx| this.choose_folder(true, w, cx)),
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("Lumen will create a new folder here with your project name."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(section(outline))
                            .child(div().text_xs().text_color(muted).child("Optional")),
                    )
                    .child(
                        Textarea::new(&form.outline)
                            .aria_label(outline)
                            .h(px(104.))
                            .w_full(),
                    ),
            )
            .when_some(self.error.clone(), |view, msg| {
                view.child(div().text_color(cx.theme().danger).text_sm().child(msg))
            })
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_3()
                    .pt_2()
                    .child(
                        Button::new("cancel")
                            .ghost()
                            .label(if self.project.is_some() {
                                "Cancel"
                            } else {
                                "Try an unsaved sample"
                            })
                            .on_click(cx.listener(|this, _, w, cx| this.cancel(w, cx))),
                    )
                    .child(
                        Button::new("create")
                            .primary()
                            .bg(rgb(0x086861))
                            .text_color(white())
                            .label("Create Project")
                            .on_click(cx.listener(|this, _, w, cx| this.create(w, cx))),
                    ),
            );
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(sidebar.id("wizard-rail").overflow_y_scroll())
            .child(
                self.paper(cx).child(
                    div()
                        .id("form-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .child(
                            div()
                                .min_h_full()
                                .flex()
                                .flex_col()
                                .justify_center()
                                .items_center()
                                .px_8()
                                .py_6()
                                .child(fields),
                        ),
                ),
            )
    }

    pub(super) fn paper(&self, cx: &App) -> Div {
        let background = if self.wizard.is_none() && cx.theme().is_dark() {
            rgb(0x25272a).into()
        } else {
            cx.theme().background
        };
        div().flex_1().min_w_0().bg(background).when(
            self.wizard.is_some()
                || (self.project.is_some() && !self.focus && self.preview.is_none()),
            |v| v.rounded_tl(px(16.)),
        )
    }

    fn form_view(&self, form: &SidebarForm, cx: &mut Context<Self>) -> Div {
        let (title, field, cancel, submit, label) = match form.action {
            SidebarAction::Session => (
                "Session word goal",
                "session-target",
                "cancel-session",
                "save-session",
                "Save",
            ),
            SidebarAction::Branch => (
                "New local branch",
                "branch",
                "cancel-branch",
                "save-branch",
                "Create",
            ),
            SidebarAction::Replace(_) => (
                "Find and replace",
                "find",
                "cancel-find",
                "save-find",
                if form.confirmation.is_some() {
                    "Replace all"
                } else {
                    "Preview"
                },
            ),
            SidebarAction::Split(_) => (
                "Split at caret",
                "sheet-title",
                "cancel-sheet",
                "save-sheet",
                "Split",
            ),
            SidebarAction::RenameSheet => (
                "Rename sheet",
                "sheet-title",
                "cancel-sheet",
                "save-sheet",
                "Save",
            ),
            SidebarAction::Headline => (
                "Post headline",
                "headline",
                "cancel-headline",
                "save-headline",
                "Save",
            ),
            SidebarAction::Rename => (
                "Rename",
                "draft-title",
                "cancel-rename",
                "save-rename",
                "Save",
            ),
            SidebarAction::Draft(Kind::Book) => (
                "New chapter",
                "chapter-title",
                "cancel-chapter",
                "create-chapter",
                "Add chapter",
            ),
            SidebarAction::Draft(Kind::BlogPost) => (
                "New section",
                "section-title",
                "cancel-section",
                "create-section",
                "Add section",
            ),
            SidebarAction::Draft(Kind::YoutubeScript) => (
                "New beat",
                "beat-title",
                "cancel-beat",
                "create-beat",
                "Add beat",
            ),
            SidebarAction::Goal(index) => (
                if index.is_some() {
                    "Draft word goal"
                } else {
                    "Project word goal"
                },
                "target",
                "cancel-goal",
                "save-goal",
                "Save",
            ),
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .child(section(title))
            .child(Input::new(&form.input).id(field).aria_label(title).small())
            .when_some(form.replacement.as_ref(), |v, input| {
                v.child(
                    Input::new(input)
                        .id("replace")
                        .aria_label("Replace with")
                        .small(),
                )
                .child(
                    Button::new("regex")
                        .ghost()
                        .small()
                        .selected(matches!(form.action, SidebarAction::Replace(true)))
                        .label("Regular expression")
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(form) = &mut this.sidebar_form {
                                form.action = SidebarAction::Replace(!matches!(
                                    form.action,
                                    SidebarAction::Replace(true)
                                ));
                                form.confirmation = None;
                                cx.notify()
                            }
                        })),
                )
                .when_some(form.confirmation.as_ref(), |v, c| {
                    v.child(div().text_xs().child(c.3.clone()))
                })
            })
            .when(
                matches!(form.action, SidebarAction::Session),
                |v| match self.project.as_ref().unwrap().writing_days() {
                    Ok(days) => v.child(section("Recent writing · net words")).children(
                        days.into_iter().map(|(day, count)| {
                            div().text_xs().child(format!("{day}   {count:+}"))
                        }),
                    ),
                    Err(e) => v.child(e.to_string()),
                },
            )
            .when_some(form.deadline.as_ref(), |v, date| {
                v.child(section("Deadline (optional)"))
                    .child(
                        Input::new(date)
                            .id("deadline")
                            .aria_label("Deadline, YYYY-MM-DD")
                            .small()
                            .cleanable(true),
                    )
                    .child(
                        div()
                            .text_xs()
                            .child("Clear both fields to remove the goal."),
                    )
            })
            .when_some(form.error.clone(), |d, e| {
                d.child(div().text_xs().text_color(cx.theme().danger).child(e))
            })
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new(cancel)
                            .small()
                            .ghost()
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, w, cx| this.finish_form(false, w, cx))),
                    )
                    .child(
                        Button::new(submit)
                            .small()
                            .primary()
                            .label(label)
                            .on_click(cx.listener(|this, _, w, cx| this.finish_form(true, w, cx))),
                    ),
            )
    }

    fn goals(&self, project: &Project, cx: &mut Context<Self>) -> Div {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .py_2()
            .border_t_1()
            .border_color(cx.theme().border);
        let total = self.words
            + project
                .drafts
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != self.current)
                .map(|(_, d)| d.words)
                .sum::<usize>();
        panel = panel.child(section("Word goals").px_3());
        if project.writable() {
            let pending = self.words as i64 - project.drafts[self.current].words as i64;
            let count = self.session_words + pending;
            let label = match self.session_goal {
                Some(n) => format!("Session  {count} / {n}"),
                None => format!("Session  {count:+} · History"),
            };
            panel = panel.child(
                Button::new("session")
                    .small()
                    .ghost()
                    .label(label)
                    .on_click(
                        cx.listener(|this, _, w, cx| this.open_form(SidebarAction::Session, w, cx)),
                    ),
            );
        }
        for (id, label, index, count, goal) in [
            ("project-goal", "Project", None, total, &project.goal),
            (
                "draft-goal",
                "Draft",
                Some(self.current),
                self.words,
                &project.drafts[self.current].goal,
            ),
        ] {
            let target = goal.words();
            let editable = project.writable() && goal.editable();
            if !editable && target.is_none() {
                continue;
            }
            let text = match target {
                Some(n) => format!("{count} / {n}"),
                None => format!("{count} · Set goal"),
            };
            let row = div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .px_3()
                .text_xs()
                .child(label)
                .child(div().text_color(accent(cx)).child(text.clone()));
            panel = if editable {
                panel.child(
                    Button::new(id)
                        .custom(sidebar_button(cx))
                        .small()
                        .px_0()
                        .w_full()
                        .accessibility_label(format!("Edit {label} word goal, {text}"))
                        .child(row)
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.open_form(SidebarAction::Goal(index), w, cx)
                        })),
                )
            } else {
                panel.child(row)
            };
            if let Some(n) = target {
                let (color, status) = match (count as i64).cmp(&n) {
                    std::cmp::Ordering::Less => {
                        (accent(cx), format!("{} remaining", n - count as i64))
                    }
                    std::cmp::Ordering::Equal => (cx.theme().success, "On target".into()),
                    std::cmp::Ordering::Greater => {
                        (cx.theme().danger, format!("{} over goal", count as i64 - n))
                    }
                };
                panel = panel
                    .child(
                        div()
                            .mx_3()
                            .h(px(4.))
                            .rounded_full()
                            .bg(cx.theme().foreground.opacity(0.12))
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .w(relative((count as f32 / n as f32).min(1.)))
                                    .bg(color),
                            ),
                    )
                    .child(div().px_3().text_xs().child(status))
                    .when_some(goal.deadline(), |v, date| {
                        v.child(div().px_3().text_xs().child(format!("Due {date}")))
                    });
            }
        }
        panel
    }

    fn project_rail(&self, project: &Project, cx: &mut Context<Self>) -> Div {
        let mut results = self.results(cx).peekable();
        let mut list = div()
            .id("draft-list")
            .track_scroll(&self.draft_scroll)
            .flex()
            .flex_col()
            .gap(px(6.))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        if results.peek().is_none() {
            list = list.child(div().px_2().text_sm().child("No matches"));
        }
        for index in results {
            let draft = &project.drafts[index];
            let alone = |other: Option<&lumen_core::Draft>| {
                other.is_none_or(|d| d.chapter_id != draft.chapter_id)
            };
            let label = if project.kind == Kind::Book
                && draft.title == "Opening"
                && alone(index.checked_sub(1).and_then(|i| project.drafts.get(i)))
                && alone(project.drafts.get(index + 1))
            {
                draft.chapter.clone()
            } else if project.kind == Kind::Book {
                format!("{} · {}", draft.chapter, draft.title)
            } else {
                draft.title.clone()
            };
            let label = if label.is_empty() {
                format!("Draft {}", index + 1)
            } else {
                label
            };
            let label = if project.needs_review(index) {
                format!("⚠ {label} · Review")
            } else {
                label
            };
            let drag = DragDraft(draft.id.as_u128(), label.clone());
            let label = if let Some(status) = &draft.status {
                let dot = match status.as_str() {
                    "Draft" => "🔵",
                    "Revised" => "🟢",
                    "Cut" => "🔴",
                    _ => "🟡",
                };
                format!("{dot} {status} · {label}")
            } else {
                label
            };
            let button = choice(
                ("draft", index),
                Glyph::FileText,
                label,
                index == self.current,
                cx,
            )
            .on_click(cx.listener(move |this, _, w, cx| this.navigate(index, w, cx)));
            let button = div().id(("drag-draft", index)).w_full().child(button).when(
                project.writable()
                    && self.sidebar_form.is_none()
                    && self.query.read(cx).value().is_empty(),
                |row| {
                    row.on_drag(drag, |info, _, _, cx| cx.new(|_| info.clone()))
                        .drag_over::<DragDraft>(|style, _, _, cx| style.bg(cx.theme().muted))
                        .on_drop(cx.listener(move |this, info: &DragDraft, w, cx| {
                            if !this.flush(cx) {
                                return;
                            }
                            let Some(p) = &mut this.project else { return };
                            let Some(from) = p.drafts.iter().position(|d| d.id.as_u128() == info.0)
                            else {
                                return;
                            };
                            let active = p.drafts[this.current].id;
                            match p.edit_draft(from, DraftEdit::MoveTo(index)) {
                                Ok(_) => {
                                    this.current =
                                        p.drafts.iter().position(|d| d.id == active).unwrap();
                                    this.show_draft(this.current, false, w, cx);
                                }
                                Err(e) => {
                                    this.error = Some(e.to_string());
                                    cx.notify()
                                }
                            }
                        }))
                },
            );
            if index == self.current && project.writable() && self.sidebar_form.is_none() {
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(button))
                        .child(self.draft_menu(project, cx)),
                );
            } else {
                list = list.child(button);
            }
        }
        let action = SidebarAction::Draft(project.kind);
        let (kind, id, label, description) = match project.kind {
            Kind::Book => ("Manuscript", "add-chapter", "Chapter", "Add chapter"),
            Kind::BlogPost => ("Outline", "add-section", "Section", "Add section"),
            Kind::YoutubeScript => ("Beats", "add-beat", "Beat", "Add beat"),
        };
        let heading = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .pb_4()
            .child(
                div()
                    .text_xs()
                    .text_color(accent(cx))
                    .child(kind_label(project.kind)),
            )
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(project.title.clone()),
            );
        let heading = heading.when(!project.writable(), |d| {
            d.child(
                div()
                    .text_xs()
                    .mt_2()
                    .child("Read only. Check that the whole project is downloaded. Swift projects open read-only."),
            )
        });
        let group = if self.query.read(cx).value().trim().is_empty() {
            kind
        } else {
            "Search results"
        };
        rail()
            .child(heading)
            .child(
                div()
                    .pl_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(accent(cx)).child(group))
                    .when(project.writable(), |row| {
                        row.child(
                            Button::new(id)
                                .small()
                                .ghost()
                                .icon(Icon::new(Glyph::Plus))
                                .label(label)
                                .accessibility_label(description)
                                .on_click(
                                    cx.listener(move |this, _, w, cx| {
                                        this.open_form(action, w, cx)
                                    }),
                                ),
                        )
                    }),
            )
            .when_some(
                self.sidebar_form
                    .as_ref()
                    .filter(|f| !matches!(f.action, SidebarAction::Goal(_))),
                |rail, f| rail.child(self.form_view(f, cx)),
            )
            .child(list)
            .map(|rail| match &self.sidebar_form {
                Some(f) if matches!(f.action, SidebarAction::Goal(_)) => {
                    rail.child(self.form_view(f, cx))
                }
                Some(_) => rail,
                None if project.writable()
                    || project.goal.words().is_some()
                    || project.drafts[self.current].goal.words().is_some() =>
                {
                    rail.child(self.goals(project, cx))
                }
                None => rail,
            })
    }

    fn draft_menu(&self, project: &Project, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let editor = cx.entity();
        let kind = project.kind;
        let current = &project.drafts[self.current];
        let heading = current.publish_heading;
        let status = current.status.clone();
        let first = self.current == 0
            || kind == Kind::Book && current.chapter_id == project.drafts[0].chapter_id;
        let last = self.current + 1 == project.drafts.len()
            || kind == Kind::Book
                && current.chapter_id == project.drafts.last().unwrap().chapter_id;
        let sheet_count = project
            .drafts
            .iter()
            .filter(|d| d.chapter_id == current.chapter_id)
            .count();
        let targets: Vec<_> = project
            .drafts
            .iter()
            .enumerate()
            .filter(|(i, d)| {
                d.chapter_id != current.chapter_id
                    && (*i == 0 || project.drafts[*i - 1].chapter_id != d.chapter_id)
            })
            .map(|(i, d)| (i, d.chapter.clone()))
            .collect();
        let images = current.image_names().map(str::to_owned).collect::<Vec<_>>();
        let readonly = self.readonly();
        Button::new("draft-actions")
            .custom(sidebar_button(cx))
            .size(px(44.))
            .flex_shrink_0()
            .rounded_lg()
            .icon(Icon::new(Glyph::Ellipsis).with_size(px(20.)))
            .accessibility_label("Draft actions")
            .dropdown_menu(move |mut menu, window, cx| {
                let rename = editor.clone();
                menu = menu.min_w(px(205.)).item(
                    PopupMenuItem::new(if kind == Kind::Book {
                        "Rename chapter"
                    } else {
                        "Rename"
                    })
                    .on_click(move |_, w, cx| {
                        rename.update(cx, |view, cx| view.open_form(SidebarAction::Rename, w, cx))
                    }),
                );
                for (label, edit, disabled) in [
                    ("Move up", DraftEdit::MoveUp, first),
                    ("Move down", DraftEdit::MoveDown, last),
                    ("Publish as subheading", DraftEdit::ToggleHeading, false),
                ] {
                    if matches!(edit, DraftEdit::ToggleHeading) && kind != Kind::BlogPost {
                        continue;
                    }
                    let editor = editor.clone();
                    menu = menu.item(
                        PopupMenuItem::new(label)
                            .disabled(disabled)
                            .checked(matches!(edit, DraftEdit::ToggleHeading) && heading)
                            .on_click(move |_, w, cx| {
                                editor.update(cx, |view, cx| {
                                    if !view.flush(cx) {
                                        return;
                                    }
                                    let Some(project) = &mut view.project else {
                                        return;
                                    };
                                    match project.edit_draft(view.current, edit) {
                                        Ok(index) => {
                                            view.current = index;
                                            view.show_draft(index, false, w, cx);
                                        }
                                        Err(e) => {
                                            view.error = Some(e.to_string());
                                            cx.notify();
                                        }
                                    }
                                })
                            }),
                    );
                }
                if kind == Kind::YoutubeScript {
                    let editor = editor.clone();
                    menu = menu.item(PopupMenuItem::new("Shot notes").on_click(move |_, w, cx| {
                        editor.update(cx, |view, cx| {
                            view.research_dialog(research::Edit::Shot, w, cx)
                        })
                    }));
                }
                let history = editor.clone();
                menu = menu
                    .separator()
                    .item(
                        PopupMenuItem::new("Version History").on_click(move |_, w, cx| {
                            history.update(cx, |v, cx| v.open_history(0, w, cx))
                        }),
                    );
                let import = editor.clone();
                menu = menu.item(PopupMenuItem::new("Import Markdown…").on_click(
                    move |_, w, cx| import.update(cx, |v, cx| v.pick_file(false, w, cx)),
                ));
                menu = match kind {
                    Kind::BlogPost => {
                        let editor = editor.clone();
                        menu.item(
                            PopupMenuItem::new("Edit headline").on_click(move |_, w, cx| {
                                editor
                                    .update(cx, |v, cx| v.open_form(SidebarAction::Headline, w, cx))
                            }),
                        )
                    }
                    Kind::YoutubeScript => {
                        let attach = editor.clone();
                        menu = menu.item(PopupMenuItem::new("Attach reference image…").on_click(
                            move |_, w, cx| attach.update(cx, |v, cx| v.pick_file(true, w, cx)),
                        ));
                        for (i, name) in images.iter().enumerate() {
                            let editor = editor.clone();
                            menu =
                                menu.item(PopupMenuItem::new(format!("Detach {name}")).on_click(
                                    move |_, _, cx| {
                                        editor.update(cx, |v, cx| {
                                            if let Some(p) = &mut v.project {
                                                v.error = p
                                                    .detach_image(v.current, i)
                                                    .err()
                                                    .map(|e| e.to_string());
                                                cx.notify();
                                            }
                                        })
                                    },
                                ));
                        }
                        menu
                    }
                    Kind::Book => {
                        use lumen_core::OutlineTarget::*;
                        for (label, action) in [
                            ("Rename sheet", SidebarAction::RenameSheet),
                            ("Split sheet at caret", SidebarAction::Split(0)),
                        ] {
                            let editor = editor.clone();
                            menu =
                                menu.item(PopupMenuItem::new(label).disabled(readonly).on_click(
                                    move |_, w, cx| {
                                        editor.update(cx, |v, cx| {
                                            let action =
                                                if matches!(action, SidebarAction::Split(_)) {
                                                    SidebarAction::Split(
                                                        v.field.read(cx).selected_range().start,
                                                    )
                                                } else {
                                                    action
                                                };
                                            v.open_form(action, w, cx);
                                        })
                                    },
                                ));
                        }
                        if sheet_count > 1 && !targets.is_empty() && !readonly {
                            let targets = targets.clone();
                            let editor = editor.clone();
                            menu =
                                menu.submenu("Move sheet to", window, cx, move |mut sub, _, _| {
                                    for (index, title) in &targets {
                                        let editor = editor.clone();
                                        let to = *index;
                                        sub = sub.item(PopupMenuItem::new(title.clone()).on_click(
                                            move |_, w, cx| {
                                                editor.update(cx, |v, cx| {
                                                    if !v.flush(cx) {
                                                        return;
                                                    }
                                                    let Some(p) = &mut v.project else { return };
                                                    match p.edit_draft(
                                                        v.current,
                                                        DraftEdit::MoveSheet(to),
                                                    ) {
                                                        Ok(i) => {
                                                            v.current = i;
                                                            v.show_draft(i, false, w, cx);
                                                        }
                                                        Err(e) => {
                                                            v.error = Some(e.to_string());
                                                            cx.notify();
                                                        }
                                                    }
                                                })
                                            },
                                        ));
                                    }
                                    sub
                                });
                        }
                        for (label, target) in [
                            ("Manuscript premise", Premise),
                            ("Chapter synopsis", Chapter),
                            ("Sheet synopsis", Sheet),
                        ] {
                            let editor = editor.clone();
                            menu =
                                menu.item(PopupMenuItem::new(label).on_click(move |_, w, cx| {
                                    editor.update(cx, |v, cx| {
                                        v.research_dialog(research::Edit::Outline(target), w, cx)
                                    })
                                }));
                        }
                        menu
                    }
                }
                .separator();
                let status_editor = editor.clone();
                let status = status.clone();
                menu = menu.submenu("Status", window, cx, move |mut sub, _, _| {
                    for name in ["No status", "Draft", "In review", "Revised", "Cut"] {
                        let value = (name != "No status").then_some(name);
                        let editor = status_editor.clone();
                        sub = sub.item(
                            PopupMenuItem::new(name)
                                .checked(status.as_deref() == value)
                                .on_click(move |_, _, cx| {
                                    editor.update(cx, |v, cx| {
                                        if v.flush(cx)
                                            && let Some(p) = &mut v.project
                                        {
                                            v.error = p
                                                .edit_draft(v.current, DraftEdit::Status(value))
                                                .err()
                                                .map(|e| e.to_string());
                                            cx.notify()
                                        }
                                    })
                                }),
                        );
                    }
                    sub
                });
                let branch_editor = editor.clone();
                menu = menu.submenu("Local branches", window, cx, move |mut sub, _, cx| {
                    let view = branch_editor.read(cx);
                    let branches = view.project.as_ref().unwrap().branches(view.current);
                    let create = branch_editor.clone();
                    sub = sub.item(PopupMenuItem::new("New branch…").on_click(move |_, w, cx| {
                        create.update(cx, |v, cx| v.open_form(SidebarAction::Branch, w, cx))
                    }));
                    let branches = match branches {
                        Ok(b) => b,
                        Err(e) => {
                            return sub.item(PopupMenuItem::new(e.to_string()).disabled(true));
                        }
                    };
                    for (name, active) in branches {
                        let editor = branch_editor.clone();
                        sub = sub.item(
                            PopupMenuItem::new(name.clone())
                                .checked(active)
                                .disabled(active)
                                .on_click(move |_, w, cx| {
                                    editor.update(cx, |v, cx| {
                                        if v.flush(cx)
                                            && let Some(p) = &mut v.project
                                        {
                                            let result = p.switch_branch(v.current, &name, false);
                                            v.positions.remove(&p.drafts[v.current].id.as_u128());
                                            v.show_draft(v.current, true, w, cx);
                                            v.error = result.err().map(|e| e.to_string());
                                        }
                                    })
                                }),
                        );
                    }
                    sub
                });
                let find = editor.clone();
                menu = menu.item(PopupMenuItem::new("Find and replace…").on_click(
                    move |_, w, cx| {
                        find.update(cx, |v, cx| {
                            v.open_form(SidebarAction::Replace(false), w, cx)
                        })
                    },
                ));
                menu
            })
    }

    fn format_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let editor = cx.entity();
        Button::new("format")
            .small()
            .ghost()
            .label("Format")
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, cx| {
                let view = editor.read(cx);
                let input = view.field.read(cx);
                let text = input.value();
                let selection = input.selected_range();
                let empty = text[selection.clone()].trim().is_empty();
                menu = menu.min_w(px(210.)).accessibility_label("Format");
                for (format, label) in [
                    (Format::Bold, "Bold"),
                    (Format::Italic, "Italic"),
                    (Format::Body, "Body"),
                    (Format::Heading, "Heading"),
                    (Format::Subheading, "Subheading"),
                    (Format::Quote, "Block Quotation"),
                    (Format::Bullet, "Bulleted List"),
                ] {
                    if format == Format::Body {
                        menu = menu.separator();
                    }
                    let editor = editor.clone();
                    let item = if format.inline() {
                        PopupMenuItem::element(move |_, _| {
                            div()
                                .when(format == Format::Bold, |d| d.font_weight(FontWeight::BOLD))
                                .when(format == Format::Italic, |d| d.italic())
                                .child(label)
                        })
                        .accessibility_label(label)
                    } else {
                        PopupMenuItem::new(label)
                    };
                    menu = menu.item(
                        item.disabled(format.inline() && empty)
                            .checked(format.active(&text, selection.clone()))
                            .on_click(move |_, w, cx| {
                                editor.update(cx, |view, cx| view.apply_format(format, w, cx))
                            }),
                    );
                }
                menu
            })
    }

    pub(super) fn toggle_typewriter(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.typewriter = !self.typewriter;
        self.field.update(cx, |input, cx| {
            input.set_cursor_surrounding_lines(self.typewriter.then_some(1000), w, cx);
            input.focus(w, cx);
        });
        cx.notify()
    }

    fn foreground(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let view = div()
            .occlude()
            .size_full()
            .flex()
            .flex_col()
            .text_color(cx.theme().foreground)
            .capture_key_down(cx.listener(Self::keys))
            .child(self.titlebar(cx))
            .when_some(self.menu_bar.clone(), |view, bar| {
                view.child(
                    div()
                        .w_full()
                        .h(px(30.))
                        .flex_shrink_0()
                        .px_2()
                        .bg(cx.theme().background)
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(bar),
                )
            });
        let view = self.menu_actions(view, window, cx);
        if let Some(form) = &self.wizard {
            return view.child(self.wizard_view(form, cx));
        }
        if let Some(preview) = &self.preview {
            return view.child(self.preview_page(preview, cx));
        }
        if let Some(page) = &self.history {
            return view.child(self.history_page(page, window, cx));
        }
        let view = view.when(
            self.project.as_ref().is_some_and(Project::writable),
            |view| {
                view.on_action(
                    cx.listener(|this, _: &VersionHistory, w, cx| this.open_history(0, w, cx)),
                )
            },
        );
        let research = self.research.is_some() && !self.focus;
        let compact = research && window.viewport_size().width < px(RESEARCH_BREAKPOINT);
        let readonly = self.readonly();
        let editor = cx.weak_entity();
        let selectable = self.project.is_some() && !readonly;
        let selected = selectable && !self.field.read(cx).selected_value().trim().is_empty();
        let note = self.project.as_ref().and_then(|p| {
            selected
                .then(|| self.selected_note(cx))
                .flatten()
                .map(|i| &p.comments[i])
        });
        let highlight = if note.is_some_and(|n| n.highlighted) {
            "Remove highlight"
        } else {
            "Highlight"
        };
        let comment = if note.is_some_and(|n| !n.comment.is_empty()) {
            "Edit comment"
        } else {
            "Comment"
        };
        let input = self.field.downgrade();
        let view = view
            .on_action(
                cx.listener(|this, _: &HighlightPassage, w, cx| this.highlight_passage(w, cx)),
            )
            .on_action(cx.listener(|this, _: &CommentPassage, w, cx| {
                this.research_dialog(research::Edit::Comment(None), w, cx)
            }));
        let field = Textarea::new(&self.field)
            .when(selectable, |field| {
                field.context_menu(move |menu, _, cx| {
                    let Some(input) = input.upgrade() else {
                        return menu;
                    };
                    let state = input.read(cx);
                    let menu = if state.selected_value().trim().is_empty() {
                        menu
                    } else {
                        menu.menu(highlight, Box::new(HighlightPassage))
                            .menu(comment, Box::new(CommentPassage))
                            .separator()
                    };
                    let menu =
                        spelling_context_menu(menu, state.context_menu_misspelling(cx).as_ref());
                    default_context_menu(menu, state.context_menu_capabilities())
                })
            })
            .appearance(false)
            .bordered(false)
            .readonly(readonly)
            .aria_label("Manuscript text")
            .w_full()
            .h(relative(1.))
            .text_size(px(18.))
            .line_height(px(30.))
            .on_token_click(cx.listener(Self::open_citation))
            .token(move |ctx, _, cx| {
                let mut element = div().h(ctx.line_height());
                if ctx.token().id().as_ref() == "source" {
                    let editor = editor.clone();
                    element = element
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            // GPUI selects the token before delivering its click.
                            let _ = editor.update(cx, |this, cx| {
                                this.before_citation =
                                    Some(DraftPosition::capture(this.field.read(cx)));
                            });
                        })
                        .text_sm()
                        .text_color(cx.theme().link)
                        .child(ctx.token().label().clone());
                } else if ctx.token().id().as_ref() == "block" {
                    element = element
                        .w(px(20.))
                        .text_color(accent(cx))
                        .child(ctx.token().label().clone());
                } else {
                    element = element.w(px(0.));
                }
                element
            });
        let muted = cx.theme().muted_foreground;
        let toolbar = div()
            .flex()
            .items_center()
            .h(px(44.))
            .px_4()
            .gap_1()
            .when_some(self.project.as_ref(), |bar, p| {
                let d = &p.drafts[self.current];
                let title = if p.kind == Kind::Book {
                    if d.title == "Opening" {
                        d.chapter.clone()
                    } else {
                        format!("{} / {}", d.chapter, d.title)
                    }
                } else {
                    d.title.clone()
                };
                bar.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .text_color(muted)
                        .child(title),
                )
            })
            .when(!readonly, |bar| bar.child(self.format_menu(cx)))
            .when(self.project.is_none(), |bar| bar.child(div().flex_1()))
            .child(
                Button::new("markup")
                    .ghost()
                    .small()
                    .label(if self.markup {
                        "Show Prose"
                    } else {
                        "Show Markdown"
                    })
                    .on_click(cx.listener(|this, _, w, cx| this.toggle_markup(w, cx))),
            )
            .when(self.project.is_some(), |bar| {
                bar.child(
                    Button::new("research")
                        .small()
                        .ghost()
                        .selected(research)
                        .label("Research")
                        .on_click(cx.listener(|this, _, w, cx| this.toggle_research(w, cx))),
                )
            })
            .child(
                Button::new("preview")
                    .small()
                    .ghost()
                    .label("Preview")
                    .on_click(cx.listener(|this, _, w, cx| this.open_preview(false, w, cx))),
            )
            .child(
                Button::new("typewriter")
                    .ghost()
                    .small()
                    .selected(self.typewriter)
                    .label("Typewriter")
                    .on_click(cx.listener(|this, _, w, cx| this.toggle_typewriter(w, cx))),
            )
            .child(
                Button::new("focus")
                    .small()
                    .ghost()
                    .label("Focus")
                    .on_click(cx.listener(|this, _, w, cx| this.toggle_focus(w, cx))),
            );
        let status = match &self.project {
            None => "Practice draft · Changes are not saved",
            Some(_) if readonly => "Read only",
            Some(_) if self.dirty => "Unsaved changes",
            _ => "Saved locally",
        };
        let footer = div()
            .flex()
            .h(px(48.))
            .px_5()
            .gap_2()
            .items_center()
            .text_sm()
            .text_color(muted)
            .when(!selected, |bar| bar.child(format!("{} words", self.words)))
            .when(selected, |bar| {
                bar.child(
                    Button::new("highlight-passage")
                        .small()
                        .ghost()
                        .label(highlight)
                        .on_click(cx.listener(|this, _, w, cx| this.highlight_passage(w, cx))),
                )
                .child(
                    Button::new("comment-passage")
                        .small()
                        .ghost()
                        .label(comment)
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.research_dialog(research::Edit::Comment(None), w, cx)
                        })),
                )
            })
            .child(div().flex_1())
            .when_some(self.project.as_ref(), |bar, p| {
                bar.child(
                    Button::new("prev")
                        .ghost()
                        .small()
                        .icon(Icon::new(Glyph::ChevronLeft))
                        .accessibility_label("Previous draft")
                        .disabled(self.current == 0)
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.navigate(this.current.saturating_sub(1), w, cx)
                        })),
                )
                .child(format!("{} / {}", self.current + 1, p.drafts.len()))
                .child(
                    Button::new("next")
                        .ghost()
                        .small()
                        .icon(Icon::new(Glyph::ChevronRight))
                        .accessibility_label("Next draft")
                        .disabled(self.current + 1 == p.drafts.len())
                        .on_click(
                            cx.listener(|this, _, w, cx| this.navigate(this.current + 1, w, cx)),
                        ),
                )
            })
            .when(!selected, |bar| bar.child(status));
        let draft = self.format_actions(div(), cx);
        let follow = cx.weak_entity();
        let paper = self
            .paper(cx)
            .flex()
            .flex_col()
            .when(!self.focus, |v| v.child(toolbar))
            .when_some(
                self.project.as_ref().and_then(Project::structure_review),
                |v, review| {
                    v.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_4()
                            .py_2()
                            .bg(rgba(0xe5a22324))
                            .child(div().flex_1().text_sm().child(if review.waiting {
                                "Waiting for project versions to finish syncing."
                            } else {
                                "Project structure changed on another device or in this folder."
                            }))
                            .child(
                                Button::new("review-structure")
                                    .small()
                                    .label(if review.waiting {
                                        "Check again"
                                    } else {
                                        "Review structure"
                                    })
                                    .on_click(
                                        cx.listener(|this, _, w, cx| this.review_structure(w, cx)),
                                    ),
                            ),
                    )
                },
            )
            .when(
                !self.later
                    && self
                        .project
                        .as_ref()
                        .is_some_and(|p| p.needs_review(self.current)),
                |v| {
                    v.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_4()
                            .py_2()
                            .bg(rgba(0xe5a22324))
                            .child(
                                div().flex_1().text_sm().child(
                                    self.project
                                        .as_ref()
                                        .unwrap()
                                        .review_message(self.current)
                                        .unwrap_or_default(),
                                ),
                            )
                            .child(
                                Button::new("review")
                                    .small()
                                    .label("Review changes")
                                    .on_click(
                                        cx.listener(|this, _, w, cx| this.open_history(0, w, cx)),
                                    ),
                            )
                            .child(
                                Button::new("later")
                                    .small()
                                    .ghost()
                                    .label("Later")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.later = true;
                                        cx.notify();
                                    })),
                            ),
                    )
                },
            )
            .when_some(self.error.clone(), |v, error| {
                v.child(
                    div()
                        .flex()
                        .items_center()
                        .px_5()
                        .py_2()
                        .gap_2()
                        .text_sm()
                        .child(div().flex_1().text_color(cx.theme().danger).child(error))
                        .when(self.dirty, |bar| {
                            bar.child(
                                Button::new("save-copy")
                                    .label("Save a copy")
                                    .on_click(cx.listener(|this, _, _, cx| this.save_copy(cx))),
                            )
                            .child(
                                Button::new("retry")
                                    .label("Retry Save")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.flush(cx);
                                    })),
                            )
                        }),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .justify_center()
                    .px_8()
                    .pt_6()
                    .when(self.typewriter, |v| {
                        v.overflow_hidden()
                            .on_children_prepainted(move |bounds, w, cx| {
                                let Some(editor) = follow.upgrade() else {
                                    return;
                                };
                                let view = editor.read(cx);
                                let Some(geometry) = view.field.read(cx).prepaint_caret_geometry()
                                else {
                                    return;
                                };
                                let Some(area) = bounds.first() else { return };
                                let caret = geometry.cursor_bounds().center().y;
                                if caret < area.top() || caret > area.bottom() {
                                    return;
                                }
                                let shift = area.center().y - caret;
                                if (view.caret_shift - shift).abs() > px(1.) {
                                    editor.update(cx, |e, cx| {
                                        e.caret_shift = shift;
                                        cx.notify()
                                    });
                                    w.refresh();
                                }
                            })
                    })
                    .child(
                        draft
                            .when(self.typewriter, |v| v.relative().top(self.caret_shift))
                            .max_w(px(680.))
                            .size_full()
                            .capture_action(cx.listener(|this, enter: &Enter, w, cx| {
                                if !enter.shift && !enter.secondary && this.continue_list(w, cx) {
                                    cx.stop_propagation();
                                }
                            }))
                            .child(field),
                    ),
            )
            .when(!self.focus, |v| v.child(footer));
        view.child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .when(!self.focus && !compact, |v| {
                    v.when_some(self.project.as_ref(), |v, p| {
                        v.child(self.project_rail(p, cx))
                    })
                })
                .child(paper)
                .when_some(self.project.as_ref().filter(|_| research), |v, p| {
                    v.child(self.research_panel(p, cx))
                }),
        )
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // One material spans the title bar and sidebar. The GPUI foreground owns all input.
        div()
            .relative()
            .size_full()
            .bg(cx.theme().muted)
            .when_some(self.material.clone(), |v, material| {
                v.child(div().absolute().inset_0().child(material))
            })
            .child(self.foreground(window, cx))
    }
}
