//! PeliRunInstructions: the exported command for each launcher, with copy and refresh.
//! The same view is shown in the popup and inside an add-on panel.
use super::super::settings_state::details_mini_btn;
use crate::widgets::{icons::icon, input::TextInput, *};
use gpui::{prelude::*, *};
use peligames_desktop::{
    DesktopServices,
    details_settings::PeliRunExport,
    library::{LibraryGame, Sources},
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Steam,
    Heroic,
    Lutris,
    Outro,
}

impl Target {
    const ALL: [Self; 4] = [Self::Steam, Self::Heroic, Self::Lutris, Self::Outro];

    fn from_launcher(launcher: &str) -> Self {
        match launcher {
            "Steam" => Self::Steam,
            "Heroic" => Self::Heroic,
            "Lutris" => Self::Lutris,
            _ => Self::Outro,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Heroic => "Heroic",
            Self::Lutris => "Lutris",
            Self::Outro => "Outro",
        }
    }

    fn route(self) -> &'static str {
        match self {
            Self::Steam => "steam_destination",
            Self::Heroic => "heroic_destination",
            Self::Lutris => "lutris_destination",
            Self::Outro => {
                "use_the_launcher_s_wrapper_or_command_prefix_setting_it_must_pass_the_complete_game_comm"
            }
        }
    }

    /// Label key, field key and value of what this launcher asks for.
    fn fields(self, export: &PeliRunExport) -> Vec<(&'static str, &'static str, String)> {
        match self {
            Self::Heroic => vec![
                ("executable", "binary", export.executable.clone()),
                ("wrapper_arguments", "args", export.arguments.clone()),
            ],
            Self::Steam => vec![("command", "line", format!("{} %command%", export.line))],
            Self::Lutris | Self::Outro => vec![("command", "line", export.line.clone())],
        }
    }
}

/// What is needed to export the profile of one game, now or on refresh.
#[derive(Clone)]
pub(super) struct Request {
    pub host: DesktopServices,
    pub sources: Sources,
    pub game: LibraryGame,
}

impl Request {
    pub fn export(&self) -> Result<PeliRunExport, String> {
        self.host.export_pelirun_profile(&self.sources, &self.game)
    }
}

/// The profile could not be refreshed. The previous command stays on screen.
pub(super) struct RefreshFailed(pub String);

struct Field {
    label: &'static str,
    key: &'static str,
    value: String,
    input: Entity<TextInput>,
}

pub(super) struct Instructions {
    request: Request,
    texts: BTreeMap<String, String>,
    /// Inside a panel a line separates it from the controls above.
    inline: bool,
    pub(super) export: PeliRunExport,
    pub(super) target: Target,
    fields: Vec<Field>,
    /// `target:field` of the last copied value.
    pub(super) copied: Option<String>,
    help_open: bool,
    busy: bool,
}

impl EventEmitter<RefreshFailed> for Instructions {}

