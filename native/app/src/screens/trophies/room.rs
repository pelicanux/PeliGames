//! The room of the trophies: shelves with the ones that were won and the place of the others.
use super::{
    art::{self, HEIGHT, Look},
    notice::room_key,
};
use crate::{
    state::Shell,
    widgets::{
        category_rail::mix_hsla, icons::icon, palette, scrollbar::vertical_scrollbar,
        theme::Palette, typography::RETRO, *,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::achievements::{ALL, Achievement, Category};

/// The least that a trophy takes of a shelf.
const PLACE: f32 = 168.;
/// Points of the trophies.
const SIDE: f32 = 4.;
const BLOCKS: usize = 10;
const LEVEL_BLOCKS: usize = 20;
const SHELF: [u32; 3] = [0x9a5a5c, 0x5a3040, 0x1a0f1e];

fn category_key(category: Option<Category>) -> &'static str {
    match category {
        None => "all",
        Some(Category::FirstSteps) => "first_steps",
        Some(Category::Games) => "games",
        Some(Category::Community) => "community",
        Some(Category::Workshop) => "workshop",
        Some(Category::Secret) => "secret",
    }
}

/// A bar of blocks, `done` from 0 to 1.
fn blocks(count: usize, done: f32, height: f32, color: Hsla, colors: &Palette) -> Div {
    let empty = Hsla::from(rgb(colors.muted)).opacity(0.24);
    // Something done is seen, and only the whole of it fills the bar.
    let lit = ((done * count as f32) as usize).max(usize::from(done > 0.));
    div().flex().gap(px(2.)).h(px(height)).children(
        (0..count).map(move |index| div().flex_1().bg(if index < lit { color } else { empty })),
    )
}

impl Shell {
    pub(crate) fn trophies_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale;
        let width = f32::from(window.viewport_size().width) - self.sidebar_frame.slot;
        let room = (width - 48.).min(1500.);
        let shown: Vec<_> = ALL
            .iter()
            .filter(|one| self.trophies.category.is_none_or(|category| one.category == category))
            .collect();
        let columns = ((room / (PLACE * scale)) as usize).clamp(1, ALL.len());
        let shelves = shown
            .chunks(columns)
            .map(|row| self.trophy_shelf(row, columns, cx))
            .collect::<Vec<_>>();
        let bar = vertical_scrollbar(
            "trophies-scroll",
            &self.trophies.scroll,
            4.,
            |shell: &mut Self, hover, _| shell.trophies.scroll.hover = hover,
            |shell, y, _| shell.trophies.scroll.start_thumb_drag(y),
            self.preferences.reduce_motion,
            cx,
        );
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .on_mouse_move(cx.listener(|shell, event: &MouseMoveEvent, _, cx| {
                if shell.trophies.scroll.is_dragging() {
                    shell.trophies.scroll.drag_to(f32::from(event.position.y));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|shell, _, _, cx| {
                    if shell.trophies.scroll.end_thumb_drag() {
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .id("trophies-room")
                    .debug_selector(|| "trophies-room".into())
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.trophies.scroll.scroll)
                    .px(px(24.))
                    .py(px(20.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(1500.))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .child(self.trophies_header(cx))
                            .child(self.trophy_categories(cx))
                            .children(shelves),
                    ),
            )
            .children(bar)
            .into_any_element()
    }

    fn trophies_header(&self, cx: &App) -> Div {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let have = self.trophies_text("have");
        let have = have.replace("{won}", &self.trophies.record.trophies().to_string());
        let have = have.replace("{all}", &ALL.len().to_string());
        let (level, done) = self.trophies.record.level();
        let name = self.trophies_text(&format!("level_{level}"));
        let title = self.trophies_text("level").replace("{level}", &level.to_string());
        let star = ALL.last().expect("the last one asks for the others");
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .child(
                div()
                    .child(
                        div()
                            .font_family(RETRO)
                            .text_size(px(46. * scale))
                            .line_height(px(48. * scale))
                            .child(self.trophies_text("title")),
                    )
                    .child(
                        div().text_size(px(14. * scale)).text_color(rgb(colors.muted)).child(have),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "trophies-level".into())
                    .w(px(400. * scale))
                    .max_w_full()
                    .px(px(14.))
                    .py(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(colors.line)
                    .bg(colors.card)
                    .backdrop_blur(px(colors.page_blur))
                    .child(art::picture(star, Look::Won, 1.5 * scale))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(16. * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(format!("{title} · {name}")),
                            )
                            .child(blocks(LEVEL_BLOCKS, done, 11. * scale, accent, &colors)),
                    ),
            )
    }

    /// The parts of the room and, at the end, whether a new trophy is heard.
    fn trophy_categories(&self, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let pill = |id: String, on: bool, cx: &App| {
            let selector = id.clone();
            button_frame(cx, SharedString::from(id))
                .debug_selector(move || selector.clone())
                .tab_index(0)
                .cursor_pointer()
                .h(px(34. * scale))
                .px(px(15.))
                .rounded_full()
                .text_size(px(13.5 * scale))
                .border_color(if on { accent } else { colors.line.into() })
                .bg(if on { accent.opacity(0.22) } else { colors.card.into() })
                .hover(|pill| pill.border_color(accent.opacity(0.7)))
                .focus(|pill| pill.border_color(accent))
        };
        let parts = std::iter::once(None).chain(Category::ALL.map(Some)).map(|category| {
            let key = category_key(category);
            pill(format!("trophies-{key}"), self.trophies.category == category, cx)
                .child(self.trophies_text(key))
                .on_click(cx.listener(move |shell, _, _, cx| {
                    shell.trophies.category = category;
                    shell.trophies.scroll.scroll.set_offset(Point::default());
                    cx.notify();
                }))
        });
        let parts: Vec<_> = parts.collect();
        let on = self.preferences.trophy_sounds;
        div()
            .mt(px(16.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .children(parts)
            .child(div().flex_1())
            .child(
                pill("trophies-sounds".into(), on, cx)
                    .child(icon(cx, "connection-sound").size(px(15. * scale)))
                    .child(self.trophies_text(if on { "sounds_on" } else { "sounds_off" }))
                    .on_click(cx.listener(|shell, _, _, cx| {
                        shell.preferences.trophy_sounds = !shell.preferences.trophy_sounds;
                        shell.save_preferences(cx);
                    })),
            )
    }

    fn trophy_shelf(&self, row: &[&'static Achievement], columns: usize, cx: &App) -> Div {
        let scale = self.preferences.scale;
        let light = palette(cx).light;
        let share = relative(1. / columns as f32);
        let place = || div().w(share).flex_shrink_0().flex().flex_col().items_center();
        let pictures = row.iter().map(|one| {
            let won = self.trophies.record.has(one);
            let look = if won { Look::Won } else { Look::Missing { light } };
            let glow = art::glow(one.rarity).opacity(if light { 0.4 } else { 0.3 });
            place().child(
                div()
                    .relative()
                    .when(won, |picture| {
                        picture.child(
                            div()
                                .absolute()
                                .top(px(HEIGHT as f32 * SIDE * scale * 0.42))
                                .left(relative(0.5))
                                .size(px(1.))
                                .rounded_full()
                                .shadow(vec![BoxShadow {
                                    color: glow,
                                    offset: Point::default(),
                                    blur_radius: px(44. * scale),
                                    spread_radius: px(26. * scale),
                                }]),
                        )
                    })
                    .child(art::picture(one, look, SIDE * scale)),
            )
        });
        let [bright, wood, shade] = SHELF;
        let board = div()
            .w_full()
            .h(px(9. * scale))
            .bg(rgb(wood))
            .border_t_2()
            .border_color(rgb(bright))
            .shadow(vec![BoxShadow {
                color: Hsla::from(rgb(shade)).opacity(if light { 0.35 } else { 0.9 }),
                offset: point(px(0.), px(5. * scale)),
                blur_radius: px(0.),
                spread_radius: px(0.),
            }]);
        div().mt(px(10.)).child(div().flex().children(pictures)).child(board).child(
            div()
                .mt(px(14. * scale))
                .flex()
                .children(row.iter().map(|one| place().child(self.trophy_plate(one, cx)))),
        )
    }

    /// What is written under a trophy.
    fn trophy_plate(&self, one: &Achievement, cx: &App) -> Div {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let record = &self.trophies.record;
        let won = record.has(one);
        let hidden = one.secret() && !won;
        let (name, text) = if hidden {
            ("???".to_owned(), self.trophies_text("hidden"))
        } else {
            let text = |part| self.trophies_text(&format!("{}_{part}", one.id));
            (text("name"), text("text"))
        };
        let (ink, muted) = (Hsla::from(rgb(colors.text)), Hsla::from(rgb(colors.muted)));
        let faded = mix_hsla(ink, muted, 0.65);
        let rarity = art::ink(one.rarity, colors.light);
        let counts = (!won && !hidden && one.goal > 1)
            .then(|| (record.count(one.deed).min(one.goal), record.progress(one)));
        div()
            .debug_selector({
                let id = one.id;
                move || format!("trophy-{id}")
            })
            .w_full()
            .px(px(8.))
            .min_h(px(92. * scale))
            .flex()
            .flex_col()
            .items_center()
            .text_center()
            .child(
                div()
                    .text_size(px(14.5 * scale))
                    .line_height(px(20. * scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if won { ink } else { faded })
                    .child(name),
            )
            .child(
                div()
                    .text_size(px(12. * scale))
                    .line_height(px(16.5 * scale))
                    .text_color(rgb(colors.muted))
                    .child(text),
            )
            .child(
                div()
                    .mt(px(4.))
                    .text_size(px(11.5 * scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rarity)
                    .when(!won, |rarity| rarity.opacity(0.7))
                    .child(match counts {
                        Some((count, _)) => {
                            format!(
                                "{} · {count}/{}",
                                self.trophies_text(room_key(one.rarity)),
                                one.goal
                            )
                        }
                        None => self.trophies_text(room_key(one.rarity)),
                    }),
            )
            .children(counts.map(|(_, done)| {
                let color = art::glow(one.rarity);
                blocks(BLOCKS, done, 6. * scale, color, &colors).mt(px(5.)).w(px(104. * scale))
            }))
    }
}
