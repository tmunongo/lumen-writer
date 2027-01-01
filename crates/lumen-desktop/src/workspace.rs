use super::*;
use gpui::component::input::InputState;
use lumen_core::templates::{self, Template};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub(super) struct Wizard {
    pub templates: Vec<Template>,
    pub template_name: Entity<InputState>,
    pub selected: Option<usize>,
    pub deleting: bool,
    pub kind: Kind,
    pub name: Entity<InputState>,
    pub goal: Entity<InputState>,
    pub parent: Entity<InputState>,
    pub outline: Entity<TextareaState>,
}

#[derive(Clone, Copy)]
pub(super) enum SidebarAction {
    Draft(Kind),
    Session,
    Branch,
    Replace(bool),
    Rename,
    RenameSheet,
    Split(usize),
    Headline,
    Goal(Option<usize>),
}

pub(super) struct SidebarForm {
    pub replacement: Option<Entity<InputState>>,
    pub confirmation: Option<(String, String, Vec<String>, String)>,
    pub action: SidebarAction,
    pub deadline: Option<Entity<InputState>>,
    pub input: Entity<InputState>,
    pub error: Option<String>,
}

impl SidebarForm {
    pub fn find_range(&self, cx: &App, text: &str) -> Option<std::ops::Range<usize>> {
        let SidebarAction::Replace(regex) = self.action else {
            return None;
        };
        let search = self.input.read(cx).value();
        if search.is_empty() {
            return None;
        }
        lumen_core::prose::search_pattern(&search, regex)
            .ok()?
            .find(text)
            .map(|m| m.range())
    }
}

fn parse_goal(input: &str) -> Result<Option<i64>, String> {
    let input = input.trim();
    if input.is_empty() {
        return Ok(None);
    }
    input
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .map(Some)
        .ok_or_else(|| "Enter a positive whole number for the word goal.".into())
}

impl Editor {
    pub fn welcome(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut editor = Self::new(None, SAMPLE, window, cx);
        editor.new_project(window, cx);
        editor
    }

