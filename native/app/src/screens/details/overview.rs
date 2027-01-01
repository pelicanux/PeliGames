use super::*;
fn known(value: &str) -> bool {
    let value = value
        .trim()
        .trim_end_matches(['.', '…'])
        .trim()
        .to_lowercase()
        .replace('ã', "a");
    !value.is_empty()
        && !matches!(
            value.as_str(),
            "-" | "—"
                | "–"
                | "n/a"
                | "unknown"
                | "none"
                | "not detected"
                | "not identified"
                | "not found"
                | "nao detectada"
                | "nao detectado"
                | "nao identificada"
                | "nao identificado"
                | "nao encontrada"
                | "nao encontrado"
                | "desconhecido"
                | "desconhecida"
                | "nenhum"
                | "nenhuma"
                | "verificando"
                | "detectando"
                | "checking"
                | "detecting"
                | "loading"
                | "carregando"
        )
}
fn upscaler_family(name: &str) -> String {
    let name = name.trim();
    for (prefix, label) in [("dlss", "DLSS"), ("fsr", "FSR"), ("xess", "XeSS")] {
        if name.len() >= prefix.len()
            && name
                .get(..prefix.len())
                .is_some_and(|v| v.eq_ignore_ascii_case(prefix))
            && name[prefix.len()..].chars().next().is_none_or(|c| {
                c.is_ascii_digit() || c.is_whitespace() || ['.', '_', '-'].contains(&c)
            })
        {
            return label.into();
        }
    }
    name.into()
}
impl Shell {
    pub(super) fn game_overview(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let fact = |label: String, value: String| {
            div()
                .min_w(px(108.))
                .max_w_full()
                .px(px(12.))
                .py(px(9.))
                .rounded(px(11.))
                .border_1()
                .border_color(colors.line)
                .bg(super::material::panel_background(colors))
                .when(!colors.opaque, |d| d.backdrop_blur(px(colors.panel_blur)))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(11. * scale))
                        .text_color(rgb(colors.muted))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(13. * scale))
                        .line_height(relative(1.35))
                        .font_weight(FontWeight::BOLD)
                        .child(value),
                )
        };
        let mut facts = div()
            .debug_selector(|| "details-facts".into())
            .flex_shrink_0()
            .flex().flex_wrap().gap(px(8.));
        if let Some(info) = &self.details_runtime.analysis {
            let platform = if info.platform.to_lowercase().starts_with("windows") {
                "Windows".into()
            } else if matches!(info.platform.as_str(), "Linux Nativo" | "Native Linux") {
                self.i18n.section("gameInfo", "nativeLinux")
            } else {
                info.platform.clone()
            };
            for (label, value) in [
                (self.i18n.modern("platform"), platform),
                (self.i18n.modern("graphicsApi"), info.graphics_api.clone()),
                (self.i18n.modern("architecture"), info.architecture.clone()),
            ] {
                if known(&value) {
                    facts = facts.child(fact(label, value));
                }
            }
            let mut families = Vec::new();
            for name in info.upscalers.iter().flatten() {
                let value = upscaler_family(name);
                if known(&value) && !families.iter().any(|v| v == &value) {
                    families.push(value.to_owned());
                }
            }
            if !families.is_empty() {
                facts = facts.child(fact(self.i18n.modern("upscalers"), families.join(" · ")));
            }
        } else if self.details_runtime.loading {
            facts = facts
                .child(fact(self.i18n.modern("platform"), "…".into()))
                .child(fact(self.i18n.modern("graphicsApi"), "…".into()))
                .child(fact(self.i18n.modern("architecture"), "…".into()));
        }
        for status in &self.details_runtime.addon_status {
            facts = facts.child(fact(status.label.clone(), status.text.clone()));
        }
        let path_count = self.details_runtime.metadata.as_ref().map(|m| {
            usize::from(m.directory.as_ref().is_some_and(|v| known(v)))
                + usize::from(m.prefix.as_ref().is_some_and(|v| known(v)))
                + usize::from(m.executable.as_deref().and_then(executable_folder).is_some())
                + usize::from(m.copy.base.is_some() || (m.copy.reserved() && m.prefix.is_some()))
        }).unwrap_or(1).max(1);
        let columns = ((width + 8.) / 248.).floor().max(1.).min(path_count as f32);
        let path_width = ((width - 8. * (columns - 1.)) / columns).max(0.);
        let mut paths = div().flex_shrink_0().w_full().min_w_0().flex().flex_wrap().gap(px(8.));
        if let Some(meta) = &self.details_runtime.metadata {
            if let Some(proton) = meta.proton.as_ref().filter(|v| known(v)) {
                facts = facts.child(fact(
                    "Proton".into(),
                    std::path::Path::new(proton)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                ));
            }
            if let Some(release) = self.details_runtime.release.as_ref().filter(|v| known(v)) {
                facts = facts.child(fact(
                    self.i18n.section("gameInfo", "release"),
                    release.clone(),
                ));
            }
            if meta.copy.reserved() {
                facts=facts.child(div().p(px(12.)).border_1().border_color(colors.line).rounded(px(11.)).child(format!("Base reservada · {} overlay(s)",meta.copy.dependents.len())).child(div().text_size(px(13.*scale)).child(format!("Esta instalação está reservada para as cópias: {}. Execute uma cópia. Ao remover o último overlay, a base volta a ficar disponível. Não altere nem mova seus arquivos por fora do PeliGames.",meta.copy.dependents.join(", ")))).child(button(cx,"details-duplicate","Criar outra cópia").on_click(cx.listener(|s,_,w,cx|s.details_action("duplicate",w,cx)))));
            }
            if meta.copy.kind.as_deref() == Some("reflink") {
                facts=facts.child(fact("Cópia independente · reflink".into(),"Compartilha espaço até os arquivos serem alterados. Não depende da instalação original.".into()));
            }
            let executable_folder = meta.executable.as_deref().and_then(executable_folder);
            let launcher = self
                .details_runtime
                .selected
                .as_ref()
                .map(|g| g.info.launcher.clone())
                .unwrap_or_default();
            for (id, label, path) in [
                (
                    "base",
                    "Prefixo de referência · base reservada".into(),
                    meta.copy.base.as_ref().or_else(|| {
                        meta.copy
                            .reserved()
                            .then_some(meta.prefix.as_ref())
                            .flatten()
                    }),
                ),
                (
                    "game",
                    format!("{} · {launcher}", self.i18n.modern("gameFolder")),
                    meta.directory.as_ref(),
                ),
                (
                    "prefix",
                    self.i18n.section("ui-app", "prefix_folder"),
                    meta.prefix.as_ref(),
                ),
                (
                    "executable",
                    self.i18n.section("ui-app", "executable_folder"),
                    executable_folder.as_ref(),
                ),
            ] {
                if let Some(path) = path.filter(|v| known(v)) {
                    paths = paths.child(self.details_path_tile(
                        id,
                        label,
                        path.clone(),
                        path_width,
                        cx,
                    ));
                }
            }
        }
        let measured = self.details_runtime.overview_height.clone();
        let entity = cx.entity_id();
        div()
            .w_full()
            .when_some(measured.get(), |d, height| d.h(px(height)))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(facts)
            .children(self.linux_card(cx))
            .child(paths)
            // Measure only the fact/path rows; the surrounding dialog keeps
            // the original fixed height. Extra available space is not overflow.
            .on_children_prepainted(move |children, _, cx| {
                let top = children.iter().map(|b| f32::from(b.top())).reduce(f32::min);
                let bottom = children.iter().map(|b| f32::from(b.bottom())).reduce(f32::max);
                if let Some(height) = top.zip(bottom).map(|(top, bottom)| bottom - top) {
                    if measured.get().is_none_or(|old| (old - height).abs() > 0.5) {
                        measured.set(Some(height));
                        cx.notify(entity);
                    }
                }
            })
            .into_any_element()
    }
    fn details_path_tile(
        &self,
        id: &str,
        label: String,
        path: String,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let open = path.clone();
        let copy = path.clone();
        div()
            .id(SharedString::from(format!("details-path-{id}")))
            .debug_selector({
                let id = id.to_owned();
                move || format!("details-path-{id}")
            })
            .w(px(width))
            .min_w_0()
            .px(px(12.))
            .py(px(9.))
            .rounded(px(11.))
            .border_1()
            .border_color(colors.line)
            .bg(super::material::panel_background(colors))
                .when(!colors.opaque, |d| d.backdrop_blur(px(colors.panel_blur)))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(11. * scale))
                    .text_color(rgb(colors.muted))
                    .child(label),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(crate::widgets::typography::CODE)
                            .text_size(px(12. * scale))
                            .line_height(relative(1.45))
                            .text_color(rgb(colors.muted))
                            .child(path),
                    )
                    .child(
                        button(
                            cx,
                            SharedString::from(format!("details-open-{id}")),
                            self.i18n.section("ui-app", "open"),
                        )
                        .h_auto()
                        .py(px(5.))
                        .px(px(9.))
                        .rounded(px(10.))
                        .border_color(colors.line)
                        .flex_shrink_0()
                        .text_size(px(13. * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .track_focus(&self.detail_control(&format!("details-open-{id}"), cx))
                        .on_key_down(cx.listener({
                            let path = open.clone();
                            move |s, e: &KeyDownEvent, _, cx| {
                                if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                                    s.open_details_folder(&path, cx);
                                    cx.stop_propagation();
                                }
                            }
                        }))
                        .on_click(cx.listener(move |s, _, _, cx| s.open_details_folder(&open, cx))),
                    )
                    .child({
                        let copied = self.details_runtime.copied_tile.as_deref() == Some(id);
                        let copy_label = if copied {
                            self.i18n.section("ui-peli-run-profile", "copied")
                        } else {
                            self.i18n.section("ui-app", "copy")
                        };
                        let tile_id = id.to_owned();
                        button(
                            cx,
                            SharedString::from(format!("details-copy-{id}")),
                            copy_label,
                        )
                        .h_auto()
                        .py(px(5.))
                        .px(px(9.))
                        .rounded(px(10.))
                        .border_color(colors.line)
                        .flex_shrink_0()
                        .text_size(px(13. * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .when(copied, |b| {
                            b.border_color(Hsla::from(rgb(colors.accent)).opacity(0.6))
                                .text_color(rgb(colors.accent))
                        })
                        .debug_selector({
                            let id = id.to_owned();
                            move || format!("details-copy-{id}")
                        })
                        .track_focus(&self.detail_control(&format!("details-copy-{id}"), cx))
                        .on_key_down(cx.listener({
                            let path = copy.clone();
                            let tile_id = tile_id.clone();
                            move |s, e: &KeyDownEvent, _, cx| {
                                if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                                    cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
                                    s.details_runtime.copied_tile = Some(tile_id.clone());
                                    cx.notify();
                                    cx.stop_propagation();
                                }
                            }
                        }))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                            s.details_runtime.copied_tile = Some(tile_id.clone());
                            cx.notify();
                        }))
                    }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{executable_folder, known, upscaler_family};
    #[test]
    fn executable_folder_matches_both_separator_styles() {
        assert_eq!(executable_folder("/games/Game.exe"), Some("/games".into()));
        assert_eq!(
            executable_folder(r"C:\Games\Game.exe"),
            Some(r"C:\Games".into())
        );
        assert_eq!(executable_folder("/Game.exe"), Some("/".into()));
        assert_eq!(executable_folder("Game.exe"), None);
    }
    #[test]
    fn overview_hides_unknowns_and_groups_upscaler_versions_like_the_original() {
        for value in [
            "",
            "Verificando...",
            "Não encontrada",
            "Não identificado",
            "Unknown",
            "—",
            "Not detected",
        ] {
            assert!(!known(value), "{value}");
        }
        assert!(known("Linux Nativo"));
        assert_eq!(upscaler_family("FSR4.1"), "FSR");
        assert_eq!(upscaler_family("XeSS 3"), "XeSS");
        assert_eq!(upscaler_family("DLSS-NR"), "DLSS");
        assert_eq!(upscaler_family("FSRFG"), "FSRFG");
    }
}

/// SelectedGameOverview strips the final component for either Windows or Unix paths.
fn executable_folder(path: &str) -> Option<String> {
    let path = path.trim();
    let split = path.rfind(['/', '\\'])?;
    Some(if split == 0 {
        "/".into()
    } else {
        path[..split].into()
    })
}