impl Instructions {
    pub fn new(
        request: Request,
        export: PeliRunExport,
        texts: BTreeMap<String, String>,
        inline: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            target: Target::from_launcher(&request.game.info.launcher),
            request,
            texts,
            inline,
            export,
            fields: Vec::new(),
            copied: None,
            help_open: false,
            busy: false,
        };
        view.rebuild_fields(cx);
        view
    }

    fn text(&self, key: &str) -> String {
        self.texts.get(key).cloned().unwrap_or_else(|| key.into())
    }

    fn rebuild_fields(&mut self, cx: &mut Context<Self>) {
        let scale = palette(cx).text_scale;
        self.fields = self
            .target
            .fields(&self.export)
            .into_iter()
            .map(|(label, key, value)| {
                let content = value.clone();
                let input = cx.new(|cx| {
                    let mut input = TextInput::new("", cx);
                    input.compact_chrome = true;
                    input.compact_font_family = typography::CODE.into();
                    input.compact_font_size = 12. * scale;
                    input.read_only = true;
                    input.enable_tab_stop();
                    input.set_content(content, cx);
                    input
                });
                Field { label, key, value, input }
            })
            .collect();
    }

    fn select(&mut self, target: Target, cx: &mut Context<Self>) {
        if self.target != target {
            self.target = target;
            self.rebuild_fields(cx);
            cx.notify();
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        cx.notify();
        let request = self.request.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { request.export() })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match result {
                    Ok(export) => {
                        view.export = export;
                        view.copied = None;
                        view.rebuild_fields(cx);
                    }
                    Err(error) => cx.emit(RefreshFailed(error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn render_header(&self, cx: &mut Context<Self>) -> Div {
        let colors = palette(cx);
        let label = self.text("refresh_command");
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icon(cx, "check").size(px(16.)).text_color(rgb(colors.accent)))
                    .child(
                        div()
                            .text_size(px(13. * colors.text_scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.text("command_ready")),
                    ),
            )
            .child(
                details_mini_btn(
                    cx,
                    "pelirun-refresh",
                    icon(cx, "repair").size(px(15.)),
                    false,
                    self.busy,
                )
                .debug_selector(|| "pelirun-refresh".into())
                .h(px(28.))
                .px(px(5.))
                .focusable()
                .tab_index(0)
                .tooltip(move |_, cx| cx.new(|_| crate::screens::hub::Tip(label.clone())).into())
                .when(!self.busy, |button| {
                    button.on_click(cx.listener(|view, _, _, cx| view.refresh(cx)))
                }),
            )
    }

    fn render_targets(&self, cx: &mut Context<Self>) -> Div {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(Target::ALL.map(|target| {
                let id = format!("pelirun-target-{}", target.id());
                let label = match target {
                    Target::Outro => self.text("other_launcher"),
                    _ => target.id().into(),
                };
                details_mini_btn(cx, SharedString::from(id.clone()), label, false, false)
                    .debug_selector(move || id.clone())
                    .text_size(px(12. * colors.text_scale))
                    .when(target == self.target, |button| {
                        button
                            .bg(accent.opacity(0.18))
                            .border_color(accent.opacity(0.5))
                    })
                    .focusable()
                    .tab_index(0)
                    .on_click(cx.listener(move |view, _, _, cx| view.select(target, cx)))
            }))
    }

    fn render_field(&self, field: &Field, cx: &mut Context<Self>) -> Div {
        let colors = palette(cx);
        let copied_key = format!("{}:{}", self.target.id(), field.key);
        let copied = self.copied.as_ref() == Some(&copied_key);
        let id = format!("pelirun-copy-{}", field.key);
        let input_id = format!("pelirun-field-{}", field.key);
        let value = field.value.clone();
        let label = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(icon(cx, "library-copy").size(px(15.)))
            .child(self.text(if copied { "copied" } else { "copy" }));
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_size(px(12. * colors.text_scale))
            .child(self.text(field.label))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w_0()
                    .child(
                        div()
                            .debug_selector(move || input_id.clone())
                            .flex_1()
                            .min_w_0()
                            .px(px(10.))
                            .py(px(9.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(colors.line)
                            .bg(rgba(0x00000033))
                            .child(field.input.clone()),
                    )
                    .child(
                        details_mini_btn(cx, SharedString::from(id.clone()), label, false, false)
                            .debug_selector(move || id.clone())
                            .focusable()
                            .tab_index(0)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
                                view.copied = Some(copied_key.clone());
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_help(&self, cx: &mut Context<Self>) -> Div {
        let colors = palette(cx);
        let chevron = if self.help_open { "chevronUp" } else { "chevronDown" };
        div()
            .pt(px(10.))
            .border_t_1()
            .border_color(colors.line)
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .id("pelirun-compat-toggle")
                    .debug_selector(|| "pelirun-compat-toggle".into())
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .focusable()
                    .tab_index(0)
                    .child(icon(cx, chevron).size(px(12.)).text_color(rgb(colors.muted)))
                    .child(self.text("compatibility_details"))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.help_open = !view.help_open;
                        cx.notify();
                    })),
            )
            .when(self.help_open, |help| {
                help.child(self.text(
                    "set_up_once_then_save_changes_in_peligames_and_relaunch_the_game_this_does_not_automatic",
                ))
                .child(self.text(
                    "flatpak_the_launcher_needs_access_to_pelirun_its_profile_and_the_game_s_components_no_pe",
                ))
            })
    }
}

impl Render for Instructions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = palette(cx);
        let fields: Vec<_> = self
            .fields
            .iter()
            .map(|field| self.render_field(field, cx))
            .collect();
        let note = |text: String| {
            div()
                .text_size(px(12. * colors.text_scale))
                .line_height(relative(1.5))
                .text_color(rgb(colors.muted))
                .child(text)
        };
        div()
            .debug_selector(|| "pelirun-instructions".into())
            .w_full()
            .min_w_0()
            .when(self.inline, |view| {
                view.py(px(16.)).border_t_1().border_color(colors.line)
            })
            .font_family(typography::BODY)
            .text_color(rgb(colors.text))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.render_header(cx))
            .child(self.render_targets(cx))
            .child(note(self.text(self.target.route())))
            .children(fields)
            .child(note(self.text("setup_once")))
            .child(
                self.render_help(cx)
                    .text_size(px(12. * colors.text_scale))
                    .line_height(relative(1.5))
                    .text_color(rgb(colors.muted)),
            )
    }
}
