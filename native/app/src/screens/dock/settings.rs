//! Visual options for the dock settings panel.
use super::*;
use crate::widgets::{icons::icon, toggle};

impl Shell {
    pub(super) fn dock_settings_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let mut positions = options();
        for (position, pt, en) in [
            (Position::Left, "Esquerda", "Left"),
            (Position::Right, "Direita", "Right"),
            (Position::Bottom, "Embaixo", "Bottom"),
        ] {
            let selected = self.dock_position() == position;
            let ink = if selected {
                accent
            } else {
                rgb(colors.muted).into()
            };
            positions = positions.child(
                choice(
                    cx,
                    format!("dock-position-{position:?}"),
                    self.dock_text(pt, en),
                    position_icon(position, ink),
                    selected,
                    true,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.update_dock(cx, |dock| dock.position = position);
                })),
            );
        }

        let mut sizes = options();
        for (size, glyph_size, pt, en) in [
            (28, 16., "Pequeno", "Small"),
            (36, 21., "Médio", "Medium"),
            (44, 24., "Grande", "Large"),
        ] {
            let selected = self.preferences.dock.icon_size == size;
            sizes = sizes.child(
                choice(
                    cx,
                    format!("dock-size-{size}"),
                    self.dock_text(pt, en),
                    icon(cx, "hub-grid")
                        .size(px(glyph_size))
                        .text_color(rgb(if selected {
                            colors.accent
                        } else {
                            colors.muted
                        })),
                    selected,
                    true,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.update_dock(cx, |dock| dock.icon_size = size);
                })),
            );
        }

        let custom_icon = self.custom_dock_icon();
        let custom_selected = custom_icon.is_some();
        let picking = self.dock.icon.picking;
        let custom_label = if picking {
            self.dock_text("Escolhendo imagem…", "Choosing image…")
        } else if custom_selected {
            self.dock_text("Trocar ícone", "Change icon")
        } else {
            self.dock_text("Adicionar ícone", "Add icon")
        };
        let custom_glyph = custom_icon.map_or_else(
            || {
                icon(cx, "interface-image")
                    .size(px(21.))
                    .text_color(accent)
                    .into_any_element()
            },
            |image| launcher_icon::glyph(image, 24.).into_any_element(),
        );
        let light = self.preferences.dock.launcher_icon == LauncherIcon::PeliGamesLight;
        let mut icons = options();
        for (value, id, pt, en) in [
            (LauncherIcon::PeliGames, "dock-icon-peligames", "Azul", "Blue"),
            (LauncherIcon::PeliGamesLight, "dock-icon-light", "Claro", "Light"),
        ] {
            let is_light = value == LauncherIcon::PeliGamesLight;
            icons = icons.child(
                choice(
                    cx,
                    id.into(),
                    self.dock_text(pt, en),
                    crate::widgets::brand::round_logo(is_light, 24.),
                    !custom_selected && light == is_light,
                    !picking,
                )
                .when(!picking, |d| {
                    d.on_click(cx.listener(move |s, _, _, cx| s.set_dock_launcher_icon(value, cx)))
                        .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                s.set_dock_launcher_icon(value, cx);
                                cx.stop_propagation();
                            }
                        }))
                }),
            );
        }
        let icons = icons
            .child(
                choice(
                    cx,
                    "dock-icon-custom".into(),
                    custom_label,
                    custom_glyph,
                    custom_selected,
                    !picking,
                )
                .when(!picking, |d| {
                    d.on_click(cx.listener(|s, _, _, cx| s.pick_dock_launcher_icon(cx)))
                        .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                s.pick_dock_launcher_icon(cx);
                                cx.stop_propagation();
                            }
                        }))
                }),
            );

        let mut position_section = section(
            cx,
            "matrix-screen",
            self.dock_text("Posição", "Position"),
            positions,
        );
        if self.dock_position() != Position::Bottom {
            position_section = position_section.child(
                switch_row(
                    cx,
                    "dock-hover-expand",
                    self.dock_text("Expandir ao passar o mouse", "Expand on hover"),
                    mouse_icon(accent),
                    self.preferences.dock.hover_expand,
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.update_dock(cx, |dock| dock.hover_expand = !dock.hover_expand);
                })),
            );
        }

        let lock = switch_row(
            cx,
            "dock-lock",
            self.dock_text("Travar dock", "Lock dock"),
            icon(cx, "interface-lock").size(px(17.)).text_color(accent),
            self.preferences.dock.locked,
        )
        .on_click(cx.listener(|s, _, _, cx| s.toggle_dock_lock(cx)))
        .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                s.toggle_dock_lock(cx);
                cx.stop_propagation();
            }
        }));

        let separator = crate::widgets::button_frame(cx, "dock-create-separator")
            .h(px(34.))
            .rounded_full()
            .text_size(px(13.))
            .bg(glass::tile_fill(colors, 0.4))
            .border_color(glass::tile_border(colors))
            .child(icon(cx, "matrix-plus").size(px(18.)).text_color(accent))
            .child(self.dock_text("Adicionar separador", "Add separator"))
            .tab_index(0)
            .focusable()
            .hover(|d| {
                d.border_color(accent.opacity(0.72))
                    .bg(glass::tile_fill(colors, 0.7))
            })
            .focus(|d| d.border_color(accent))
            .on_click(cx.listener(|s, _, window, cx| {
                s.edit_separator(editor::Menu::CreateSeparator, String::new(), window, cx);
            }));
        let body = div()
            .flex()
            .flex_col()
            .gap(px(11.))
            .child(lock)
            .child(position_section)
            .child(section(
                cx,
                "interface-scale",
                self.dock_text("Tamanho dos ícones", "Icon size"),
                sizes,
            ))
            .child(section(
                cx,
                "sliders",
                self.dock_text("Ícone do menu", "Menu icon"),
                icons,
            ))
            .child(separator);
        self.dock_panel(
            self.dock_text("Configurações da dock", "Dock settings"),
            body,
            Panel::Settings,
            cx,
        )
    }
}

