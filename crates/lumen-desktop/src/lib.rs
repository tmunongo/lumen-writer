extern crate gpui_kit as gpui;

use gpui::{
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{InlineToken, InputContent, InputEvent, TextDecoration, Textarea, TextareaState},
    },
    prelude::*,
    *,
};
use lumen_core::{
    Comment, Project,
    prose::{Style, spans},
};

pub const SAMPLE: &str = include_str!(
    "../../../fixtures/Book/Sheets/Chapter One - ACE146D3-C400-4825-A45B-E1AF20F473FA.md"
);

pub struct Editor {
    project: Option<Project>,
    current: usize,
    comments: Vec<Comment>,
    field: Entity<TextareaState>,
    markup: bool,
    focus: bool,
    words: usize,
}

impl Editor {
    pub fn new(
        mut project: Option<Project>,
        sample: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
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
                .soft_wrap(true)
                .default_value(text.to_owned())
        });
        cx.subscribe(&field, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.refresh(cx);
            }
        })
        .detach();
        let mut view = Self {
            project,
            current: 0,
            comments,
            field,
            markup: false,
            focus: false,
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
        let Some(draft) = self.project.as_ref().and_then(|p| p.drafts.get(index)) else {
            return;
        };
        self.current = index;
        self.field.update(cx, |input, cx| {
            input.set_value(draft.text.clone(), window, cx);
            input.focus(window, cx)
        });
        self.refresh(cx);
    }

    fn emphasis(&mut self, marker: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.field.read(cx);
        if self.project.is_some() || field.is_composing() {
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
        self.refresh(cx);
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let readonly = self.project.is_some();
        let muted = cx.theme().muted_foreground;
        let title = self
            .project
            .as_ref()
            .map_or("The Working Coast", |p| p.title.as_str())
            .to_owned();
        let focus = Button::new("focus")
            .small()
            .ghost()
            .label(if self.focus { "Exit Focus" } else { "Focus" })
            .on_click(cx.listener(|this, _, window, cx| this.toggle_focus(window, cx)));
        let header = div()
            .flex()
            .items_center()
            .h(px(58.))
            .px_5()
            .gap_2()
            .when(!self.focus, |bar| {
                bar.child(
                    div()
                        .flex_1()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .when(!readonly, |bar| {
                    bar.child(
                        Button::new("bold")
                            .ghost()
                            .small()
                            .label("Bold")
                            .on_click(cx.listener(|this, _, w, cx| this.emphasis("**", w, cx))),
                    )
                    .child(
                        Button::new("italic")
                            .ghost()
                            .small()
                            .label("Italic")
                            .on_click(cx.listener(|this, _, w, cx| this.emphasis("_", w, cx))),
                    )
                })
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
            })
            .justify_end()
            .child(focus);
        let field = Textarea::new(&self.field)
            .appearance(false)
            .bordered(false)
            .readonly(readonly)
            .aria_label("Manuscript text")
            .w_full()
            .h(relative(1.))
            .text_size(px(18.))
            .line_height(px(30.))
            .token(|ctx, _, cx| {
                let mut element = div().h(ctx.line_height());
                if ctx.token().id().as_ref() == "source" {
                    element = element
                        .text_sm()
                        .text_color(cx.theme().link)
                        .child(ctx.token().label().clone());
                } else {
                    element = element.w(px(0.));
                }
                element
            });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                let key = &event.keystroke;
                if key.modifiers.secondary(cx) && !key.modifiers.alt {
                    match (key.key.as_str(), key.modifiers.shift) {
                        ("b", false) => this.emphasis("**", w, cx),
                        ("i", false) => this.emphasis("_", w, cx),
                        ("f", true) => this.toggle_focus(w, cx),
                        ("q", false) => cx.quit(),
                        _ => return,
                    }
                    cx.stop_propagation();
                }
            }))
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .justify_center()
                    .px_8()
                    .pt_6()
                    .child(div().max_w(px(680.)).size_full().child(field)),
            )
            .when(!self.focus, |view| {
                view.child(
                    div()
                        .flex()
                        .h(px(56.))
                        .px_5()
                        .gap_3()
                        .items_center()
                        .text_sm()
                        .text_color(muted)
                        .child(format!("{} words", self.words))
                        .child(div().flex_1())
                        .when_some(self.project.as_ref(), |bar, p| {
                            let draft = &p.drafts[self.current];
                            bar.child("Read only")
                                .child(
                                    Button::new("prev")
                                        .small()
                                        .ghost()
                                        .label("Previous")
                                        .disabled(self.current == 0)
                                        .on_click(cx.listener(|this, _, w, cx| {
                                            this.navigate(this.current.saturating_sub(1), w, cx)
                                        })),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .child(format!("{} · {}", draft.chapter, draft.title)),
                                )
                                .child(
                                    Button::new("next")
                                        .small()
                                        .ghost()
                                        .label("Next")
                                        .disabled(self.current + 1 == p.drafts.len())
                                        .on_click(cx.listener(|this, _, w, cx| {
                                            this.navigate(this.current + 1, w, cx)
                                        })),
                                )
                        })
                        .when(!readonly, |bar| {
                            bar.child("Practice draft · Changes are not saved")
                        }),
                )
            })
    }
}

#[cfg(test)]
mod tests;
