//! Borderless category navigation with center-outward hover beam and tapered active bar.
use super::*;
#[cfg(test)]
pub(super) use crate::widgets::category_rail::hover_span_bounds;
use crate::widgets::category_rail::{
    render_category_rail_container, render_category_row_content, render_underline,
};

impl Panel {
    pub(super) fn render_navigation(
        &mut self,
        view: Option<&View>,
        active_id: Option<&str>,
        navigation_width: f32,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let mut navigation = render_category_rail_container(navigation_width, narrow, p)
            .debug_selector(|| "native-addon-navigation".into());

        if let Some(view) = view {
            let now = self.nav_now();
            let snap_select = self.reduce_motion || !self.nav_initialized;

            for category in &view.categories {
                let active = active_id == Some(category.id.as_str());
                let enabled = category.enabled && !self.busy;
                let id = category.id.clone();
                let is_hovered =
                    enabled && self.hovered_category.as_deref() == Some(id.as_str());
                let (hover_t, select_t) = {
                    let mut motion = self.nav_motion.borrow_mut();
                    (
                        motion.sample_color(
                            &format!("hover:{id}"),
                            is_hovered,
                            now,
                            self.reduce_motion,
                            0.24,
                        ),
                        motion.sample_color(
                            &format!("select:{id}"),
                            active,
                            now,
                            snap_select,
                            0.26,
                        ),
                    )
                };

                let hover_id = id.clone();
                let click_id = id.clone();
                navigation = navigation.child(
                    div()
                        .id(SharedString::from(format!("native-category-{id}")))
                        .debug_selector({
                            let id = id.clone();
                            move || format!("native-category-{id}")
                        })
                        .w_full()
                        .flex()
                        .flex_col()
                        .when(enabled, |d| d.cursor_pointer())
                        .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                            if !enabled {
                                return;
                            }
                            if *over {
                                if s.hovered_category.as_deref() != Some(hover_id.as_str()) {
                                    s.hovered_category = Some(hover_id.clone());
                                    cx.notify();
                                }
                            } else if s.hovered_category.as_deref() == Some(hover_id.as_str()) {
                                s.hovered_category = None;
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if enabled {
                                s.category = click_id.clone();
                                s.menu = None;
                                s.hovered_tile = None;
                                if s.id == "dlssnr-mochizuki"
                                    && click_id == "management"
                                    && s.view.as_ref().is_some_and(|view| {
                                        view.categories.iter().any(|category| {
                                            category.id == click_id && category.hide_header
                                        })
                                    })
                                {
                                    if s.action_enabled("model.setup.close") {
                                        s.trigger_action("model.setup.close".into(), cx);
                                    }
                                } else {
                                    s.refresh_silent(cx);
                                }
                                cx.notify();
                            }
                        }))
                        .child(render_category_row_content(
                            &category.icon,
                            category.label.clone(),
                            p,
                            category.enabled,
                            active,
                            narrow,
                            hover_t,
                            select_t,
                        ))
                        .child(render_underline(
                            format!("native-category-line-{id}"),
                            p,
                            category.enabled,
                            hover_t,
                            select_t,
                        )),
                );
            }
            self.nav_initialized = true;
        }
        navigation
    }
}
