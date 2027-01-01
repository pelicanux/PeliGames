//! GameCopyDialog port: full, reflink, and overlay prefix duplication.
use super::*;
use crate::widgets::input::TextInput;
use gpui::{PathPromptOptions, Subscription, Task};
use peligames_desktop::copies::{CopyKind, CopyOptions, CopyRequest};

#[derive(Default)]
pub struct State {
    pub modal: Option<Modal>,
    pub(crate) task: Option<Task<()>>,
    pub(crate) options_task: Option<Task<()>>,
}

impl State {
    pub fn busy(&self) -> bool {
        self.modal.as_ref().is_some_and(|m| m.busy)
    }

    pub fn is_open(&self) -> bool {
        self.modal.is_some()
    }
}

pub struct Modal {
    pub path: String,
    pub game_name: String,
    pub name_input: Entity<TextInput>,
    pub name_edited: bool,
    pub suppressing_name_sync: bool,
    pub parent: String,
    pub options: Option<CopyOptions>,
    pub kind: CopyKind,
    pub acknowledged: bool,
    pub busy: bool,
    pub cancelling: bool,
    pub progress_message: String,
    pub operation_id: Option<String>,
    pub checking_revision: u64,
    pub error: Option<String>,
    pub focus: FocusHandle,
    pub return_focus: Option<FocusHandle>,
    pub material: crate::widgets::dialog::Material,
    pub _name_sub: Subscription,
}

impl Modal {
    fn economic_kind(&self) -> Option<CopyKind> {
        let options = self.options.as_ref()?;
        if options.reflink {
            Some(CopyKind::Reflink)
        } else if options.overlay {
            Some(CopyKind::Overlay)
        } else {
            None
        }
    }

    fn current_name(&self, cx: &App) -> String {
        self.name_input.read(cx).content.trim().to_string()
    }

    fn can_confirm(&self, cx: &App) -> bool {
        !self.busy
            && self.options.is_some()
            && self.acknowledged
            && !self.current_name(cx).is_empty()
    }
}

impl Shell {
    pub(crate) fn open_copy_dialog(
        &mut self,
        game: &LibraryGame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if game.info.launcher != "PeliGames"
            || self.library_mutation_busy()
            || self.installation_busy
        {
            return;
        }
        let path = game.id().to_string();
        let return_focus = window.focused(cx);
        let focus = cx.focus_handle();
        let initial_name = format!("{} (1)", game.info.name);
        let name_input = cx.new(|cx| {
            let mut input = TextInput::new("", cx);
            input.compact_chrome = true;
            input.set_placeholder("Nome da cópia".into(), cx);
            input.set_max_len(Some(100));
            input.set_content(initial_name, cx);
            input
        });
        let _name_sub = cx.observe(&name_input, |s, _, cx| {
            if let Some(m) = s.library_copy.modal.as_mut() {
                if !m.suppressing_name_sync {
                    m.name_edited = true;
                }
                cx.notify();
            }
        });
        window.focus(&focus);
        self.library_copy.modal = Some(Modal {
            path,
            game_name: game.info.name.clone(),
            name_input,
            name_edited: false,
            suppressing_name_sync: false,
            parent: String::new(),
            options: None,
            kind: CopyKind::Full,
            acknowledged: false,
            busy: false,
            cancelling: false,
            progress_message: String::new(),
            operation_id: None,
            checking_revision: 0,
            error: None,
            focus,
            return_focus,
            material: Default::default(),
            _name_sub,
        });
        self.load_copy_options(None, cx);
        cx.notify();
    }

