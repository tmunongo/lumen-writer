extern crate gpui_kit as gpui;

mod history;
pub use history::open_project;
mod layout;
pub mod menus;
mod preview;
mod research;
mod workspace;
use gpui::{
    component::{
        ActiveTheme, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        input::{
            InlineToken, InputContent, InputEvent, InputState, TextDecoration, Textarea,
            TextareaState,
        },
    },
    prelude::*,
    *,
};
use lumen_core::{
    Comment, DraftEdit, Kind, Project,
    format::Format,
    prose::{Style, spans},
};

actions!(
    lumen,
    [Quit, VersionHistory, HighlightPassage, CommentPassage]
);

#[cfg(not(test))]
fn app_data() -> std::io::Result<std::path::PathBuf> {
    Ok(dirs::data_local_dir()
        .ok_or_else(|| std::io::Error::other("No local application data directory."))?
        .join("Lumen"))
}

#[cfg(test)]
fn app_data() -> std::io::Result<std::path::PathBuf> {
    thread_local! {static TEMP:tempfile::TempDir=tempfile::tempdir().unwrap();}
    Ok(TEMP.with(|d| d.path().to_owned()))
}

const RESEARCH_BREAKPOINT: f32 = 1050.;

pub const SAMPLE: &str = include_str!(
    "../../../fixtures/Book/Sheets/Chapter One - ACE146D3-C400-4825-A45B-E1AF20F473FA.md"
);

struct DraftPosition {
    selections: Vec<(std::ops::Range<usize>, bool)>,
    scroll: Point<Pixels>,
}

impl DraftPosition {
    fn capture(field: &TextareaState) -> Self {
        Self {
            selections: field.selections(),
            scroll: field.scroll_offset(),
        }
    }

    fn restore(self, field: &mut TextareaState, cx: &mut Context<TextareaState>) {
        field.set_selections(self.selections, cx);
        field.set_scroll_offset(self.scroll, cx);
    }
}

pub struct Editor {
    menu_bar: Option<Entity<gpui::component::menu::AppMenuBar>>,
    positions: std::collections::HashMap<u128, DraftPosition>,
    before_citation: Option<DraftPosition>,
    cited_source: Option<usize>,
    material: Option<NativeView>,
    project: Option<Project>,
    current: usize,
    comments: Vec<Comment>,
    field: Entity<TextareaState>,
    caret_shift: Pixels,
    typewriter: bool,
    session_words: i64,
    session_goal: Option<i64>,
    markup: bool,
    preview: Option<preview::Preview>,
    focus: bool,
    research: Option<research::Panel>,
    words: usize,
    wizard: Option<workspace::Wizard>,
    draft_scroll: ScrollHandle,
    sidebar_form: Option<workspace::SidebarForm>,
    query: Entity<InputState>,
    error: Option<String>,
    save_task: Option<Task<()>>,
    dirty: bool,
    history: Option<history::Page>,
    watch: Option<Task<()>>,
    later: bool,
}

