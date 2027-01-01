use super::*;
use gpui::component::Disableable;
use lumen_core::history::{Review, Revision};
use notify::{RecursiveMode, Watcher};
use similar::{ChangeTag, DiffTag, TextDiff};
use std::{io, ops::Range, path::Path, time::Duration};

pub fn open_project(path: &Path) -> io::Result<Project> {
    Project::open_with_history(path, &app_data()?.join("Revisions"))
}

pub(super) fn attach(p: &mut Project) -> io::Result<()> {
    if p.writable() {
        p.enable_history(&app_data()?.join("Revisions"))?;
    }
    Ok(())
}

pub(super) fn backup_warning(p: &Project) -> Option<String> {
    if !p.writable() {
        return None;
    }
    app_data()
        .and_then(|dir| p.backup(&dir.join("Backups")))
        .err()
        .map(|e| format!("Backup failed: {e}"))
}

pub(super) struct Page {
    focus: FocusHandle,
    versions: Vec<Revision>,
    selected: usize,
    review: Option<Review>,
    left: Entity<TextareaState>,
    right: Entity<TextareaState>,
    result: Entity<TextareaState>,
    differences: Vec<(Range<usize>, Range<usize>)>,
    position: usize,
}

fn differences(a: &str, b: &str) -> Vec<(Range<usize>, Range<usize>)> {
    let diff = TextDiff::configure()
        .timeout(Duration::from_millis(60))
        .diff_lines(a, b);
    let offsets = |lines: &[&str]| {
        let mut offsets = vec![0];
        for s in lines {
            offsets.push(offsets.last().unwrap() + s.len());
        }
        offsets
    };
    let left = offsets(diff.old_slices());
    let right = offsets(diff.new_slices());
    diff.ops()
        .iter()
        .filter(|op| op.tag() != DiffTag::Equal)
        .map(|op| {
            let a = op.old_range();
            let b = op.new_range();
            (left[a.start]..left[a.end], right[b.start]..right[b.end])
        })
        .collect()
}

impl Page {
    fn select(&self, cx: &mut App) {
        if let Some((a, b)) = self.differences.get(self.position) {
            self.left
                .update(cx, |v, cx| v.set_selected_range(a.clone(), cx));
            self.right
                .update(cx, |v, cx| v.set_selected_range(b.clone(), cx));
        }
    }

    fn replace(&self, other: bool, w: &mut Window, cx: &mut App) {
        let Some((a, b)) = self.differences.get(self.position) else {
            return;
        };
        let Some(review) = &self.review else { return };
        self.result.update(cx, |field, cx| {
            let value = field.value();
            let mut target = a.clone();
            for (old, new) in differences(&review.current, &value) {
                if old == *a {
                    target = new;
                    break;
                }
                if old.end <= a.start {
                    target = (new.end + a.start - old.end)..(new.end + a.end - old.end);
                } else if old.start < a.end {
                    // An edit spans several passages. Only replace an explicit selection.
                    target = field.selected_range();
                    break;
                }
            }
            let passage = if other {
                &review.other[b.clone()]
            } else {
                &review.current[a.clone()]
            };
            field.set_selected_range(target, cx);
            field.replace(passage.to_string(), w, cx);
            field.focus(w, cx);
        });
    }
}

