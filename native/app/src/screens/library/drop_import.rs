//! Drag-and-drop import dialog (`DropImportDialog`) handling dropped installers, game folders,
//! and mod archives (`install` / `add` / `mod`).
use crate::{
    navigation::Route,
    state::Shell,
    widgets::{button, dialog, icons::icon, input::TextInput, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::installation::{game_title, DropImportMode, DroppedExecutableCandidate};
use crate::screens::installation;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DropStep {
    Choice,
    Name,
    Executables,
}

pub struct DropImportState {
    pub path: PathBuf,
    pub mode: DropImportMode,
    pub step: DropStep,
    pub name: Entity<TextInput>,
    pub candidates: Vec<DroppedExecutableCandidate>,
    pub loading: bool,
    pub error: Option<String>,
    pub focus: FocusHandle,
    pub material: dialog::Material,
}

fn looks_like_archive(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    [
        ".zip", ".7z", ".rar", ".tar.gz", ".tgz", ".tar.xz", ".tar.zst",
    ]
    .iter()
    .any(|ext| name.ends_with(ext))
}

impl Shell {
    pub fn handle_external_drop(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = paths.paths().iter().find(|p| p.exists()).cloned() else {
            return;
        };
        self.open_dropped_path(path, window, cx);
    }

    pub(crate) fn open_dropped_path(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !path.exists() {
            return;
        }
        let suggested = match path.is_dir() {
            true => game_title::from_folder(&path),
            false => game_title::from_path(&path, true),
        };
        let name = cx.new(|cx| {
            let mut input = TextInput::new("Nome do jogo", cx);
            input.set_content(suggested, cx);
            input
        });
        let focus = cx.focus_handle();
        window.focus(&focus);
        self.drop_import = Some(DropImportState {
            path,
            mode: DropImportMode::Install,
            step: DropStep::Choice,
            name,
            candidates: Vec::new(),
            loading: false,
            error: None,
            focus,
            material: dialog::Material::default(),
        });
        cx.notify();
    }

    pub fn close_drop_import(&mut self, cx: &mut Context<Self>) {
        self.drop_import = None;
        cx.notify();
    }

    fn inspect_dropped_candidates(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.drop_import.as_mut() else {
            return;
        };
        state.loading = true;
        state.error = None;
        state.candidates.clear();
        let path = state.path.clone();
        let mode = state.mode;
        let custom_name = state.name.read(cx).content.trim().to_string();
        let service = self.services.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.inspect_dropped_path(&path, &custom_name, mode) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let Some(state) = s.drop_import.as_mut() else {
                    return;
                };
                state.loading = false;
                match result {
                    Ok(candidates) => state.candidates = candidates,
                    Err(error) => state.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_dropped_candidate(
        &mut self,
        candidate: DroppedExecutableCandidate,
        cx: &mut Context<Self>,
    ) {
        if self.installation_panel_closing() {
            return;
        }
        let Some(state) = self.drop_import.take() else {
            return;
        };
        let custom_name = state.name.read(cx).content.trim().to_string();
        let title =
            game_title::from_path(Path::new(&candidate.path), state.mode == DropImportMode::Install);
        self.game_suggestions
            .update(cx, |state, _| state.know_executable(&candidate.path, title.clone()));
        let final_name = if custom_name.is_empty() { title } else { custom_name };
        self.open_installation_panel(Some(match state.mode {
            DropImportMode::Add => installation::Action::Add,
            DropImportMode::Install => installation::Action::Install,
        }));
        self.game_name
            .update(cx, |input, cx| input.set_content(final_name, cx));
        self.game_path
            .update(cx, |input, cx| input.set_content(candidate.path, cx));
        self.refresh_installation_runners(cx);
        self.choose_default_folder(cx);
        cx.notify();
    }

    pub(crate) fn drop_import_layer(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.drop_import.as_ref()?;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let step = state.step;
        let mode = state.mode;
        let is_archive = looks_like_archive(&state.path);
        let path_display = state.path.to_string_lossy().into_owned();
        let focus = state.focus.clone();

        let title_text = match step {
            DropStep::Choice => "O que deseja fazer com este item?".to_string(),
            DropStep::Name => "Nome do jogo".to_string(),
            DropStep::Executables => {
                if mode == DropImportMode::Install {
                    "Escolher instalador".to_string()
                } else {
                    "Escolher executável do jogo".to_string()
                }
            }
        };

        let body: AnyElement = match step {
            DropStep::Choice => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .p(px(10.))
                        .rounded(px(10.))
                        .bg(rgba(0xffffff08))
                        .border_1()
                        .border_color(colors.line)
                        .text_size(px(12. * scale))
                        .text_color(rgb(colors.muted))
                        .child(path_display),
                )
                .children([
                    (
                        "drop-choice-install",
                        "Instalar jogo (executar instalador)",
                        "Abre o fluxo de instalação em um novo prefixo gerenciado.",
                        false,
                    ),
                    (
                        "drop-choice-add",
                        "Adicionar jogo já instalado",
                        "Seleciona o executável e registra direto na biblioteca.",
                        false,
                    ),
                    (
                        "drop-choice-mod",
                        if is_archive {
                            "Instalar mod / complemento (arquivo compactado)"
                        } else {
                            "Abrir Addons e Mods"
                        },
                        "Ir para o Addon Hub para gerenciar mods e complementos.",
                        true,
                    ),
                ]
                .into_iter()
                .map(|(id, heading, desc, is_mod)| {
                    div()
                        .id(id)
                        .debug_selector(move || id.into())
                        .p(px(12.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(colors.line)
                        .bg(rgba(0xffffff08))
                        .hover(|s| s.bg(Hsla::from(rgb(colors.accent)).opacity(0.14)))
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .text_size(px(13.5 * scale))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(heading),
                        )
                        .child(
                            div()
                                .text_size(px(12. * scale))
                                .text_color(rgb(colors.muted))
                                .child(desc),
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if is_mod {
                                let dropped = s
                                    .drop_import
                                    .take()
                                    .map(|d| d.path.to_string_lossy().into_owned());
                                if let Some(p) = dropped {
                                    s.message = Some(format!(
                                        "Item selecionado para mods/complementos: {p}"
                                    ));
                                }
                                s.navigate(Route::AddonHub, cx);
                                return;
                            }
                            if let Some(d) = s.drop_import.as_mut() {
                                d.mode = if id == "drop-choice-install" {
                                    DropImportMode::Install
                                } else {
                                    DropImportMode::Add
                                };
                                d.step = DropStep::Name;
                                d.error = None;
                                cx.notify();
                            }
                        }))
                }))
                .into_any_element(),
            DropStep::Name => div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .text_size(px(12.5 * scale))
                        .text_color(rgb(colors.muted))
                        .child("Usaremos esse nome para priorizar os executáveis encontrados na pasta."),
                )
                .child(
                    div()
                        .id("drop-name-field")
                        .min_h(px(40.))
                        .px(px(12.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(colors.line)
                        .bg(rgba(0xffffff0a))
                        .flex()
                        .items_center()
                        .child(state.name.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            button(cx, "drop-name-back", "Voltar")
                                .debug_selector(|| "drop-name-back".into())
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if let Some(d) = s.drop_import.as_mut() {
                                        d.step = DropStep::Choice;
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(
                            button(cx, "drop-name-next", "Procurar executáveis")
                                .debug_selector(|| "drop-name-next".into())
                                .bg(rgba(0xf9731633))
                                .border_color(rgba(0xf9731666))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if let Some(d) = s.drop_import.as_mut() {
                                        d.step = DropStep::Executables;
                                    }
                                    s.inspect_dropped_candidates(cx);
                                })),
                        ),
                )
                .into_any_element(),
            DropStep::Executables => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .when(state.loading, |d| {
                    d.child(
                        div()
                            .text_size(px(12.5 * scale))
                            .text_color(rgb(colors.muted))
                            .child("Procurando executáveis compatíveis…"),
                    )
                })
                .when_some(state.error.clone(), |d, err| {
                    d.child(
                        div()
                            .p(px(10.))
                            .rounded(px(10.))
                            .bg(rgba(0xef44441a))
                            .border_1()
                            .border_color(rgba(0xef444455))
                            .text_size(px(12. * scale))
                            .text_color(rgb(0xfca5a5))
                            .child(err),
                    )
                })
                .child(
                    div()
                        .id("drop-candidates-list")
                        .max_h(px(260.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .children(state.candidates.iter().enumerate().map(|(i, item)| {
                            let chosen = item.clone();
                            div()
                                .id(SharedString::from(format!("drop-candidate-{i}")))
                                .debug_selector(move || format!("drop-candidate-{i}"))
                                .px(px(12.))
                                .py(px(9.))
                                .rounded(px(10.))
                                .border_1()
                                .border_color(colors.line)
                                .bg(rgba(0xffffff08))
                                .hover(|s| s.bg(Hsla::from(rgb(colors.accent)).opacity(0.14)))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(12.5 * scale))
                                        .child(item.label.clone()),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .px(px(7.))
                                        .py(px(2.))
                                        .rounded(px(6.))
                                        .bg(rgba(0xffffff14))
                                        .text_size(px(11. * scale))
                                        .child(item.kind.clone()),
                                )
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.apply_dropped_candidate(chosen.clone(), cx);
                                }))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_start()
                        .child(
                            button(cx, "drop-exe-back", "Voltar")
                                .debug_selector(|| "drop-exe-back".into())
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if let Some(d) = s.drop_import.as_mut() {
                                        d.step = DropStep::Name;
                                        d.error = None;
                                        cx.notify();
                                    }
                                })),
                        ),
                )
                .into_any_element(),
        };

        Some(
            div()
                .id("drop-import-backdrop")
                .debug_selector(|| "drop-import-backdrop".into())
                .absolute()
                .top(px(crate::screens::titlebar::height(cx) + 6.))
                .bottom_0()
                .left_0()
                .right_0()
                .occlude()
                .bg(rgba(0x00000090)).backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.close_drop_import(cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .id("drop-import-dialog")
                        .debug_selector(|| "drop-import-dialog".into())
                        .relative()
                        .overflow_hidden()
                        .w(px(520.))
                        .max_w(relative(0.92))
                        .p(px(22.))
                        .rounded(px(20.))
                        .border_1()
                        .border_color(colors.line)
                        .text_color(rgb(colors.text))
                        .track_focus(&focus)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _, _, cx| cx.stop_propagation()),
                        )
                        .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                            if e.keystroke.key == "escape" {
                                s.close_drop_import(cx);
                                cx.stop_propagation();
                            }
                        }))
                        .child(state.material.layer(colors))
                        .child(
                            div()
                                .relative()
                                .flex()
                                .flex_col()
                                .gap(px(14.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(10.))
                                        .child(div().flex_1().min_w_0().child(dialog::title(
                                            title_text,
                                            scale,
                                            colors.accent,
                                        )))
                                        .child(
                                            button(
                                                cx,
                                                "drop-import-close",
                                                icon(cx, "close").size(px(15.)),
                                            )
                                            .debug_selector(|| "drop-import-close".into())
                                            .flex_shrink_0()
                                            .size(px(30.))
                                            .p_0()
                                            .rounded_full()
                                            .on_click(
                                                cx.listener(|s, _, _, cx| s.close_drop_import(cx)),
                                            ),
                                        ),
                                )
                                .child(body),
                        ),
                )
                .into_any_element(),
        )
    }
}
