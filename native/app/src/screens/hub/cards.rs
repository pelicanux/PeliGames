//! The card of one add-on, in the grid and, larger, among the featured ones.
use super::*;
use crate::widgets::typography;
use pill::Step;
use peligames_addon_kit::{catalog::Entry, manifest::Manifest, storefront::localized};

/// Between the icon and the name.
const HEAD_GAP: f32 = 12.;
const SUMMARY: f32 = 12.5;

struct Shape {
    height: f32,
    padding: f32,
    radius: f32,
    icon: f32,
    name: f32,
    gap: f32,
    border: Hsla,
    tint: [f32; 2],
}

impl Shell {
    pub(super) fn hub_card(
        &mut self,
        entry: &Entry,
        featured: bool,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let m = &entry.manifest;
        let category = peligames_desktop::addons::category(m);
        let tint = Hsla::from(rgb(match category {
            "frame-generation" => 0x9b80e5,
            "captures" => 0x5abea8,
            _ => p.accent,
        }));
        let shape = if featured {
            Shape {
                height: 196.,
                padding: 18.,
                radius: 20.,
                icon: 64.,
                name: 17.,
                gap: 12.,
                border: tint.opacity(0.22),
                tint: [0.18, 0.02],
            }
        } else {
            Shape {
                height: 172.,
                padding: 14.,
                radius: 18.,
                icon: 56.,
                name: 15.,
                gap: 10.,
                border: p.line.into(),
                tint: [0.1, 0.],
            }
        };
        let mut status = self
            .hub
            .overview
            .as_ref()
            .map(|overview| overview.status(entry))
            .unwrap_or_default();
        let switching = self.hub.switching.as_ref().filter(|(id, _)| *id == m.id);
        if let Some((_, enabled)) = switching {
            status.enabled = *enabled;
        }
        let work = self.hub.work(&m.id);
        let icon = self.hub_addon_icon(
            &m.id,
            entry.presentation.as_ref().and_then(|page| page.icon.as_deref()),
            shape.icon,
            cx,
        );
        // Without the borders.
        let inner = width - 2. * shape.padding - 2.;
        let name = typography::clamp(
            &m.name,
            1,
            px(inner - shape.icon - HEAD_GAP),
            px(shape.name),
            FontWeight::BOLD,
            cx,
        );
        let title = self.addon_title(
            format!("hub-card-title-{}", m.id),
            m.name.clone(),
            name.concat(),
            shape.name,
            cx,
        );
        let version = status.installed.as_ref().unwrap_or(&m.version);
        let details = div()
            .flex()
            // A narrow card has no room for the three of a local package.
            .flex_wrap()
            .items_center()
            .gap_x(px(6.))
            .gap_y(px(3.))
            .mt(px(4.))
            .text_size(px(10.5))
            .text_color(rgb(p.muted))
            .child(tag(self.ht(category), tint).flex_shrink_0())
            .child(match &status.installed {
                Some(selected) if self.hub.installed && status.versions.len() > 1 => {
                    self.hub_version_choice(&m.id, selected, &status.versions, cx)
                }
                _ => div().child(format!("v{version}")),
            }.flex_shrink_0())
            .when(status.local, |d| {
                let selector = format!("hub-card-local-{}", m.id);
                d.child(tag(self.ht("local_package"), tint).debug_selector(move || selector))
            });
        let head = div()
            .relative()
            .w_full()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(HEAD_GAP))
            .child(icon)
            .child(div().flex_1().min_w_0().child(title).child(details));
        let summary = div()
            .relative()
            .w_full()
            .mt(px(shape.gap))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(px(SUMMARY))
            .line_height(relative(1.45))
            .text_color(rgb(p.muted))
            .children(
                typography::clamp(
                    &self.hub_summary(entry),
                    2,
                    px(inner),
                    px(SUMMARY),
                    FontWeight::NORMAL,
                    cx,
                )
                .into_iter()
                .map(|line| div().child(line)),
            );
        let foot = self
            .hub_card_foot(&m.id, Step::of(&status, work), &status, featured, inner, cx)
            .relative()
            .mt_auto()
            .pt(px(6.));
        let shadow = BoxShadow {
            color: black().opacity(if p.light { 0.18 } else { 0.35 }),
            offset: point(px(0.), px(8.)),
            blur_radius: px(24.),
            spread_radius: px(0.),
        };
        self.hub_base_control(
            format!("hub-card-{}", m.id),
            String::new(),
            Action::Details(m.id.clone()),
            self.hub.fades(&m.id),
            cx,
        )
        .relative()
        .w_full()
        .min_w_0()
        .h_auto()
        .min_h(px(shape.height))
        .p(px(shape.padding))
        .gap_0()
        .rounded(px(shape.radius))
        .border_color(shape.border)
        .bg(p.card)
        .backdrop_blur(px(p.page_blur))
        // A shadow is also painted behind its element, so it needs a surface that covers it.
        .hover(move |d| {
            d.bg(rgb(p.surface))
                .border_color(tint.opacity(0.46))
                .shadow(vec![shadow])
        })
        .flex_col()
        .items_start()
        .justify_start()
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(shape.radius - 1.))
                .bg(linear_gradient(
                    150.,
                    linear_color_stop(tint.opacity(shape.tint[0]), 0.),
                    linear_color_stop(tint.opacity(shape.tint[1]), 0.7),
                )),
        )
        .child(head)
        .child(summary)
        .child(foot)
        .into_any_element()
    }

    /// The one-line presentation of the store, or the description of the add-on.
    pub(super) fn hub_summary(&self, entry: &Entry) -> String {
        let language = &self.preferences.language;
        entry
            .presentation
            .as_ref()
            .and_then(|page| localized(&page.summary, language))
            .cloned()
            .unwrap_or_else(|| addon_description(&entry.manifest, language))
    }
}

fn tag(label: String, tint: Hsla) -> Div {
    div()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(5.))
        .border_1()
        .border_color(tint.opacity(0.2))
        .bg(tint.opacity(0.06))
        .whitespace_nowrap()
        .child(label)
}

pub(crate) fn addon_description(
    m: &Manifest,
    language: &str,
) -> String {
    m.contributions
        .iter()
        .find_map(|c| {
            c.descriptions.get(language).or_else(|| {
                c.descriptions
                    .get(language.split('-').next().unwrap_or("en"))
            })
        })
        .unwrap_or(&m.summary)
        .clone()
}

pub(crate) fn addon_project_url(m: &Manifest) -> String {
    match m.id.as_str() {
        "anr" => "https://github.com/apex-compute/ANR".into(),
        "optiscaler" => "https://github.com/optiscaler/OptiScaler".into(),
        _ => m.repository.clone(),
    }
}