    pub(crate) fn close_copy_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.library_copy.busy() {
            return;
        }
        self.library_copy.options_task = None;
        if let Some(modal) = self.library_copy.modal.take() {
            if let Some(return_focus) = modal.return_focus {
                window.focus(&return_focus);
            }
            cx.notify();
        }
    }

    fn load_copy_options(&mut self, folder: Option<String>, cx: &mut Context<Self>) {
        let Some(modal) = self.library_copy.modal.as_mut() else {
            return;
        };
        modal.checking_revision += 1;
        let revision = modal.checking_revision;
        let path = modal.path.clone();
        modal.options = None;
        modal.error = None;
        modal.acknowledged = false;
        cx.notify();

        let host = self.services.clone();
        self.library_copy.options_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.game_copy_options(&path, folder.as_deref()) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let Some(modal) = s.library_copy.modal.as_mut() else {
                    return;
                };
                if modal.checking_revision != revision {
                    return;
                }
                match result {
                    Ok(next) => {
                        modal.parent = next.parent.clone();
                        if !modal.name_edited {
                            modal.suppressing_name_sync = true;
                            let suggested = next.suggested_name.clone();
                            modal
                                .name_input
                                .update(cx, |input, cx| input.set_content(suggested, cx));
                            modal.suppressing_name_sync = false;
                        }
                        if modal.kind != CopyKind::Full {
                            modal.kind = if next.reflink {
                                CopyKind::Reflink
                            } else if next.overlay {
                                CopyKind::Overlay
                            } else {
                                CopyKind::Full
                            };
                        }
                        modal.options = Some(next);
                        modal.error = None;
                    }
                    Err(error) => {
                        modal.error = Some(error);
                    }
                }
                cx.notify();
            });
        }));
    }

    fn choose_copy_folder(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.library_copy.modal.as_ref() else {
            return;
        };
        if modal.busy || modal.options.is_none() {
            return;
        }
        let picker = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: false,
            directories: true,
            multiple: false,
            accept_label: None,
            title: Some("Pasta para a cópia".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picker.await
                && let Some(folder) = paths.into_iter().next()
            {
                let folder = folder.to_string_lossy().into_owned();
                let _ = this.update(cx, |s, cx| {
                    s.load_copy_options(Some(folder), cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn start_game_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(modal) = self.library_copy.modal.as_mut() else {
            return;
        };
        let name = modal.current_name(cx);
        let Some(options) = modal.options.clone() else {
            return;
        };
        if modal.busy || name.is_empty() || !modal.acknowledged {
            return;
        }
        let _ = options;
        let op_id = peligames_desktop::copies::new_copy_id();
        let request = CopyRequest {
            path: modal.path.clone(),
            name: name.clone(),
            parent: modal.parent.clone(),
            kind: modal.kind,
            acknowledged: modal.acknowledged,
        };
        modal.busy = true;
        modal.cancelling = false;
        modal.error = None;
        modal.progress_message = "Preparando a cópia…".into();
        modal.operation_id = Some(op_id.clone());
        cx.notify();

        let host = self.services.clone();
        let window_handle = window.window_handle();
        let weak_copy = cx.entity().downgrade();
        self.library_copy.task = Some(cx.spawn(async move |this, cx| {
            let progress_tx = this.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    host.duplicate_peligames_game(request, op_id, |_msg| {
                        let _ = progress_tx;
                    })
                })
                .await;
            let _ = window_handle.update(cx, |_, window, cx| {
                let _ = weak_copy.update(cx, |s, cx| {
                    match result {
                        Ok(created) => {
                            let return_focus =
                                s.library_copy.modal.take().and_then(|m| m.return_focus);
                            s.message =
                                Some(format!("{} foi adicionada à biblioteca.", created.name));
                            s.rescan_library(cx);
                            if let Some(focus) = return_focus {
                                window.focus(&focus);
                            }
                        }
                        Err(error) => {
                            if let Some(m) = s.library_copy.modal.as_mut() {
                                m.busy = false;
                                m.cancelling = false;
                                m.progress_message.clear();
                                m.operation_id = None;
                                m.error = Some(error);
                            }
                        }
                    }
                    cx.notify();
                });
            });
        }));
    }

    fn cancel_running_copy(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.library_copy.modal.as_mut() else {
            return;
        };
        if !modal.busy || modal.cancelling {
            return;
        }
        let Some(op_id) = modal.operation_id.clone() else {
            return;
        };
        modal.cancelling = true;
        cx.notify();
        if let Err(error) = self.services.cancel_game_copy(&op_id)
            && let Some(m) = self.library_copy.modal.as_mut()
        {
            m.error = Some(error);
            m.cancelling = false;
            cx.notify();
        }
    }

    pub(crate) fn game_copy_layer(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use crate::widgets::dialog::form;

        let modal = self.library_copy.modal.as_ref()?;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let busy = modal.busy;
        let cancelling = modal.cancelling;
        let kind = modal.kind;
        let acknowledged = modal.acknowledged;
        let can_confirm = modal.can_confirm(cx);
        let has_options = modal.options.is_some();
        let economic = modal.economic_kind();
        let current_name = modal.current_name(cx);
        let external = modal
            .options
            .as_ref()
            .and_then(|o| o.shared_game_directory.clone());

        let destination_preview = if modal.parent.is_empty() {
            "Verificando destino…".into()
        } else {
            format!("{}/{}", modal.parent, current_name)
        };

        let explanation = if external.is_some() {
            if kind == CopyKind::Overlay {
                "O prefixo original ficará reservado como base. As alterações de cada prefixo serão separadas, mas a pasta externa do jogo será compartilhada. Não mova nem apague a base ou a pasta do jogo."
            } else {
                "O novo prefixo será independente do original. Ambos usarão a mesma pasta externa do jogo: alterações feitas nessa pasta serão vistas por todas as instâncias. Apagar a cópia pelo PeliGames não apaga o jogo externo."
            }
        } else {
            match kind {
                CopyKind::Overlay => {
                    "A instalação original ficará reservada como base, sem poder ser executada ou alterada pelo PeliGames. Cada cópia guarda suas próprias alterações; removê-la não afeta as demais. Ao remover o último overlay, a base volta a ficar disponível."
                }
                CopyKind::Reflink => {
                    "A cópia será independente e compartilhará espaço até os arquivos serem alterados. A instalação original continuará disponível e poderá ser removida sem afetar a cópia."
                }
                CopyKind::Full => {
                    "O jogo e o prefixo serão copiados por completo. A cópia será independente e a instalação original continuará disponível."
                }
            }
        };

        let radio_card = |id: &'static str, selected: bool, title: String, subtitle: String| {
            let border = if selected {
                Hsla::from(rgb(colors.accent)).opacity(0.65)
            } else {
                Hsla::from(rgb(0xa0b1cc)).opacity(0.18)
            };
            let bg: Hsla = if selected {
                Hsla::from(rgb(colors.accent)).opacity(0.10)
            } else {
                colors.card2.into()
            };
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .relative()
                .min_w_0()
                .p(px(12.))
                .pl(px(38.))
                .rounded(px(12.))
                .border_1()
                .border_color(border)
                .bg(bg)
                .flex()
                .flex_col()
                .gap(px(4.))
                .when(busy, |d| d.opacity(0.55))
                .when(!busy, |d| d.cursor_pointer())
                .child(
                    div()
                        .absolute()
                        .top(px(16.))
                        .left(px(13.))
                        .size(px(13.))
                        .rounded_full()
                        .border_color(if selected {
                            rgb(colors.accent)
                        } else {
                            rgb(colors.muted)
                        })
                        .border_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(selected, |d| {
                            d.child(div().size(px(7.)).rounded_full().bg(rgb(colors.accent)))
                        }),
                )
                .child(
                    div()
                        .text_size(px(13. * scale))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(colors.text))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(11.5 * scale))
                        .line_height(px(16. * scale))
                        .text_color(rgb(colors.muted))
                        .child(subtitle),
                )
        };

        let body = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(12.5 * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(colors.text))
                            .child("Nome da cópia"),
                    )
                    .child(
                        div()
                            .id("game-copy-name")
                            .debug_selector(|| "game-copy-name".into())
                            .flex()
                            .items_center()
                            .min_h(px(40.))
                            .px(px(12.))
                            .rounded(px(12.))
                            .border_1()
                            .border_color(rgba(0xa0b1cc33))
                            .bg(rgba(0xa0b1cc0d))
                            .when(busy, |d| d.opacity(0.55))
                            .child(modal.name_input.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .p(px(10.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgba(0xa0b1cc26))
                    .bg(colors.card2)
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(11.5 * scale))
                                    .text_color(rgb(colors.muted))
                                    .child("Salvar em"),
                            )
                            .child(
                                div()
                                    .text_size(px(12. * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(colors.text))
                                    .truncate()
                                    .child(destination_preview),
                            ),
                    )
                    .child(
                        div()
                            .id("game-copy-choose-folder")
                            .debug_selector(|| "game-copy-choose-folder".into())
                            .px(px(10.))
                            .py(px(6.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(rgba(0xa0b1cc38))
                            .bg(colors.card)
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(colors.text))
                            .when(busy || !has_options, |d| d.opacity(0.45))
                            .when(!busy && has_options, |d| {
                                d.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                                    s.choose_copy_folder(cx);
                                }))
                            })
                            .child(
                                icons::icon(cx, "folder")
                                    .size(px(14.))
                                    .text_color(rgb(colors.text)),
                            )
                            .child("Alterar pasta"),
                    ),
            )
            .when_some(external.clone(), |col, shared_dir| {
                col.child(
                    div()
                        .p(px(10.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Hsla::from(rgb(0xf59e0b)).opacity(0.35))
                        .bg(Hsla::from(rgb(0xf59e0b)).opacity(0.08))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(12.5 * scale))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(colors.text))
                                .child("Copiar apenas o prefixo"),
                        )
                        .child(
                            div()
                                .text_size(px(12. * scale))
                                .line_height(px(17. * scale))
                                .text_color(rgb(colors.muted))
                                .child("O jogo está em outra pasta. Cada cópia terá seu próprio ambiente Windows e usará o mesmo executável. Os arquivos da pasta do jogo, inclusive configurações e logs salvos nela, serão compartilhados."),
                        )
                        .child(
                            div()
                                .text_size(px(11. * scale))
                                .text_color(rgb(colors.text))
                                .truncate()
                                .child(shared_dir),
                        ),
                )
            })
            .when_some(modal.options.as_ref(), |col, opts| {
                col.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(
                                    radio_card(
                                        "game-copy-method-full",
                                        kind == CopyKind::Full,
                                        if external.is_some() {
                                            "Cópia completa do prefixo".into()
                                        } else {
                                            "Cópia completa".into()
                                        },
                                        if external.is_some() {
                                            "Copia todos os arquivos do prefixo. A pasta externa do jogo não será copiada.".into()
                                        } else {
                                            "Jogo e prefixo independentes. Ocupa o espaço de uma cópia completa.".into()
                                        },
                                    )
                                    .when(!busy, |d| {
                                        d.on_click(cx.listener(|s, _, _, cx| {
                                            if let Some(m) = s.library_copy.modal.as_mut() {
                                                m.kind = CopyKind::Full;
                                                m.acknowledged = false;
                                                cx.notify();
                                            }
                                        }))
                                    }),
                                )
                                .when_some(economic, |row, eco| {
                                    row.child(
                                        radio_card(
                                            "game-copy-method-economic",
                                            kind == eco,
                                            if eco == CopyKind::Reflink {
                                                "Cópia com reflink".into()
                                            } else {
                                                "Cópia com overlay".into()
                                            },
                                            if eco == CopyKind::Reflink {
                                                "Prefixo independente, compartilha espaço até os arquivos serem alterados.".into()
                                            } else {
                                                "Economiza espaço. Depende da instalação original no mesmo local. Não mova nem apague a pasta original.".into()
                                            },
                                        )
                                        .when(!busy, |d| {
                                            d.on_click(cx.listener(move |s, _, _, cx| {
                                                if let Some(m) = s.library_copy.modal.as_mut() {
                                                    m.kind = eco;
                                                    m.acknowledged = false;
                                                    cx.notify();
                                                }
                                            }))
                                        }),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(11.5 * scale))
                                .text_color(rgb(colors.muted))
                                .child(format!(
                                    "{}: {}{}",
                                    if external.is_some() {
                                        "Destino do prefixo"
                                    } else {
                                        "Destino"
                                    },
                                    opts.filesystem,
                                    if economic.is_none() {
                                        " · Sem suporte a cópia econômica"
                                    } else {
                                        ""
                                    }
                                )),
                        ),
                )
            })
            .child(
                div()
                    .p(px(12.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgba(0xa0b1cc26))
                    .bg(colors.card2)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .line_height(px(17. * scale))
                            .text_color(rgb(colors.muted))
                            .child(explanation),
                    )
                    .when(kind == CopyKind::Overlay, |box_div| {
                        box_div.child(
                            div()
                                .text_size(px(12. * scale))
                                .line_height(px(17. * scale))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(colors.text))
                                .child("A pasta original será a base das cópias. Não mova, apague nem altere essa pasta fora do PeliGames."),
                        )
                    })
                    .child(
                        div()
                            .id("game-copy-ack")
                            .debug_selector(|| "game-copy-ack".into())
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .pt(px(4.))
                            .when(busy || !has_options, |d| d.opacity(0.5))
                            .when(!busy && has_options, |d| {
                                d.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                                    if let Some(m) = s.library_copy.modal.as_mut() {
                                        m.acknowledged = !m.acknowledged;
                                        cx.notify();
                                    }
                                }))
                            })
                            .child(
                                div()
                                    .size(px(17.))
                                    .flex_shrink_0()
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(if acknowledged {
                                        rgb(colors.accent)
                                    } else {
                                        rgb(colors.muted)
                                    })
                                    .bg(if acknowledged {
                                        rgb(colors.accent)
                                    } else {
                                        rgba(0x00000000).into()
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(acknowledged, |c| {
                                        c.child(
                                            icons::icon(cx, "check")
                                                .size(px(11.))
                                                .text_color(rgb(0x08101c)),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5 * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(colors.text))
                                    .child("Li e entendi como esta cópia funciona."),
                            ),
                    ),
            )
            .when(!has_options && modal.error.is_none(), |col| {
                col.child(
                    div()
                        .text_size(px(12. * scale))
                        .text_color(rgb(colors.muted))
                        .child("Verificando o disco e os métodos disponíveis…"),
                )
            })
            .when(busy, |col| {
                col.child(
                    div()
                        .p(px(10.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Hsla::from(rgb(colors.accent)).opacity(0.35))
                        .bg(Hsla::from(rgb(colors.accent)).opacity(0.08))
                        .text_size(px(12.5 * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(colors.text))
                        .child(if cancelling {
                            "Cancelando e removendo a cópia incompleta…".into()
                        } else {
                            modal.progress_message.clone()
                        }),
                )
            })
            .when_some(modal.error.clone(), |col, error| {
                col.child(
                    div()
                        .id("game-copy-error")
                        .debug_selector(|| "game-copy-error".into())
                        .p(px(10.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(Hsla::from(rgb(0xf87171)).opacity(0.4))
                        .bg(Hsla::from(rgb(0xef4444)).opacity(0.12))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12. * scale))
                                .text_color(rgb(0xfca5a5))
                                .child(error),
                        )
                        .when(!has_options, |row| {
                            row.child(
                                div()
                                    .id("game-copy-retry")
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(6.))
                                    .bg(rgba(0xffffff18))
                                    .text_size(px(12. * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(colors.text))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.load_copy_options(None, cx);
                                    }))
                                    .child("Tentar novamente"),
                            )
                        }),
                )
            });

        let cancel = if cancelling {
            "Cancelando…"
        } else if busy {
            "Cancelar cópia"
        } else {
            "Cancelar"
        };
        let footer =
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(8.))
                .child(
                    form::action(cx, "game-copy-cancel", "", cancel.into(), false, cancelling)
                        .when(!cancelling, |d| {
                            d.on_click(cx.listener(move |s, _, w, cx| {
                                if busy {
                                    s.cancel_running_copy(cx);
                                } else {
                                    s.close_copy_dialog(w, cx);
                                }
                            }))
                        }),
                )
                .child(
                    form::action(
                        cx,
                        "game-copy-confirm",
                        "library-copy",
                        if busy { "Copiando…" } else { "Criar cópia" }.into(),
                        true,
                        !can_confirm,
                    )
                    .when(can_confirm, |d| {
                        d.on_click(cx.listener(|s, _, w, cx| s.start_game_copy(w, cx)))
                    }),
                );

        let top = px(crate::screens::titlebar::height(cx));
        Some(form::modal_with_width(
            cx,
            form::Frame {
                id: "game-copy-dialog",
                close_id: "game-copy-close",
                icon: "library-copy",
                top,
                title: format!("Criar cópia · {}", modal.game_name),
                focus: &modal.focus,
                material: &modal.material,
                busy,
                scroll_body: true,
            },
            body,
            footer,
            Self::close_copy_dialog,
            px(600.),
        ))
    }
}