    pub(super) fn new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview.is_some() || self.wizard.is_some() || !self.flush(cx) {
            return;
        }
        let location = self
            .project
            .as_ref()
            .and_then(|p| p.root().parent())
            .map(Path::to_owned)
            .or_else(|| dirs::document_dir().filter(|p| p.is_dir()))
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Project name"));
        name.update(cx, |input, cx| input.focus(window, cx));
        self.sidebar_form = None;
        self.error = None;
        let templates = app_data()
            .and_then(|dir| templates::load(&dir))
            .unwrap_or_else(|e| {
                self.error = Some(format!("Cannot load templates. {e}"));
                Vec::new()
            });
        self.wizard = Some(Wizard {
            templates,
            template_name: cx.new(|cx| InputState::new(window, cx).placeholder("Template name")),
            selected: None,
            deleting: false,
            kind: Kind::Book,
            name,
            goal: cx.new(|cx| InputState::new(window, cx).placeholder("Optional")),
            parent: cx.new(|cx| {
                InputState::new(window, cx).default_value(location.display().to_string())
            }),
            outline: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(4)
                    .placeholder("One chapter per line")
            }),
        });
        window.set_window_title("Lumen · New Project");
        cx.notify();
    }

    pub(super) fn select_kind(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.wizard {
            form.selected = None;
            form.deleting = false;
            form.kind = kind;
            form.outline.update(cx, |input, cx| {
                input.set_placeholder(
                    match kind {
                        Kind::Book => "One chapter per line",
                        Kind::BlogPost => "One point per line",
                        Kind::YoutubeScript => "One beat per line",
                    },
                    window,
                    cx,
                )
            });
            self.error = None;
            cx.notify();
        }
    }

    pub(super) fn apply_template(
        &mut self,
        index: Option<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = &self.wizard else { return };
        let (kind, outline, goal) = if let Some(i) = index {
            let t = &form.templates[i];
            (t.kind, t.outline.clone(), t.goal)
        } else {
            let Some(p) = &self.project else { return };
            let mut previous = None;
            let titles = p
                .drafts
                .iter()
                .filter_map(|d| {
                    if p.kind != Kind::Book {
                        Some(d.title.as_str())
                    } else if previous.replace(d.chapter_id) != Some(d.chapter_id) {
                        Some(d.chapter.as_str())
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            (p.kind, titles.join("\n"), p.goal.words())
        };
        self.select_kind(kind, w, cx);
        let form = self.wizard.as_mut().unwrap();
        form.selected = index;
        form.goal.update(cx, |v, cx| {
            v.select_all(w, cx);
            v.replace(goal.map(|n| n.to_string()).unwrap_or_default(), w, cx)
        });
        form.outline.update(cx, |v, cx| {
            v.select_all(w, cx);
            v.replace(outline, w, cx);
            v.set_selected_range(0..0, cx);
        });
        form.name.update(cx, |v, cx| v.focus(w, cx));
    }

    pub(super) fn change_template(&mut self, delete: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &mut self.wizard else { return };
        let mut next = form.templates.clone();
        let selected = if delete {
            let Some(index) = form.selected else { return };
            if !form.deleting {
                form.deleting = true;
                cx.notify();
                return;
            }
            next.remove(index);
            None
        } else {
            let name = form.template_name.read(cx).value().trim().to_owned();
            let goal = parse_goal(&form.goal.read(cx).value()).and_then(|goal| {
                if name.is_empty() {
                    return Err("Enter a template name.".into());
                }
                if next
                    .iter()
                    .any(|t| t.name.to_lowercase() == name.to_lowercase())
                {
                    return Err("Choose a different template name.".into());
                }
                Ok(goal)
            });
            match goal {
                Err(e) => {
                    self.error = Some(e);
                    cx.notify();
                    return;
                }
                Ok(goal) => next.push(Template {
                    name,
                    kind: form.kind,
                    outline: form.outline.read(cx).value().to_string(),
                    goal,
                }),
            }
            Some(next.len() - 1)
        };
        match app_data().and_then(|dir| templates::save(&dir, &form.templates, &next)) {
            Ok(()) => {
                form.templates = next;
                form.selected = selected;
                form.deleting = false;
                form.template_name
                    .update(cx, |v, cx| v.set_value("", w, cx));
                self.error = None;
            }
            Err(e) => self.error = Some(format!("Cannot save templates. {e}")),
        }
        cx.notify();
    }

    pub(super) fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.wizard = None;
        self.error = None;
        window.set_window_title(&self.window_title());
        self.field.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(super) fn window_title(&self) -> String {
        self.project.as_ref().map_or_else(
            || "Lumen · Unsaved practice draft".into(),
            |p| {
                format!(
                    "{} · Lumen{}",
                    p.title,
                    if p.writable() { "" } else { " · Read only" }
                )
            },
        )
    }

    pub(super) fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.wizard else { return };
        let parent = form.parent.read(cx).value();
        let target = match parse_goal(&form.goal.read(cx).value()) {
            Ok(target) => target,
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                return;
            }
        };
        let result = Project::create(
            Path::new(parent.as_ref()),
            &form.name.read(cx).value(),
            form.kind,
            &form.outline.read(cx).value(),
            target,
        );
        self.load(result, window, cx);
    }

    pub(super) fn open_form(
        &mut self,
        action: SidebarAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.flush(cx) {
            return;
        }
        let Some(project) = &self.project else { return };
        let (placeholder, value) = match action {
            SidebarAction::Session => (
                "Words",
                self.session_goal.map(|n| n.to_string()).unwrap_or_default(),
            ),
            SidebarAction::Branch => ("Branch name", String::new()),
            SidebarAction::Replace(_) => ("Find", self.query.read(cx).value().to_string()),
            SidebarAction::RenameSheet => {
                ("Sheet title", project.drafts[self.current].title.clone())
            }
            SidebarAction::Split(_) => ("New sheet title", String::new()),
            SidebarAction::Headline => ("Headline", project.title.clone()),
            SidebarAction::Rename => {
                let d = &project.drafts[self.current];
                (
                    "Title",
                    if project.kind == Kind::Book {
                        d.chapter.clone()
                    } else {
                        d.title.clone()
                    },
                )
            }
            SidebarAction::Draft(Kind::Book) => ("Chapter title", String::new()),
            SidebarAction::Draft(Kind::BlogPost) => ("Section title", String::new()),
            SidebarAction::Draft(Kind::YoutubeScript) => ("Beat title", String::new()),
            SidebarAction::Goal(index) => {
                let goal = index.map_or(&project.goal, |i| &project.drafts[i].goal);
                (
                    "Words",
                    goal.words().map(|n| n.to_string()).unwrap_or_default(),
                )
            }
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(value)
        });
        input.update(cx, |v, cx| {
            v.focus(window, cx);
            v.select_all(window, cx);
        });
        let deadline = if let SidebarAction::Goal(index) = action {
            let goal = index.map_or(&project.goal, |i| &project.drafts[i].goal);
            Some(cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("YYYY-MM-DD")
                    .default_value(goal.deadline().unwrap_or_default())
            }))
        } else {
            None
        };
        let replacement = matches!(action, SidebarAction::Replace(_))
            .then(|| cx.new(|cx| InputState::new(window, cx).placeholder("Replace with")));
        if let Some(other) = &replacement {
            for field in [&input, other] {
                cx.subscribe(field, |this, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change)
                        && let Some(f) = &mut this.sidebar_form
                    {
                        f.confirmation = None;
                        f.error = None;
                        cx.notify()
                    }
                })
                .detach();
            }
        }
        self.focus = false;
        if window.viewport_size().width < px(RESEARCH_BREAKPOINT) {
            self.research = None;
        }
        self.sidebar_form = Some(SidebarForm {
            replacement,
            confirmation: None,
            deadline,
            action,
            input,
            error: None,
        });
        cx.notify();
    }

    pub(super) fn finish_form(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        if save && !self.flush(cx) {
            return;
        }
        if save && let (Some(form), Some(project)) = (&mut self.sidebar_form, &mut self.project) {
            let value = form.input.read(cx).value();
            let result = match form.action {
                SidebarAction::Session => parse_goal(&value).map(|n| self.session_goal = n),
                SidebarAction::Branch => project
                    .switch_branch(self.current, &value, true)
                    .map_err(|e| e.to_string()),
                SidebarAction::Replace(regex) => {
                    let replacement = form.replacement.as_ref().unwrap().read(cx).value();
                    let confirmed =
                        form.confirmation
                            .as_ref()
                            .is_some_and(|(q, r, original, _)| {
                                q == value.as_ref()
                                    && r == replacement.as_ref()
                                    && original.iter().eq(project.drafts.iter().map(|d| &d.text))
                            });
                    match project.replace_all(&value, &replacement, regex, confirmed) {
                        Ok((_, 0)) => Err("No drafts would change.".to_string()),
                        Ok((count, n)) if !confirmed => {
                            form.confirmation = Some((
                                value.to_string(),
                                replacement.to_string(),
                                project.drafts.iter().map(|d| d.text.clone()).collect(),
                                format!("{count} matches · {n} drafts. Includes Markdown markup."),
                            ));
                            form.error = None;
                            cx.notify();
                            return;
                        }
                        Err(e) if !confirmed => Err(e.to_string()),
                        result => {
                            self.positions.clear();
                            self.show_draft(self.current, true, window, cx);
                            self.error = result.err().map(|e| e.to_string());
                            return;
                        }
                    }
                }
                SidebarAction::Goal(index) => parse_goal(&value).and_then(|n| {
                    project
                        .update_goal(
                            index,
                            n,
                            Some(&form.deadline.as_ref().unwrap().read(cx).value()),
                        )
                        .map_err(|e| e.to_string())
                }),
                SidebarAction::Headline => project
                    .edit_draft(self.current, DraftEdit::Headline(&value))
                    .map(|_| window.set_window_title(&format!("{} · Lumen", project.title)))
                    .map_err(|e| e.to_string()),
                SidebarAction::RenameSheet => project
                    .edit_draft(self.current, DraftEdit::RenameSheet(&value))
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                SidebarAction::Split(offset) => {
                    let before = project.drafts.len();
                    match project.split_sheet(self.current, offset, &value) {
                        Err(e) if project.drafts.len() != before => {
                            self.show_draft(self.current, true, window, cx);
                            self.error = Some(e.to_string());
                            return;
                        }
                        Ok(index) => {
                            self.show_draft(index, true, window, cx);
                            return;
                        }
                        Err(e) => Err(e.to_string()),
                    }
                }
                SidebarAction::Rename => project
                    .edit_draft(self.current, DraftEdit::Rename(&value))
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                SidebarAction::Draft(_) => match project.add_draft(&value) {
                    Ok(index) => {
                        self.show_draft(index, true, window, cx);
                        self.draft_scroll.scroll_to_bottom();
                        return;
                    }
                    Err(e) => Err(e.to_string()),
                },
            };
            if let Err(e) = result {
                form.error = Some(e);
                cx.notify();
                return;
            }
        }
        self.sidebar_form = None;
        self.field.update(cx, |v, cx| v.focus(window, cx));
        cx.notify();
    }

    pub(super) fn load(
        &mut self,
        result: std::io::Result<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A folder picker opened earlier may finish while an export is pending.
        if self.preview.is_some() || self.history.is_some() {
            return;
        }
        match result {
            Ok(mut project) => {
                if !self.flush(cx) {
                    return;
                }
                if let Err(e) = history::attach(&mut project) {
                    self.error = Some(e.to_string());
                    cx.notify();
                    return;
                }
                self.session_words = 0;
                self.session_goal = None;
                self.positions.clear();
                self.current = 0;
                self.project = Some(project);
                self.research = None;
                self.draft_scroll = ScrollHandle::new();
                self.wizard = None;
                self.markup = false;
                self.focus = false;
                self.error = self.project.as_ref().and_then(history::backup_warning);
                window.set_window_title(&self.window_title());
                self.watch_project(window, cx);
                self.show_draft(0, true, window, cx);
            }
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    pub(super) fn pick_file(&mut self, image: bool, w: &mut Window, cx: &mut Context<Self>) {
        if !self.flush(cx) {
            return;
        }
        let Some(p) = &self.project else { return };
        let target = (p.id, p.drafts[self.current].id);
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                if image {
                    "Attach PNG or JPEG"
                } else {
                    "Import Markdown"
                }
                .into(),
            ),
        });
        cx.spawn_in(w, async move |this, cx| {
            let picked = choice.await;
            let _ = this.update_in(cx, |this, w, cx| {
                let path = match picked {
                    Ok(Ok(Some(paths))) => {
                        let Some(path) = paths.into_iter().next() else {
                            return;
                        };
                        path
                    }
                    Ok(Ok(None)) => return,
                    _ => {
                        this.error = Some("Could not open the file picker.".into());
                        cx.notify();
                        return;
                    }
                };
                if this.wizard.is_some()
                    || this.preview.is_some()
                    || this.history.is_some()
                    || !this.flush(cx)
                {
                    return;
                }
                let Some(p) = this
                    .project
                    .as_mut()
                    .filter(|p| (p.id, p.drafts[this.current].id) == target)
                else {
                    return;
                };
                let result = if image {
                    p.attach_image(this.current, &path).map(|_| None)
                } else if path
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| {
                        matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown")
                    })
                {
                    std::fs::read_to_string(&path)
                        .and_then(|text| {
                            p.import_draft(
                                path.file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("Imported"),
                                text.trim_start_matches('\u{feff}'),
                            )
                        })
                        .map(Some)
                } else {
                    Err(std::io::Error::other("Choose a .md or .markdown file."))
                };
                match result {
                    Ok(Some(i)) => {
                        this.show_draft(i, true, w, cx);
                        this.draft_scroll.scroll_to_bottom();
                    }
                    Ok(None) => this.error = None,
                    Err(e) => this.error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn choose_folder(
        &mut self,
        location: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.flush(cx) {
            return;
        }
        let choice = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(
                if location {
                    "Choose Location"
                } else {
                    "Open Project"
                }
                .into(),
            ),
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = choice.await;
            let _ = this.update_in(cx, |this, w, cx| match picked {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.first() {
                        this.folder_selected(path.to_owned(), location, w, cx);
                    }
                }
                Ok(Ok(None)) => {}
                _ => {
                    this.error = Some("Could not open the folder picker.".into());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn folder_selected(
        &mut self,
        path: PathBuf,
        location: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if location {
            if let Some(form) = &self.wizard {
                if let Some(value) = path.to_str() {
                    form.parent.update(cx, |input, cx| {
                        input.set_value(value.to_owned(), window, cx)
                    });
                    self.error = None;
                } else {
                    self.error = Some("Choose a folder with a Unicode path.".into());
                }
                cx.notify();
            }
        } else if self.flush(cx) {
            self.load(open_project(&path), window, cx);
        }
    }

    pub(super) fn edited(&mut self, cx: &mut Context<Self>) {
        self.refresh(cx);
        if self.field.read(cx).is_composing() || self.readonly() || self.project.is_none() {
            return;
        }
        self.dirty = true;
        self.save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(350))
                .await;
            let _ = this.update(cx, |view, cx| view.save_current(false, cx));
        }));
    }

    pub(super) fn flush(&mut self, cx: &mut Context<Self>) -> bool {
        self.save_task = None;
        if self.history.is_some() {
            return self.save_review(cx);
        }
        self.save_current(true, cx)
    }
    fn save_current(&mut self, checkpoint: bool, cx: &mut Context<Self>) -> bool {
        use lumen_core::history::SaveOutcome;
        if self.readonly() && !self.dirty {
            return true;
        }
        let Some(project) = self.project.as_mut().filter(|p| p.writable()) else {
            return true;
        };
        let field = self.field.read(cx);
        if field.is_composing() {
            return false;
        }
        let text = field.value();
        if !self.dirty && text.as_ref() == project.drafts[self.current].text {
            if checkpoint && let Err(e) = project.checkpoint(self.current, "Session") {
                self.error = Some(e.to_string());
                self.dirty = true;
                cx.notify();
                return false;
            }
            return true;
        }
        self.dirty = true;
        let before = project.drafts[self.current].words as i64;
        match project.save_draft(self.current, &text).and_then(|outcome| {
            if checkpoint && matches!(outcome, SaveOutcome::Saved) {
                project.checkpoint(self.current, "Session")?;
            }
            Ok(outcome)
        }) {
            Ok(SaveOutcome::Conflict) => {
                self.dirty = false;
                self.later = false;
                self.error = None;
                cx.notify();
                return false;
            }
            Ok(SaveOutcome::Recovered(path)) => {
                self.dirty = false;
                self.error = Some(format!(
                    "The draft changed on disk. Your version is in {}. Reopen the project to continue.",
                    path.display()
                ));
                cx.notify();
                return false;
            }
            Ok(SaveOutcome::Saved) => {
                self.dirty = false;
                self.error = None;
                let delta = project.drafts[self.current].words as i64 - before;
                self.session_words += delta;
                if delta != 0
                    && let Err(e) = project.record_words(delta)
                {
                    self.error = Some(format!("Draft saved. Writing history unavailable: {e}"))
                }
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
        !self.dirty
    }

    pub(super) fn results<'a>(&'a self, cx: &App) -> impl Iterator<Item = usize> + use<'a> {
        let query = self.query.read(cx).value().trim().to_lowercase();
        let pattern = self.sidebar_form.as_ref().and_then(|form| {
            let SidebarAction::Replace(regex) = form.action else {
                return None;
            };
            Some(lumen_core::prose::search_pattern(
                &form.input.read(cx).value(),
                regex,
            ))
        });
        let current = (pattern.is_some() || !query.is_empty()).then(|| self.field.read(cx).value());
        self.project
            .iter()
            .flat_map(|project| &project.drafts)
            .enumerate()
            .filter_map(move |(index, draft)| {
                let Some(current) = &current else {
                    return Some(index);
                };
                let body = if index == self.current {
                    current.as_ref()
                } else {
                    draft.text.as_str()
                };
                if let Some(pattern) = &pattern {
                    return pattern.as_ref().ok()?.is_match(body).then_some(index);
                }
                (draft.chapter.to_lowercase().contains(&query)
                    || draft.title.to_lowercase().contains(&query)
                    || body.to_lowercase().contains(&query))
                .then_some(index)
            })
    }

    pub(super) fn search_project(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.focus = false;
        cx.notify();
        self.query.update(cx, |q, cx| {
            q.focus(w, cx);
            q.select_all(w, cx);
        });
    }

    pub(super) fn keys(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if w.has_active_dialog(cx)
            || (self.menu_bar.is_some()
                && matches!(key.key.as_str(), "escape" | "enter" | "f7")
                && w.context_stack()
                    .iter()
                    .any(|c| c.contains("AppMenuBar") || c.contains("PopupMenu")))
        {
            return;
        }
        let cmd = key.modifiers.secondary(cx) && !key.modifiers.alt;
        let searching = self.query.read(cx).focus_handle(cx).is_focused(w);
        let editing_form = self.sidebar_form.as_ref().is_some_and(|g| {
            g.input.read(cx).focus_handle(cx).is_focused(w)
                || g.deadline
                    .as_ref()
                    .is_some_and(|d| d.read(cx).focus_handle(cx).is_focused(w))
        });
        match (cmd, key.key.as_str()) {
            (true, "q") => self.request_quit(cx),
            (false, "escape") if self.history.is_some() => self.close_history(w, cx),
            (false, "f7") if self.history.is_some() => {
                self.next_difference(key.modifiers.shift, w, cx)
            }
            _ if self.history.is_some() => return,
            (true, "h") if key.modifiers.shift => self.open_history(0, w, cx),
            (false, "escape") if self.preview.is_some() && !w.has_active_dialog(cx) => {
                self.close_preview(w, cx)
            }
            _ if self.preview.is_some() => return,
            (true, "o") => self.choose_folder(false, w, cx),
            (true, "n") => self.new_project(w, cx),
            (false, "escape") if self.wizard.is_some() => self.cancel(w, cx),
            (true, "enter") if self.wizard.is_some() => self.create(w, cx),
            _ if self.wizard.is_some() => return,
            (false, "escape") if self.sidebar_form.is_some() => self.finish_form(false, w, cx),
            (_, "enter") if editing_form => self.finish_form(true, w, cx),
            _ if editing_form => return,
            (true, "m") if key.modifiers.shift && !searching => {
                self.research_dialog(research::Edit::Comment(None), w, cx)
            }
            (_, "r")
                if key.modifiers.alt && key.modifiers.secondary(cx) && self.project.is_some() =>
            {
                self.toggle_research(w, cx)
            }
            (false, "escape") if self.research.is_some() && !self.focus && !searching => {
                self.toggle_research(w, cx)
            }
            (true, "f")
                if key.modifiers.shift && self.project.as_ref().is_some_and(Project::writable) =>
            {
                self.open_form(SidebarAction::Replace(false), w, cx);
            }
            (true, "p") if self.project.is_some() => self.search_project(w, cx),
            (false, "escape") if searching => {
                self.query.update(cx, |q, cx| q.set_value("", w, cx));
                self.field.update(cx, |input, cx| input.focus(w, cx));
            }
            (true, "s") => {
                self.flush(cx);
            }
            (true, "f") if key.modifiers.shift => self.toggle_focus(w, cx),
            (true, "b") if self.field.read(cx).focus_handle(cx).is_focused(w) => {
                self.apply_format(Format::Bold, w, cx)
            }
            (true, "i") if self.field.read(cx).focus_handle(cx).is_focused(w) => {
                self.apply_format(Format::Italic, w, cx)
            }
            _ => return,
        }
        cx.stop_propagation();
        w.prevent_default();
    }
}
