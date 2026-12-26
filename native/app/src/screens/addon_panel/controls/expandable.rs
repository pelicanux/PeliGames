//! A single card whose measured body expands without disturbing its header.
use super::*;
use crate::widgets::theme::mix_rgb;

const EXPANSION_SECONDS: f64 = 0.24;

pub(in crate::screens::addon_panel) struct Motion {
    body: Vec<Control>,
    height: Rc<Cell<Pixels>>,
    open: bool,
    from: f32,
    since: f64,
}

impl Motion {
    fn amount(&self, now: f64, reduced: bool) -> f32 {
        let to = f32::from(u8::from(self.open));
        if reduced || !self.moving(now) {
            return to;
        }
        let t = ((now - self.since) / EXPANSION_SECONDS).clamp(0., 1.) as f32;
        self.from + (to - self.from) * (t * t * (3. - 2. * t))
    }

    pub(in crate::screens::addon_panel) fn open_or_moving(&self, now: f64, reduced: bool) -> bool {
        self.open || (!reduced && self.moving(now))
    }

    pub(in crate::screens::addon_panel) fn moving(&self, now: f64) -> bool {
        self.from != f32::from(u8::from(self.open)) && now < self.since + EXPANSION_SECONDS
    }
}

impl Panel {
    pub(super) fn render_expandable_item(
        &mut self,
        id: String,
        header: Control,
        body: Option<Vec<Control>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let mut card = div()
            .id(SharedString::from(format!("native-expandable-{id}")))
            .w_full()
            .min_w_0()
            .flex_none()
            .mb(px(7.))
            .rounded(px(12.))
            .border_1()
            .border_color(p.line)
            .bg(rgb(mix_rgb(p.background, p.surface, 0.55)))
            .flex()
            .flex_col();

        let open = body.is_some();
        let now = self.nav_now();
        let reduced = self.reduce_motion;
        if let Some(motion) = self.expanded_items.get_mut(&id) {
            if motion.open != open {
                motion.from = motion.amount(now, reduced);
                motion.since = now;
                motion.open = open;
            }
            if let Some(body) = &body {
                motion.body.clone_from(body);
            }
        } else if let Some(body) = body {
            self.expanded_items.insert(
                id.clone(),
                Motion {
                    body,
                    height: Default::default(),
                    open: true,
                    from: 0.,
                    since: now,
                },
            );
        }
        let animated_body = self.expanded_items.get(&id).and_then(|motion| {
            let amount = motion.amount(now, reduced);
            (open || amount > 0.).then(|| (amount, motion.height.clone(), motion.body.clone()))
        });
        if !open && animated_body.is_none() {
            self.expanded_items.remove(&id);
        }

        let previous = std::mem::replace(&mut self.in_expandable_item, true);
        card = card.child(self.control(header, cx));
        if let Some((amount, height, controls)) = animated_body {
            let tracker = height.clone();
            let body = div()
                .relative()
                .flex_none()
                .w_full()
                .min_w_0()
                .px(px(14.))
                .pt(px(10.))
                .pb(px(13.))
                .border_t_1()
                .border_color(p.line)
                .flex()
                .flex_col()
                .gap(px(7.))
                .children(
                    controls
                        .into_iter()
                        .map(|control| div().min_w_0().flex_none().child(self.control(control, cx))),
                );
            // Let the body retain its natural height. Only the animation wrapper clips it.
            let clipping = !reduced && amount < 1.;
            card = card.child(
                div()
                    .relative()
                    .w_full()
                    .min_h_0()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .when(clipping, |d| d.overflow_hidden().max_h(height.get() * amount))
                    .on_children_prepainted(move |bounds, window, _| {
                        if let Some(bounds) = bounds.first()
                            && tracker.replace(bounds.size.height) != bounds.size.height
                            && clipping
                        {
                            window.request_animation_frame();
                        }
                    })
                    .child(body)
                    .when(!open, |d| d.child(div().absolute().inset_0().occlude())),
            );
        }
        self.in_expandable_item = previous;
        card.into_any_element()
    }

    pub(super) fn expandable_button_fill(&self, cx: &App) -> Hsla {
        let p = palette(cx);
        rgb(mix_rgb(p.surface, p.text, 0.06)).into()
    }
}