fn switch_row(
    cx: &App,
    id: &'static str,
    label: String,
    glyph: impl IntoElement,
    on: bool,
) -> Stateful<Div> {
    let colors = palette(cx);
    let accent = Hsla::from(rgb(colors.accent));
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(7.))
        .min_h(px(36.))
        .px(px(12.))
        .rounded(px(10.))
        .border_1()
        .border_color(glass::tile_border(colors))
        .bg(glass::tile_fill(colors, 0.25))
        .tab_index(0)
        .focusable()
        .cursor_pointer()
        .hover(|d| d.bg(glass::tile_fill(colors, 0.55)))
        .focus(|d| d.border_color(accent))
        .child(glyph)
        .child(div().flex_1().child(label))
        .child(toggle::rail(
            cx,
            SharedString::from(format!("{id}-switch")),
            on,
            false,
        ))
}

fn section(cx: &App, drawing: &str, title: String, options: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(
                    icon(cx, drawing)
                        .size(px(18.))
                        .text_color(rgb(palette(cx).accent)),
                )
                .child(title),
        )
        .child(options)
}

fn options() -> Div {
    div().flex().gap(px(7.))
}

fn choice(
    cx: &App,
    id: String,
    label: String,
    glyph: impl IntoElement,
    selected: bool,
    enabled: bool,
) -> Stateful<Div> {
    let p = palette(cx);
    let accent = Hsla::from(rgb(p.accent));
    let rim = glass::accent_rim(p);
    let border = if selected { rim } else { glass::tile_border(p) };
    div()
        .id(SharedString::from(id))
        .relative()
        .flex_1()
        .min_w_0()
        .min_h(px(53.))
        .rounded(px(11.))
        .border_1()
        .border_color(border)
        .bg(if selected {
            glass::accent_fill(p, 0.17)
        } else {
            glass::tile_fill(p, 0.16)
        })
        .when(selected, |d| {
            d.shadow(vec![glass::shadow(accent.opacity(0.17), 0., 1., 6.)])
        })
        .when(!enabled, |d| d.opacity(0.48))
        .when(enabled, |d| {
            d.tab_index(0)
                .focusable()
                .cursor_pointer()
                .hover(|d| {
                    let d = d.border_color(rim);
                    if selected {
                        d
                    } else {
                        d.bg(glass::tile_fill(p, 0.54))
                    }
                })
                .focus(|d| d.border_color(accent))
        })
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(3.))
        .px(px(4.))
        .py(px(4.))
        .when(selected, |d| {
            d.child(
                div()
                    .absolute()
                    .top(px(7.))
                    .left(px(8.))
                    .child(icon(cx, "interface-check").size(px(13.)).text_color(accent)),
            )
        })
        .child(
            div()
                .h(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .child(glyph),
        )
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        )
}

fn position_icon(position: Position, color: Hsla) -> Div {
    div()
        .relative()
        .w(px(25.))
        .h(px(20.))
        .rounded(px(4.))
        .border_1()
        .border_color(color.opacity(0.74))
        .child(
            div()
                .absolute()
                .bg(color)
                .rounded(px(1.))
                .when(position == Position::Left, |d| {
                    d.left(px(2.)).top(px(2.)).bottom(px(2.)).w(px(3.))
                })
                .when(position == Position::Right, |d| {
                    d.right(px(2.)).top(px(2.)).bottom(px(2.)).w(px(3.))
                })
                .when(position == Position::Bottom, |d| {
                    d.bottom(px(2.)).left(px(2.)).right(px(2.)).h(px(3.))
                }),
        )
}

fn mouse_icon(color: Hsla) -> Div {
    div()
        .relative()
        .w(px(13.))
        .h(px(18.))
        .rounded_full()
        .border_1()
        .border_color(color)
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(5.))
                .w(px(1.))
                .h(px(5.))
                .bg(color),
        )
}