impl Editor {
    pub fn new(
        mut project: Option<Project>,
        sample: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        layout::configure_theme(window, cx);
        cx.observe_window_appearance(window, |_, w, cx| {
            layout::configure_theme(w, cx);
            cx.notify();
        })
        .detach();
        let history_error = project
            .as_mut()
            .and_then(|p| history::attach(p).err())
            .map(|e| e.to_string())
            .or_else(|| project.as_ref().and_then(history::backup_warning));
        let comments = match &project {
            None if sample == SAMPLE => {
                serde_json::from_str(include_str!("../../../fixtures/Book/Revision Notes.json"))
                    .expect("valid sample comments")
            }
            _ => Vec::new(),
        };
        let text = project
            .as_ref()
            .map_or(sample, |p| p.drafts[0].text.as_str());
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Start writing…")
                .soft_wrap(true)
                .default_value(text.to_owned())
        });
        let mut selection = 0..0;
        cx.observe(&field, move |_, field, cx| {
            let current = field.read(cx).selected_range();
            if selection != current && (!current.is_empty() || !selection.is_empty()) {
                cx.notify();
            }
            selection = current;
        })
        .detach();
        cx.subscribe(&field, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.edited(cx);
            }
        })
        .detach();
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search project"));
        cx.subscribe_in(&query, window, |this, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::Focus | InputEvent::Change)
                && w.viewport_size().width < px(RESEARCH_BREAKPOINT)
            {
                this.research = None;
            }
            if matches!(event, InputEvent::PressEnter { .. }) {
                let first = this.results(cx).next();
                if let Some(index) = first {
                    this.navigate(index, w, cx);
                }
            }
            cx.notify();
        })
        .detach();
        let handle = cx.weak_entity();
        window.on_window_should_close(cx, move |w, cx| {
            if w.has_active_dialog(cx) {
                return false;
            }
            handle.update(cx, |this, cx| this.flush(cx)).unwrap_or(true)
        });
        cx.observe_window_activation(window, |this, w, cx| {
            if !w.is_window_active() {
                this.flush(cx);
            } else {
                this.check_changes(w, cx);
            }
        })
        .detach();
        let editor = cx.weak_entity();
        App::on_action(cx, move |_: &Quit, cx| {
            let _ = editor.update(cx, Self::request_quit);
        });
        // Best effort for termination requests that bypass the application menu.
        cx.on_app_quit(|this, cx| {
            this.flush(cx);
            async {}
        })
        .detach();
        let mut view = Self {
            menu_bar: (!cx.platform_info().is_mac())
                .then(|| gpui::component::menu::AppMenuBar::new(cx)),
            positions: Default::default(),
            before_citation: None,
            cited_source: None,
            #[cfg(target_os = "macos")]
            material: layout::window_material(window, cx),
            #[cfg(not(target_os = "macos"))]
            material: None,
            wizard: None,
            draft_scroll: ScrollHandle::new(),
            sidebar_form: None,
            query,
            error: history_error,
            history: None,
            later: false,
            watch: None,
            save_task: None,
            dirty: false,
            project,
            current: 0,
            comments,
            field,
            caret_shift: px(0.),
            typewriter: false,
            session_words: 0,
            session_goal: None,
            markup: false,
            preview: None,
            focus: false,
            research: None,
            words: 0,
        };
        view.watch_project(window, cx);
        view.refresh(cx);
        view.field.update(cx, |input, cx| input.focus(window, cx));
        view
    }

    fn request_quit(&mut self, cx: &mut Context<Self>) {
        if self.flush(cx) {
            cx.quit();
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let input = self.field.read(cx);
        if input.is_composing() {
            return;
        }
        let text = input.value();
        let selection = input.selected_range();
        self.words = text.split_whitespace().count();
        let mut content = InputContent::new(text.clone());
        let mut styles = Vec::new();
        if !self.markup {
            for (range, style) in spans(&text) {
                let mut highlight = HighlightStyle::default();
                match style {
                    Style::Bold => highlight.font_weight = Some(FontWeight::BOLD),
                    Style::Italic => highlight.font_style = Some(FontStyle::Italic),
                    Style::Source(_) | Style::Syntax | Style::Bullet | Style::Quote => {
                        // Keep punctuation visible if hiding it would split the selection.
                        if [selection.start, selection.end]
                            .iter()
                            .any(|&i| range.start < i && i < range.end)
                        {
                            continue;
                        }
                        let raw = text[range.clone()].to_owned();
                        let token = match style {
                            Style::Source(number) => {
                                InlineToken::new("source", raw).with_label(format!("[{number}]"))
                            }
                            Style::Bullet => InlineToken::new("block", raw).with_label("•"),
                            Style::Quote => InlineToken::new("block", raw).with_label("│"),
                            _ => InlineToken::new("syntax", raw),
                        };
                        match content.with_token(range, token) {
                            Ok(next) => content = next,
                            Err(_) => {
                                content = InputContent::new(text.clone());
                                break;
                            }
                        }
                        continue;
                    }
                }
                styles.push(TextDecoration::new(range, highlight));
            }
        }
        for note in self
            .project
            .as_ref()
            .map_or(&self.comments, |p| &p.comments)
        {
            let anchor = &note.anchor;
            if self
                .project
                .as_ref()
                .is_some_and(|p| anchor.sheet_id != p.drafts[self.current].id)
            {
                continue;
            }
            if let Some(range) = anchor.locate(&text) {
                styles.push(TextDecoration::new(
                    range,
                    HighlightStyle {
                        background_color: Some(
                            rgba(if note.highlighted {
                                0xffce3070
                            } else {
                                0xe5a22350
                            })
                            .into(),
                        ),
                        underline: (!note.comment.is_empty()).then_some(UnderlineStyle {
                            thickness: px(2.),
                            color: Some(rgb(0xd68a0b).into()),
                            wavy: false,
                        }),
                        ..Default::default()
                    },
                ));
            }
        }
        self.field.update(cx, |input, cx| {
            if input.set_tokens(content, cx).is_err() {
                return;
            }
            input.set_decorations(styles, cx);
        });
        cx.notify();
    }

    fn toggle_markup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.field.read(cx).is_composing() {
            return;
        }
        self.markup = !self.markup;
        self.refresh(cx);
        self.field.update(cx, |input, cx| input.focus(window, cx));
    }

    fn toggle_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus = !self.focus;
        self.field.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    fn navigate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.flush(cx) {
            return;
        }
        self.check_changes(window, cx);
        self.show_draft(index, index != self.current, window, cx);
    }

    fn show_draft(
        &mut self,
        index: usize,
        reset: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let replacement_match = self
            .sidebar_form
            .as_ref()
            .and_then(|form| form.find_range(cx, &self.project.as_ref()?.drafts.get(index)?.text));
        self.sidebar_form = None;
        let query = self.query.read(cx).value();
        self.query.update(cx, |q, cx| q.set_value("", window, cx));
        let Some(project) = &self.project else { return };
        let Some(draft) = project.drafts.get(index) else {
            return;
        };
        if self.current != index {
            self.positions.insert(
                project.drafts[self.current].id.as_u128(),
                DraftPosition::capture(self.field.read(cx)),
            );
        }
        self.cited_source = None;
        self.current = index;
        self.later = false;
        self.field.update(cx, |input, cx| {
            if reset {
                input.set_value(draft.text.clone(), window, cx);
            }
            if let Some(range) =
                replacement_match.or_else(|| lumen_core::prose::find(&draft.text, query.trim()))
            {
                input.set_selected_range(range, cx);
            } else if reset && let Some(position) = self.positions.remove(&draft.id.as_u128()) {
                position.restore(input, cx);
            }
            input.focus(window, cx)
        });
        self.refresh(cx);
    }

    fn apply_format(&mut self, format: Format, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.field.read(cx);
        if self.readonly() || field.is_composing() {
            return;
        }
        let Some(edit) = format.edit(&field.value(), field.selected_range()) else {
            self.field.update(cx, |field, cx| field.focus(window, cx));
            return;
        };
        self.apply_edit(edit, window, cx);
    }

    fn continue_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let field = self.field.read(cx);
        let selection = field.selected_range();
        if !selection.is_empty()
            || field.is_composing()
            || !field.focus_handle(cx).is_focused(window)
            || self.readonly()
        {
            return false;
        }
        let Some(edit) = lumen_core::format::bullet_return(&field.value(), selection.start) else {
            return false;
        };
        self.apply_edit(edit, window, cx);
        true
    }

    fn apply_edit(
        &mut self,
        edit: lumen_core::format::Edit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.field.update(cx, |field, cx| {
            field.set_selected_range(edit.range, cx);
            field.replace(edit.replacement, window, cx);
            field.set_selected_range(edit.selection, cx);
            field.focus(window, cx);
        });
        self.edited(cx);
    }
}

#[cfg(test)]
mod tests;