impl Editor {
    pub(super) fn readonly(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|p| !p.writable() || p.needs_review(self.current))
    }

    pub(super) fn watch_project(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.watch = None;
        let Some(p) = self.project.as_ref().filter(|p| p.writable()) else {
            return;
        };
        if cfg!(test) {
            return;
        }
        let (tx, rx) = async_channel::bounded(1);
        let watch = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if !event.is_ok_and(|e| e.kind.is_access()) {
                let _ = tx.try_send(());
            }
        })
        .and_then(|mut watcher| {
            watcher.watch(p.root(), RecursiveMode::Recursive)?;
            Ok(watcher)
        });
        let watcher = match watch {
            Ok(watcher) => watcher,
            Err(e) => {
                self.error = Some(format!("Live folder monitoring unavailable. {e}"));
                return;
            }
        };
        self.watch = Some(cx.spawn_in(w, async move |this, cx| {
            let _watcher = watcher;
            while rx.recv().await.is_ok() {
                cx.background_executor()
                    .timer(Duration::from_millis(400))
                    .await;
                let _ = rx.try_recv();
                if this
                    .update_in(cx, |this, w, cx| this.check_changes(w, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    pub(super) fn check_changes(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if w.has_active_dialog(cx)
            || self.history.is_some()
            || self.preview.is_some()
            || self.wizard.is_some()
            || self.field.read(cx).is_composing()
        {
            return;
        }
        let Some(p) = self.project.as_mut().filter(|p| p.writable()) else {
            return;
        };
        if let Err(e) = p.scan(self.dirty.then_some(self.current)) {
            self.error = Some(e.to_string());
        }
        if !self.dirty && self.field.read(cx).value().as_ref() != p.drafts[self.current].text {
            let text = p.drafts[self.current].text.clone();
            self.field.update(cx, |v, cx| v.set_value(text, w, cx));
            self.refresh(cx);
        }
        cx.notify();
    }

    pub(super) fn save_copy(&self, cx: &mut Context<Self>) {
        let dir = dirs::document_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let choice = cx.prompt_for_new_path(&dir, Some("Recovered draft.md"));
        let text = self
            .history
            .as_ref()
            .map_or(&self.field, |page| &page.result)
            .read(cx)
            .value();
        cx.spawn(async move |this, cx| {
            let result = match choice.await {
                Ok(Ok(Some(path))) => lumen_core::export::save(&path, text.as_bytes()),
                Ok(Ok(None)) => return,
                _ => Err(io::Error::other("Couldn't open the save dialog.")),
            };
            let _ = this.update(cx, |view, cx| {
                view.error = Some(match result {
                    Ok(()) => "Copy saved. Retry saving the original before closing.".into(),
                    Err(e) => e.to_string(),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn save_review(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(page) = self.history.as_mut() else {
            return true;
        };

        if page.result.read(cx).is_composing() {
            return false;
        }
        let Some(r) = &mut page.review else {
            return true;
        };
        let value = page.result.read(cx).value();
        if r.result == value.as_ref() {
            return true;
        }
        if let Err(e) = self
            .project
            .as_ref()
            .unwrap()
            .remember_review(r, &page.result.read(cx).value())
        {
            self.error = Some(e.to_string());
            cx.notify();
            return false;
        }
        r.result = value.to_string();
        true
    }

    pub(super) fn open_history(&mut self, selected: usize, w: &mut Window, cx: &mut Context<Self>) {
        if self.wizard.is_some() || self.preview.is_some() || !self.flush(cx) {
            return;
        }
        let Some(p) = self.project.as_mut().filter(|p| p.writable()) else {
            return;
        };
        let mut load = || -> io::Result<_> {
            p.check_draft(self.current)?;
            let versions = p.versions(self.current)?;
            let review = versions
                .get(selected)
                .map(|r| p.review(self.current, r))
                .transpose()?;
            Ok((versions, review))
        };
        let (versions, review) = match (load)() {
            Ok(result) => result,
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let current = &p.drafts[self.current].text;
        let other = review.as_ref().map_or(current, |r| &r.other);
        let differences = differences(current, other);
        let mut left_styles = Vec::new();
        let mut right_styles = Vec::new();
        for (a, b) in &differences {
            let mut x = a.start;
            let mut y = b.start;
            for word in TextDiff::configure()
                .timeout(Duration::from_millis(10))
                .diff_words(&current[a.clone()], &other[b.clone()])
                .iter_all_changes()
            {
                let n = word.value().len();
                let mark = |range| {
                    TextDecoration::new(
                        range,
                        HighlightStyle {
                            background_color: Some(rgba(0xdca43145).into()),
                            ..Default::default()
                        },
                    )
                };
                match word.tag() {
                    ChangeTag::Delete => {
                        left_styles.push(mark(x..x + n));
                        x += n;
                    }
                    ChangeTag::Insert => {
                        right_styles.push(mark(y..y + n));
                        y += n;
                    }
                    ChangeTag::Equal => {
                        x += n;
                        y += n;
                    }
                }
            }
        }
        let mut input = |text: &str| {
            cx.new(|cx| {
                TextareaState::new(w, cx)
                    .soft_wrap(true)
                    .default_value(text.to_owned())
            })
        };
        let left = input(current);
        let right = input(other);
        let result = input(review.as_ref().map_or(current, |r| &r.result));
        left.update(cx, |v, cx| v.set_decorations(left_styles, cx));
        right.update(cx, |v, cx| v.set_decorations(right_styles, cx));
        cx.subscribe(&result, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(page) = &mut this.history
                && page.result == input
            {
                this.save_review(cx);
            }
        })
        .detach();
        let page = Page {
            focus: cx.focus_handle(),
            versions,
            selected,
            review,
            left,
            right,
            result,
            differences,
            position: 0,
        };
        page.select(cx);
        page.focus.focus(w, cx);
        self.history = Some(page);
        self.error = None;
        cx.notify();
    }

    pub(super) fn next_difference(
        &mut self,
        previous: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(page) = &mut self.history
            && !page.differences.is_empty()
        {
            let n = page.differences.len();
            page.position = (page.position + if previous { n - 1 } else { 1 }) % n;
            page.select(cx);
            cx.notify();
        }
    }

    pub(super) fn close_history(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.save_review(cx) {
            self.history = None;
            self.later = false;
            self.check_changes(w, cx);
            self.field.update(cx, |v, cx| v.focus(w, cx));
            cx.notify();
        }
    }

    fn apply_review(&mut self, restore: bool, keep: bool, w: &mut Window, cx: &mut Context<Self>) {
        if !self.save_review(cx) {
            return;
        }
        let page = self.history.as_ref().unwrap();
        let Some(review) = &page.review else { return };
        let result = page.result.read(cx).value();
        let text = if restore {
            &review.other
        } else if keep {
            &review.current
        } else {
            result.as_ref()
        };
        let p = self.project.as_mut().unwrap();
        match p.resolve(self.current, review, text, keep) {
            Ok(()) => {
                self.error = None;
                self.close_history(w, cx);
            }
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }
}

impl Editor {
    pub(super) fn history_page(&self, page: &Page, w: &Window, cx: &mut Context<Self>) -> Div {
        let project = self.project.as_ref().unwrap();
        let draft = &project.drafts[self.current];
        let narrow = w.viewport_size().width < px(970.);
        let label = if draft.title == "Opening" {
            &draft.chapter
        } else {
            &draft.title
        };
        let muted = cx.theme().muted_foreground;
        let base = div()
            .track_focus(&page.focus)
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .p_4()
            .gap_2()
            .bg(cx.theme().background)
            .when_some(self.error.clone(), |v, message| {
                v.child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .text_color(cx.theme().danger)
                                .child(message),
                        )
                        .child(
                            Button::new("save-review-copy")
                                .label("Save a copy")
                                .on_click(cx.listener(|this, _, _, cx| this.save_copy(cx))),
                        ),
                )
            });
        let Some(review) = &page.review else {
            return base.child(div().text_lg().child(label.clone())).child(
                project
                    .review_message(self.current)
                    .unwrap_or("No earlier versions yet."),
            );
        };
        let mut list = div()
            .id("versions")
            .flex()
            .flex_col()
            .gap_1()
            .w(px(198.))
            .flex_shrink_0()
            .overflow_y_scroll();
        for (i, r) in page.versions.iter().enumerate() {
            let date = jiff::Timestamp::from_second(r.time)
                .map(|t| {
                    t.to_zoned(jiff::tz::TimeZone::system())
                        .strftime("%b %d, %Y · %H:%M")
                        .to_string()
                })
                .unwrap_or_default();
            let origin = if matches!(r.reason.as_str(), "External edit" | "Conflict copy") {
                "External".to_owned()
            } else if project.is_local_version(r) {
                "This device".into()
            } else {
                format!("Device {}", &r.device.to_string()[..6])
            };
            list = list.child(
                Button::new(("version", i))
                    .ghost()
                    .w_full()
                    .h(px(76.))
                    .when(i == page.selected, |b| b.bg(cx.theme().muted))
                    .accessibility_label(format!("{date} {origin} {}", r.reason))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .text_xs()
                            .gap_1()
                            .child(date)
                            .child(
                                div()
                                    .truncate()
                                    .child(format!("{origin} · {} words", r.words)),
                            )
                            .child(div().text_color(muted).truncate().child(r.reason.clone())),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| this.open_history(i, w, cx))),
            );
        }
        let count = page.differences.len();
        let panel = |other: bool, cx: &mut Context<Self>| {
            let name = if other {
                "Selected version"
            } else {
                "Current draft"
            };
            div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_sm().child(name))
                        .child(
                            Button::new(if other { "use-other" } else { "use-current" })
                                .small()
                                .ghost()
                                .disabled(count == 0)
                                .label("Use passage")
                                .accessibility_label(format!("Use passage from {name}"))
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.history.as_ref().unwrap().replace(other, w, cx);
                                    this.save_review(cx);
                                })),
                        ),
                )
                .child(
                    div().flex_1().min_h_0().child(
                        Textarea::new(if other { &page.right } else { &page.left })
                            .readonly(true)
                            .aria_label(name)
                            .w_full()
                            .h_full()
                            .text_size(px(16.))
                            .line_height(px(25.)),
                    ),
                )
        };
        let body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label.clone()),
                    )
                    .child(div().text_sm().text_color(muted).child(if count == 0 {
                        "Identical text".into()
                    } else {
                        format!("Difference {} of {count}", page.position + 1)
                    }))
                    .child(
                        Button::new("previous-change")
                            .small()
                            .label("Previous")
                            .disabled(count < 2)
                            .on_click(
                                cx.listener(|this, _, w, cx| this.next_difference(true, w, cx)),
                            ),
                    )
                    .child(
                        Button::new("next-change")
                            .small()
                            .label("Next")
                            .disabled(count < 2)
                            .on_click(
                                cx.listener(|this, _, w, cx| this.next_difference(false, w, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_2()
                    .when(narrow, |d| d.flex_col())
                    .child(panel(false, cx))
                    .child(panel(true, cx)),
            )
            .child(div().text_sm().child("Result · Edit freely"))
            .child(
                div().h(relative(if narrow { 0.25 } else { 0.36 })).child(
                    Textarea::new(&page.result)
                        .aria_label("Editable result")
                        .w_full()
                        .h_full()
                        .text_size(px(16.))
                        .line_height(px(25.)),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("restore-version")
                            .small()
                            .label("Restore selected")
                            .on_click(
                                cx.listener(|this, _, w, cx| this.apply_review(true, false, w, cx)),
                            ),
                    )
                    .when(review.conflict, |d| {
                        d.child(
                            Button::new("keep-both")
                                .small()
                                .label("Keep both")
                                .on_click(cx.listener(|this, _, w, cx| {
                                    this.apply_review(false, true, w, cx)
                                })),
                        )
                    })
                    .child(
                        Button::new("save-resolution")
                            .small()
                            .primary()
                            .label(if review.conflict {
                                "Save resolution"
                            } else {
                                "Save result"
                            })
                            .on_click(
                                cx.listener(|this, _, w, cx| {
                                    this.apply_review(false, false, w, cx)
                                }),
                            ),
                    ),
            );
        base.child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap_4()
                .child(list)
                .child(body),
        )
    }
}

impl Editor {
    pub(super) fn review_structure(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.flush(cx) {
            return;
        }
        self.check_changes(w, cx);
        let Some(project) = self.project.as_ref() else {
            return;
        };
        let Some(review) = project.structure_review().filter(|r| !r.waiting) else {
            return;
        };
        let review = std::rc::Rc::new(review.clone());
        let editor = cx.entity();
        let descriptions = [false, true].map(|side| {
            let text = review.description(project, side);
            cx.new(|cx| {
                TextareaState::new(w, cx)
                    .soft_wrap(true)
                    .default_value(text)
            })
        });
        let message = format!(
            "{} · Both options keep added drafts. Choose which version wins where changes overlap. Draft text stays unchanged.",
            review.filename()
        );
        w.open_dialog(cx, move |dialog, w, _| {
            let mut panes = div().flex().gap_3().w_full();
            for (i, (label, action)) in [
                ("Project folder", "Use folder version"),
                ("Other checkpoint", "Use other version"),
            ]
            .into_iter()
            .enumerate()
            {
                let review = review.clone();
                let editor = editor.clone();
                let button =
                    Button::new(("use-structure", i))
                        .label(action)
                        .on_click(move |_, w, cx| {
                            w.close_dialog(cx);
                            editor.update(cx, |this, cx| {
                                let Some(p) = &mut this.project else { return };
                                let active = p.drafts[this.current].id;
                                let result = p.resolve_structure(&review, i == 1);
                                this.current =
                                    p.drafts.iter().position(|d| d.id == active).unwrap_or(0);
                                this.error = result.err().map(|e| e.to_string());
                                this.research = None;
                                w.set_window_title(&this.window_title());
                                this.show_draft(this.current, true, w, cx);
                                this.check_changes(w, cx);
                            });
                        });
                let text = Textarea::new(&descriptions[i])
                    .aria_label(label)
                    .readonly(true)
                    .h((w.viewport_size().height * 0.45).min(px(400.)))
                    .w_full();
                panes = panes.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(label),
                        )
                        .child(text)
                        .child(button),
                );
            }
            let later = Button::new("later-structure")
                .ghost()
                .label("Review later")
                .on_click(|_, w, cx| w.close_dialog(cx));
            dialog
                .title("Review project structure")
                .w((w.viewport_size().width - px(48.)).min(px(920.)))
                .child(div().text_sm().child(message.clone()))
                .child(panes)
                .footer(div().flex().justify_end().child(later))
        });
    }
}
