extern crate gpui_kit as gpui;

mod layout;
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
    Comment, Kind, Project,
    prose::{Style, spans},
};

const RESEARCH_BREAKPOINT: f32 = 1050.;

pub const SAMPLE: &str = include_str!(
    "../../../fixtures/Book/Sheets/Chapter One - ACE146D3-C400-4825-A45B-E1AF20F473FA.md"
);

pub struct Editor {
    material: Option<NativeView>,
    project: Option<Project>,
    current: usize,
    comments: Vec<Comment>,
    field: Entity<TextareaState>,
    markup: bool,
    focus: bool,
    research: bool,
    words: usize,
    wizard: Option<workspace::Wizard>,
    draft_scroll: ScrollHandle,
    sidebar_form: Option<workspace::SidebarForm>,
    query: Entity<InputState>,
    error: Option<String>,
    save_task: Option<Task<()>>,
    dirty: bool,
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
        let comments = match &mut project {
            Some(p) => std::mem::take(&mut p.comments),
            None if sample == SAMPLE => {
                serde_json::from_str(include_str!("../../../fixtures/Book/Revision Notes.json"))
                    .expect("valid sample comments")
            }
            None => Vec::new(),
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
                this.research = false;
            }
            if matches!(event, InputEvent::PressEnter { .. })
                && let Some(index) = this.results(cx).first()
            {
                this.navigate(*index, w, cx);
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
            }
        })
        .detach();
        cx.on_app_quit(|this, cx| {
            this.flush(cx);
            async {}
        })
        .detach();
        let mut view = Self {
            #[cfg(target_os = "macos")]
            material: layout::window_material(window, cx),
            #[cfg(not(target_os = "macos"))]
            material: None,
            wizard: None,
            draft_scroll: ScrollHandle::new(),
            sidebar_form: None,
            query,
            error: None,
            save_task: None,
            dirty: false,
            project,
            current: 0,
            comments,
            field,
            markup: false,
            focus: false,
            research: false,
            words: 0,
        };
        view.refresh(cx);
        view.field.update(cx, |input, cx| input.focus(window, cx));
        view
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
                    Style::Source(_) | Style::Syntax => {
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
            for note in &self.comments {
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
                            background_color: Some(rgba(0xe5a22350).into()),
                            underline: Some(UnderlineStyle {
                                thickness: px(2.),
                                color: Some(rgb(0xd68a0b).into()),
                                wavy: false,
                            }),
                            ..Default::default()
                        },
                    ));
                }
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
        self.show_draft(index, index != self.current, window, cx);
    }

    fn show_draft(
        &mut self,
        index: usize,
        reset: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sidebar_form = None;
        let query = self.query.read(cx).value();
        self.query.update(cx, |q, cx| q.set_value("", window, cx));
        let Some(draft) = self.project.as_ref().and_then(|p| p.drafts.get(index)) else {
            return;
        };
        self.current = index;
        self.field.update(cx, |input, cx| {
            if reset {
                input.set_value(draft.text.clone(), window, cx);
            }
            if let Some(range) = lumen_core::prose::find(&draft.text, query.trim()) {
                input.set_selected_range(range, cx);
            }
            input.focus(window, cx)
        });
        self.refresh(cx);
    }

    fn emphasis(&mut self, marker: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.field.read(cx);
        if self.project.as_ref().is_some_and(|p| !p.writable()) || field.is_composing() {
            return;
        }
        let range = field.selected_range();
        let text = field.value();
        let body = &text[range.clone()];
        if body.trim().is_empty() || body.contains(['\r', '\n']) {
            return;
        }
        let remove = text[..range.start].ends_with(marker) && text[range.end..].starts_with(marker);
        self.field.update(cx, |field, cx| {
            let start = if remove {
                let start = range.start - marker.len();
                field.set_selected_range(start..range.end + marker.len(), cx);
                field.replace(body.to_owned(), window, cx);
                start
            } else {
                field.replace(format!("{marker}{body}{marker}"), window, cx);
                range.start + marker.len()
            };
            field.set_selected_range(start..start + body.len(), cx);
            field.focus(window, cx)
        });
        self.edited(cx);
    }
}

#[cfg(test)]
mod tests;
