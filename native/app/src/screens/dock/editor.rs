//! Context menus for the launcher, pinned shortcuts and category separators.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Menu {
    Settings,
    App(DockApp),
    Separator(usize),
    CreateSeparator,
}

pub(super) const CONTEXT_WIDTH: f32 = 284.;

#[derive(Clone, Copy)]
pub(super) struct MenuAnchor {
    pub(super) position: Point<Pixels>,
    pub(super) corner: Corner,
    pub(super) from_launcher: bool,
}

impl Shell {
    pub(super) fn dock_context_anchor(
        &self,
        source: Bounds<Pixels>,
        from_launcher: bool,
        window: &Window,
    ) -> MenuAnchor {
        let dock = self.dock.bounds.get();
        let gap = px(8.);
        let top = source.top().max(px(crate::screens::titlebar::HEIGHT) + gap);
        let (position, corner) = if from_launcher {
            if source.right() + gap + px(CONTEXT_WIDTH) + gap <= window.viewport_size().width {
                (point(source.right() + gap, top), Corner::TopLeft)
            } else {
                (point(source.left() - gap, top), Corner::TopRight)
            }
        } else {
            match self.dock_position() {
                Position::Left => (point(dock.right() + gap, top), Corner::TopLeft),
                Position::Right => (point(dock.left() - gap, top), Corner::TopRight),
                Position::Bottom => (point(source.left(), dock.top() - gap), Corner::BottomLeft),
            }
        };
        MenuAnchor {
            position,
            corner,
            from_launcher,
        }
    }

    pub(super) fn open_dock_settings(&mut self, cx: &mut Context<Self>) {
        if self.can_customize_dock() {
            self.dock.menu = Some(Menu::Settings);
            self.dock.menu_anchor = None;
            self.hints.close();
        } else {
            self.message = Some(self.dock_text(
                "Personalização da dock disponível para membros nível 2 do YouTube.",
                "Dock customization is available to level 2 YouTube members.",
            ));
        }
        cx.notify();
    }

    pub(crate) fn open_dock_separator(
        &mut self,
        index: usize,
        source: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_customize_dock() {
            return;
        }
        let Some(entry) = self.preferences.dock.entries.get(index) else {
            return;
        };
        let name = self.dock_group_name(entry);
        self.edit_separator(Menu::Separator(index), name, window, cx);
        self.dock.menu_anchor = Some(self.dock_context_anchor(source, false, window));
    }

    pub(super) fn edit_separator(
        &mut self,
        menu: Menu,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_customize_dock() {
            return;
        }
        let placeholder =
            self.dock_text("Nome da categoria (opcional)", "Category name (optional)");
        let input = cx.new(|cx| {
            let mut input = TextInput::new(placeholder, cx);
            input.compact_chrome = true;
            input.set_content(name, cx);
            input
        });
        window.focus(&input.focus_handle(cx));
        self.dock.rename = Some((
            match menu {
                Menu::Separator(i) => i,
                _ => self.preferences.dock.entries.len(),
            },
            input,
        ));
        self.dock.menu = Some(menu);
        self.dock.menu_anchor = None;
        self.hints.close();
        cx.notify();
    }

    fn save_separator(&mut self, cx: &mut Context<Self>) {
        let Some((index, input)) = self.dock.rename.take() else {
            return;
        };
        let name = input.read(cx).content.to_string();
        self.update_dock(cx, |dock| {
            if index == dock.entries.len() {
                dock.entries.push(Entry::Separator(name));
            } else if let Some(entry) = dock.entries.get_mut(index)
                && !matches!(entry, Entry::App(_))
            {
                *entry = Entry::Separator(name);
            }
        });
        self.close_dock_menu();
        cx.notify();
    }

    pub(super) fn dock_menu(&self, menu: Menu, cx: &mut Context<Self>) -> AnyElement {
        let colors = palette(cx);
        let mut body = div().flex().flex_col().gap(px(7.));
        let title = match menu {
            Menu::Settings => return self.dock_settings_panel(cx),
            Menu::App(app) => {
                let pinned = self.preferences.dock.contains(app);
                let label = if pinned {
                    self.dock_text("Remover da dock", "Unpin from dock")
                } else {
                    self.dock_text("Fixar na dock", "Pin to dock")
                };
                body = body.child(
                    context_action(cx, "dock-toggle-pin", false)
                        .child(label)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.update_dock(cx, |dock| {
                                if pinned {
                                    dock.entries.retain(|entry| *entry != Entry::App(app));
                                } else {
                                    dock.place(app, dock.entries.len());
                                }
                            });
                            s.close_dock_menu();
                            cx.notify();
                        })),
                );
                self.dock_app_info(app).name
            }
            Menu::Separator(_) | Menu::CreateSeparator => {
                if let Some((_, input)) = self.dock.rename.as_ref() {
                    body = body
                        .child(
                            div()
                                .px(px(9.))
                                .py(px(7.))
                                .rounded(px(9.))
                                .border_1()
                                .border_color(glass::tile_border(colors))
                                .bg(glass::tile_fill(colors, 0.20))
                                .child(input.clone()),
                        )
                        .child(
                            context_action(cx, "dock-save-separator", true)
                                .child(
                                    crate::widgets::icons::icon(cx, "interface-check")
                                        .size(px(15.)),
                                )
                                .child(self.dock_text("Salvar", "Save"))
                                .on_click(cx.listener(|s, _, _, cx| s.save_separator(cx))),
                        );
                }
                if let Menu::Separator(index) = menu {
                    body = body.child(
                        context_action(cx, "dock-remove-separator", false)
                            .child(crate::widgets::icons::icon(cx, "hub-trash").size(px(15.)))
                            .child(self.dock_text("Remover separador", "Remove separator"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.update_dock(cx, |dock| {
                                    if dock
                                        .entries
                                        .get(index)
                                        .is_some_and(|entry| !matches!(entry, Entry::App(_)))
                                    {
                                        dock.entries.remove(index);
                                    }
                                });
                                s.close_dock_menu();
                                cx.notify();
                            })),
                    );
                }
                if menu == Menu::CreateSeparator {
                    self.dock_text("Adicionar separador", "Add separator")
                } else {
                    self.dock_text("Editar separador", "Edit separator")
                }
            }
        };
        self.dock_panel(title, body, Panel::Context, cx)
    }
}

fn context_action(cx: &App, id: &'static str, primary: bool) -> Stateful<Div> {
    let p = palette(cx);
    let rim = glass::accent_rim(p);
    crate::widgets::button_frame(cx, id)
        .tab_index(0)
        .focusable()
        .h(px(32.))
        .rounded(px(11.))
        .border_color(if primary { rim } else { glass::tile_border(p) })
        .bg(if primary {
            glass::accent_fill(p, 0.17)
        } else {
            glass::tile_fill(p, 0.16)
        })
        .hover(|d| d.border_color(rim).bg(glass::accent_fill(p, 0.20)))
        .focus(|d| d.border_color(rim))
}
