//! NativeTitleTooltips + TooltipBubble: persistent anchors and an unclipped layer.
use crate::{state::Shell, widgets::palette};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc, time::Duration};
#[derive(Clone)]
pub struct Anchor {
    pub label: String,
    pub bounds: Rc<Cell<Bounds<Pixels>>>,
}
#[derive(Default)]
pub struct Hints {
    pub anchors: std::cell::RefCell<std::collections::HashMap<String, Anchor>>,
    pub visibility: peligames_desktop::tooltip::Visibility,
    pub task: Option<Task<()>>,
}
impl Hints {
    pub fn register(&self, key: String, label: String) -> Rc<Cell<Bounds<Pixels>>> {
        let mut anchors = self.anchors.borrow_mut();
        let anchor = anchors.entry(key).or_insert_with(|| Anchor {
            label: String::new(),
            bounds: Rc::new(Cell::new(Bounds::default())),
        });
        anchor.label = label;
        anchor.bounds.clone()
    }
    pub fn close(&mut self) {
        self.task = None;
        self.visibility.close();
    }
    pub fn leave(&mut self, key: &str) {
        if self.visibility.key.as_deref() == Some(key) {
            self.close();
        }
    }
    pub fn dismiss(&mut self) {
        self.task = None;
        self.visibility.dismiss();
    }
}
pub fn anchor(bounds: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}
impl Shell {
    pub fn begin_hint(&mut self, key: &str, immediate: bool, cx: &mut Context<Self>) {
        if let Some(revision) = self.hints.visibility.enter(key, immediate) {
            self.hints.task = None;
            if !immediate {
                self.hints.task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(300))
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        s.hints.visibility.show(revision);
                        cx.notify();
                    });
                }));
            }
            cx.notify();
        }
    }
    pub fn hint_layer(&self) -> Option<AnyElement> {
        if !self.hints.visibility.visible {
            return None;
        }
        let key = self.hints.visibility.key.as_ref()?;
        if self.toolbar_popup_open_for(key) {
            return None;
        }
        let anchor = self.hints.anchors.borrow().get(key)?.clone();
        Some(
            canvas(
                move |bounds, window, cx| {
                    let mut bubble = div()
                        .max_w(px(340f32.min(f32::from(bounds.size.width) - 16.)))
                        .px(px(13.))
                        .py(px(10.))
                        .border_1()
                        .border_color(Hsla::from(rgb(palette(cx).accent)).opacity(0.3))
                        .rounded(px(14.))
                        .bg(linear_gradient(
                            135.,
                            linear_color_stop(Hsla::from(rgba(0x0c1120fa)), 0.),
                            linear_color_stop(Hsla::from(rgba(0x130d1bfa)), 1.),
                        ))
                        .text_color(rgb(0xe7eaf5))
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::NORMAL)
                        .shadow(vec![BoxShadow {
                            color: rgba(0x00000040).into(),
                            offset: point(px(0.), px(8.)),
                            blur_radius: px(24.),
                            spread_radius: px(0.),
                        }])
                        .child(anchor.label)
                        .into_any_element();
                    let size = bubble.layout_as_root(
                        size(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
                        window,
                        cx,
                    );
                    let a = anchor.bounds.get();
                    let [x, y] = peligames_desktop::tooltip::position(
                        peligames_desktop::tooltip::Rect {
                            x: f32::from(a.origin.x),
                            y: f32::from(a.origin.y),
                            width: f32::from(a.size.width),
                            height: f32::from(a.size.height),
                        },
                        [f32::from(size.width), f32::from(size.height)],
                        [f32::from(bounds.size.width), f32::from(bounds.size.height)],
                        44.,
                    );
                    bubble.prepaint_at(point(px(x), px(y)), window, cx);
                    bubble
                },
                |_, mut bubble, window, cx| bubble.paint(window, cx),
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .into_any_element(),
        )
    }
}

/// Tooltip of a small window, which has no `Shell` to position the hints.
pub struct LabelHint(pub SharedString);
impl Render for LabelHint {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = palette(cx);
        div()
            .max_w(px(480.))
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(colors.line)
            .bg(rgb(colors.surface))
            .text_color(rgb(colors.text))
            .text_size(px(12.))
            .child(self.0.clone())
    }
}
pub fn label(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |_, cx| cx.new(|_| LabelHint(text.clone())).into()
}
