use super::*;
use gpui::component::input;
use workspace::SidebarAction;

actions!(
    lumen,
    [
        About,
        Hide,
        HideOthers,
        ShowAll,
        NewProject,
        OpenProject,
        Save,
        ImportMarkdown,
        PreviewExport,
        BackToWriting,
        CloseWindow,
        SearchProject,
        FindReplace,
        Bold,
        Italic,
        Body,
        Heading,
        Subheading,
        Quote,
        Bullet,
        ToggleFocus,
        ToggleMarkup,
        Typewriter,
        Research,
        FullScreen,
        AddDraft,
        RenameDraft,
        SessionGoal,
        Minimize,
        Zoom,
        Help
    ]
);

pub fn init(cx: &mut App) {
    if cx.platform_info().is_mac() {
        cx.on_action(|_: &Hide, cx| cx.hide());
        cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
        cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
        cx.bind_keys([
            KeyBinding::new("cmd-h", Hide, None),
            KeyBinding::new("cmd-alt-h", HideOthers, None),
            KeyBinding::new("cmd-m", Minimize, None),
            KeyBinding::new("ctrl-cmd-f", FullScreen, None),
        ]);
    } else {
        cx.bind_keys([KeyBinding::new("f11", FullScreen, None)]);
    }

    fn shortcut(keys: &str, action: impl Action, cx: &App) -> KeyBinding {
        KeyBinding::load(keys, Box::new(action), None, false, None, cx).unwrap()
    }
    cx.bind_keys([
        shortcut("secondary-q", Quit, cx),
        shortcut("secondary-n", NewProject, cx),
        shortcut("secondary-o", OpenProject, cx),
        shortcut("secondary-s", Save, cx),
        shortcut("secondary-w", CloseWindow, cx),
        shortcut("secondary-p", SearchProject, cx),
        shortcut("secondary-shift-f", FindReplace, cx),
        shortcut("secondary-b", Bold, cx),
        shortcut("secondary-i", Italic, cx),
        shortcut("secondary-alt-r", Research, cx),
        shortcut("secondary-shift-h", VersionHistory, cx),
    ]);

    let mut app = vec![
        MenuItem::action("About Lumen", About),
        MenuItem::separator(),
    ];
    if cx.platform_info().is_mac() {
        app.extend([
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Lumen", Hide),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            MenuItem::separator(),
        ]);
    }
    app.push(MenuItem::action("Quit Lumen", Quit));
    let menus = [
        Menu::new("Lumen").items(app),
        Menu::new("File").items([
            MenuItem::action("New Project…", NewProject),
            MenuItem::action("Open Project…", OpenProject),
            MenuItem::separator(),
            MenuItem::action("Save", Save),
            MenuItem::action("Import Markdown…", ImportMarkdown),
            MenuItem::action("Preview and Export…", PreviewExport),
            MenuItem::separator(),
            MenuItem::action("Close Window", CloseWindow),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", input::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", input::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", input::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", input::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", input::Paste, OsAction::Paste),
            MenuItem::os_action("Select All", input::SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            MenuItem::action("Search Project", SearchProject),
            MenuItem::action("Find and Replace…", FindReplace),
        ]),
        Menu::new("Format").items([
            MenuItem::action("Bold", Bold),
            MenuItem::action("Italic", Italic),
            MenuItem::separator(),
            MenuItem::action("Body", Body),
            MenuItem::action("Heading", Heading),
            MenuItem::action("Subheading", Subheading),
            MenuItem::action("Block Quotation", Quote),
            MenuItem::action("Bulleted List", Bullet),
        ]),
        Menu::new("View").items([
            MenuItem::action("Back to Writing", BackToWriting),
            MenuItem::action("Toggle Focus Mode", ToggleFocus),
            MenuItem::action("Toggle Typewriter Mode", Typewriter),
            MenuItem::action("Toggle Markdown", ToggleMarkup),
            MenuItem::action("Toggle Research", Research),
            MenuItem::separator(),
            MenuItem::action("Toggle Full Screen", FullScreen),
        ]),
        Menu::new("Manuscript").items([
            MenuItem::action("Add Draft…", AddDraft),
            MenuItem::action("Rename Draft…", RenameDraft),
            MenuItem::action("Session Goal…", SessionGoal),
            MenuItem::separator(),
            MenuItem::action("Version History", VersionHistory),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", Minimize),
            MenuItem::action("Zoom", Zoom),
        ]),
        Menu::new("Help").items([MenuItem::action("Lumen Help", Help)]),
    ];
    if cx.platform_info().is_mac() {
        cx.set_menus(menus);
    } else {
        gpui::component::GlobalState::global_mut(cx)
            .set_app_menus(menus.into_iter().map(Menu::owned).collect());
    }
}

impl Editor {
    pub(super) fn menu_actions(&self, view: Div, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let view = view
            .on_action(|_: &Minimize, w, _| w.minimize_window())
            .on_action(|_: &Zoom, w, _| w.zoom_window())
            .on_action(|_: &FullScreen, w, _| w.toggle_fullscreen())
            .on_action(|_: &About, w, cx| {
                drop(w.prompt(
                    PromptLevel::Info,
                    "Lumen",
                    Some(concat!("Version ", env!("CARGO_PKG_VERSION"))),
                    &["OK"],
                    cx,
                ));
            })
            .on_action(|_: &Help, w, cx| {
                let help = "Choose File → New Project to start a book, post or script. \
                    Project drafts save automatically as you write.\n\n\
                    Select text to apply bold or italic. Use Manuscript → Version History \
                    to compare drafts, or File → Preview and Export to share your work.";
                drop(w.prompt(PromptLevel::Info, "Lumen Help", Some(help), &["OK"], cx));
            })
            .on_action(cx.listener(|this, _: &CloseWindow, w, cx| {
                if !w.has_active_dialog(cx) && this.flush(cx) {
                    w.remove_window();
                }
            }));
        if w.has_active_dialog(cx) {
            return view;
        }
        if self.history.is_some() {
            return view.on_action(
                cx.listener(|this, _: &BackToWriting, w, cx| this.close_history(w, cx)),
            );
        }
        if self.preview.is_some() {
            return view.on_action(
                cx.listener(|this, _: &BackToWriting, w, cx| this.close_preview(w, cx)),
            );
        }
        let view = view.on_action(
            cx.listener(|this, _: &OpenProject, w, cx| this.choose_folder(false, w, cx)),
        );
        if self.wizard.is_some() {
            return view;
        }
        let view = view
            .on_action(cx.listener(|this, _: &NewProject, w, cx| this.new_project(w, cx)))
            .on_action(
                cx.listener(|this, _: &PreviewExport, w, cx| this.open_preview(false, w, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleFocus, w, cx| this.toggle_focus(w, cx)))
            .on_action(cx.listener(|this, _: &Typewriter, w, cx| this.toggle_typewriter(w, cx)))
            .on_action(cx.listener(|this, _: &ToggleMarkup, w, cx| this.toggle_markup(w, cx)));
        let Some(project) = &self.project else {
            return view;
        };
        let view = view
            .on_action(cx.listener(|this, _: &SearchProject, w, cx| this.search_project(w, cx)))
            .on_action(cx.listener(|this, _: &Research, w, cx| this.toggle_research(w, cx)));
        if !project.writable() {
            return view;
        }
        let kind = project.kind;
        view.when(!self.readonly(), |view| {
            view.on_action(cx.listener(|this, _: &Save, _, cx| {
                this.flush(cx);
            }))
        })
        .when(self.sidebar_form.is_none(), |view| {
            view.on_action(
                cx.listener(|this, _: &ImportMarkdown, w, cx| this.pick_file(false, w, cx)),
            )
            .on_action(cx.listener(move |this, _: &AddDraft, w, cx| {
                this.open_form(SidebarAction::Draft(kind), w, cx)
            }))
            .on_action(cx.listener(|this, _: &RenameDraft, w, cx| {
                this.open_form(SidebarAction::Rename, w, cx)
            }))
            .on_action(cx.listener(|this, _: &SessionGoal, w, cx| {
                this.open_form(SidebarAction::Session, w, cx)
            }))
            .on_action(cx.listener(|this, _: &FindReplace, w, cx| {
                this.open_form(SidebarAction::Replace(false), w, cx)
            }))
        })
    }

    pub(super) fn format_actions(&self, view: Div, cx: &mut Context<Self>) -> Div {
        let field = self.field.read(cx);
        view.when(!self.readonly() && !field.is_composing(), |view| {
            view.when(!field.selected_value().trim().is_empty(), |view| {
                view.on_action(
                    cx.listener(|this, _: &Bold, w, cx| this.apply_format(Format::Bold, w, cx)),
                )
                .on_action(
                    cx.listener(|this, _: &Italic, w, cx| this.apply_format(Format::Italic, w, cx)),
                )
            })
            .on_action(cx.listener(|this, _: &Body, w, cx| this.apply_format(Format::Body, w, cx)))
            .on_action(
                cx.listener(|this, _: &Heading, w, cx| this.apply_format(Format::Heading, w, cx)),
            )
            .on_action(cx.listener(|this, _: &Subheading, w, cx| {
                this.apply_format(Format::Subheading, w, cx)
            }))
            .on_action(
                cx.listener(|this, _: &Quote, w, cx| this.apply_format(Format::Quote, w, cx)),
            )
            .on_action(
                cx.listener(|this, _: &Bullet, w, cx| this.apply_format(Format::Bullet, w, cx)),
            )
        })
    }
}
