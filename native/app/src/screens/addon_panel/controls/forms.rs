//! Interactive form controls: select, switch, shortcut, button, input, check, radio, picker, progress, link, text, path.
use super::*;

impl Panel {
    pub(super) fn render_form_control(
        &mut self,
        control: Control,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        match control {
            Control::Link { label, url } => {
                let accent = Hsla::from(rgb(p.accent));
                let selector_id = format!("native-link-{url}");
                div()
                    .id(SharedString::from(selector_id.clone()))
                    .debug_selector(move || selector_id.clone())
                    .h(px(34.))
                    .px_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(accent.opacity(0.28))
                    .bg(accent.opacity(0.09))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(p.accent))
                    .cursor_pointer()
                    .hover(move |d| d.bg(accent.opacity(0.18)).border_color(accent.opacity(0.55)))
                    .child(div().underline().child(label))
                    .child(icon(cx, "hub-externallink").size(px(13.)).text_color(rgb(p.accent)))
                    .on_click(move |_, _, cx| cx.open_url(&url))
                    .into_any_element()
            }
            Control::Text { label, text } => div()
                .py(px(6.))
                .min_w_0()
                .text_size(px(12.5))
                .line_height(relative(1.55))
                .when(!label.is_empty(), |d| {
                    d.child(div().font_weight(FontWeight::SEMIBOLD).child(label))
                })
                .child(div().text_color(rgb(p.muted)).child(text))
                .into_any_element(),
            Control::FolderButton { label, path } => button_frame(cx, SharedString::from(format!("native-open-folder-{}", path.display())))
                .child(icon(cx, "folder").size(px(14.)))
                .child(label)
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Err(error) = s.host.open_game_folder(&path.to_string_lossy()) {
                        s.error = Some(error);
                        cx.notify();
                    }
                }))
                .into_any_element(),
            Control::Path { label, path } => {
                let host = self.host.clone();
                let copy = path.to_string_lossy().into_owned();
                div()
                    .py(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .when(!label.is_empty(), |d| d.child(label))
                    .child(
                        div()
                            .id(SharedString::from(format!("native-path-{copy}")))
                            .cursor_pointer()
                            .hover(|d| d.text_color(rgb(p.accent)))
                            .child(copy.clone())
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if let Err(error) = host.open_game_folder(&copy) {
                                    s.error = Some(error);
                                    cx.notify();
                                }
                            })),
                    )
                    .into_any_element()
            }
            Control::Select { id, label, value, choices, enabled } => {
                self.render_select(id, label, value, choices, enabled, SelectWidth::Field, cx)
            }
            Control::Switch { appearance, id, label, hint, enabled, checked, on, off } => {
                self.render_switch(appearance, id, label, hint, enabled, checked, on, off, cx)
            }
            Control::Shortcut { id, label, value, enabled } => {
                self.render_shortcut(id, label, value, None, enabled, cx)
            }
            Control::Range { id, value, min, max, step, unit, preview } => {
                self.render_range(super::range::Range { id, value, min, max, step, unit, preview }, cx)
            }
            Control::NumberField { id, value, min, max, step } => {
                let field = self.render_input(id.clone(), String::new(), String::new(),
                    super::range::decimal(value), String::new(), true, false, Some(64.), false, cx);
                self.render_number(id, Some(value), min, max, step, field, false, cx)
            }
            Control::OptionalNumberField { id, value, min, max, step, placeholder } => {
                let field = self.render_input(
                    id.clone(), String::new(), placeholder,
                    value.map(|value| value.to_string()).unwrap_or_default(),
                    String::new(), true, false, Some(76.), true, cx,
                );
                self.render_number(id, value.map(f64::from), f64::from(min), f64::from(max), f64::from(step), field, true, cx)
            }
            Control::PlainField { id, value, placeholder } => {
                let width = self.compact_fields.then_some(140.);
                self.render_input(id, String::new(), placeholder, value, String::new(), true, false, width, false, cx)
            }
            Control::ColorField { id, value, enabled } => {
                let tint = u32::from_str_radix(&value, 16).unwrap_or(0xffffff);
                div().flex().items_center().gap(px(8.))
                    .child(div().w(px(24.)).h(px(16.)).rounded(px(3.)).border_1()
                        .border_color(p.line).bg(rgb(tint)))
                    .child(self.render_input(id, String::new(), "RRGGBB".into(), value, String::new(), enabled, false, Some(83.), false, cx))
                    .into_any_element()
            }
            Control::KeyBinding { id, label, value, default, enabled } => {
                self.render_shortcut(id, label, value, Some(default), enabled, cx)
            }
            Control::Button { id, label, enabled, danger, confirmation } => {
                self.render_button(id, label, enabled, danger, confirmation, Default::default(), cx)
            }
            Control::LabeledButton { id, label, icon, enabled, danger, quiet, stretch, confirmation } => {
                self.render_button(id, label, enabled, danger, confirmation, super::buttons::ButtonStyle { icon, quiet, stretch }, cx)
            }
            Control::IconButton { id, icon, label, enabled, danger, confirmation } => {
                self.render_icon_button(id, icon, label, enabled, danger, confirmation, cx)
            }
            Control::ToolButton { id, icon, label, active, enabled } => {
                self.render_tool_button(id, icon, label, active, enabled, cx)
            }
            Control::Host { id, label, enabled } => {
                let (label, enabled) = match self.host_slots.get(&id) {
                    Some(HostSlot::Content(view)) => {
                        return div().w_full().min_w_0().child(view.clone()).into_any_element();
                    }
                    Some(HostSlot::Pending(label)) => (label.clone(), false),
                    None => (label, enabled),
                };
                let selector = format!("native-host-{id}");
                button_frame(cx, SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .when(!enabled || self.busy, |d| d.opacity(0.4))
                .child(label)
                .on_click(cx.listener(move |s, _, _, cx| {
                    if enabled && !s.busy {
                        match (s.id.as_str(), id.as_str()) {
                            ("dlssnr-mochizuki", "choose-destination") => s.choose_directory(cx),
                            ("dlssnr-mochizuki", "open-destination") => {
                                if let Some(path) = &s.context.directory
                                    && let Err(error) = s.host.open_game_folder(&path.to_string_lossy())
                                {
                                    s.error = Some(error);
                                    cx.notify();
                                }
                            }
                            ("dlssnr-mochizuki", "copy-destination") => {
                                if let Some(path) = &s.context.directory {
                                    cx.write_to_clipboard(ClipboardItem::new_string(path.to_string_lossy().into_owned()));
                                }
                            }
                            _ => cx.emit(Event::Host(id.clone())),
                        }
                    }
                }))
                .into_any_element()
            }
            Control::Input { id, label, placeholder, value, submit_label, enabled } => {
                self.render_input(id, label, placeholder, value, submit_label, enabled, true, None, false, cx)
            }
            Control::Check { id, label, hint, checked, enabled } => {
                self.render_check(id, label, hint, checked, enabled, cx)
            }
            Control::RadioGroup { id, label, value, choices, enabled } => {
                self.render_radio_group(id, label, value, choices, enabled, None, cx)
            }
            Control::ChoiceCards { id, value, choices, enabled, icons, pickers } => {
                self.render_radio_group(id, String::new(), value, choices, enabled, Some((icons, pickers)), cx)
            }
            Control::BarSeries { label, samples, maximum } => div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(6.))
                .text_size(px(12.))
                .child(label)
                .child(div()
                    .h(px(48.))
                    .flex()
                    .items_end()
                    .gap(px(1.))
                    .children(samples.into_iter().map(|value| div()
                        .flex_1()
                        .h(relative((value / maximum).clamp(0.02, 1.) as f32))
                        .rounded_t(px(2.))
                        .bg(rgb(p.accent)))))
                .into_any_element(),
            Control::Progress { label, detail, current, total } => {
                self.render_progress(label, detail, current, total, cx)
            }
            Control::FilePicker { id, label, hint, extensions, directory, enabled } => {
                let active = enabled && self.action_enabled(&id);
                let title = label.clone();
                let mochi = self.id == "dlssnr-mochizuki";
                let wide = mochi && directory && !self.compact_fields;
                div()
                    .when(wide, |d| d.w_full())
                    .py(px(if wide { 4. } else { 6. }))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .when(!hint.is_empty(), |d| d.child(div().text_size(px(11.5)).text_color(rgb(p.muted)).child(hint)))
                    .child(
                        button_frame(cx, SharedString::from(format!("native-picker-{id}")))
                            .when(wide, |d| d.w_full().h(px(36.)).justify_center())
                            .when(mochi, |d| d.child(icon(cx, if directory { "folderSearch" } else { "menu-document" }).size(px(15.))))
                            .when(!active, |d| d.opacity(0.4))
                            .child(label)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if active {
                                    s.choose_control_path(id.clone(), title.clone(), directory, extensions.clone(), cx);
                                }
                            })),
                    )
                    .into_any_element()
            }
            _ => div().into_any_element(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_select(&mut self, id: String, label: String, value: String, choices: Vec<ui::Choice>, enabled: bool, width: SelectWidth, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let enabled = enabled && self.action_enabled(&id);
        let value = self.selected.get(&id).cloned().unwrap_or(value);
        let display = choices.iter().find(|c| c.value == value).map(|c| c.label.clone()).unwrap_or_else(|| value.clone());
        let is_open = self.menu.as_ref().is_some_and(|m| m.0 == id);
        let accent = Hsla::from(rgb(p.accent));
        let anchor: Rc<Cell<Bounds<Pixels>>> = Default::default();
        let tracker = anchor.clone();
        let btn_w = self.field_width().min(320.);
        let text_w = (btn_w - 42.).max(140.);
        let expandable = self.in_expandable_item;
        let fits_content = width == SelectWidth::Content;
        div()
            .when(expandable && !fits_content, |d| d.w(px(btn_w)).max_w_full())
            .py(px(6.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .min_w_0()
            .text_size(px(12.))
            .when(!label.is_empty(), |d| d.child(div().w_full().line_height(relative(1.35)).child(label)))
            .child(
                button_frame(cx, SharedString::from(format!("native-select-{id}")))
                    .when(self.in_expandable_item, |d| d.bg(self.expandable_button_fill(cx)))
                    .debug_selector({ let id = id.clone(); move || format!("native-select-{id}") })
                    .relative()
                    .when(!fits_content, |d| d.w(px(btn_w)))
                    .max_w_full()
                    .justify_between()
                    .when(is_open, |d| d.border_color(rgb(p.accent)).bg(accent.opacity(0.14)))
                    .when(!enabled, |d| d.opacity(0.45))
                    .child(div().when(expandable && !fits_content, |d| d.flex_1()).when(!expandable && !fits_content, |d| d.w(px(text_w))).min_w_0().text_left().truncate().child(display))
                    .child(icon(cx, "chevronDown").size(px(12.)).flex_shrink_0().text_color(rgb(if is_open { p.accent } else { p.text })))
                    .child(selection::anchor_tracker(tracker))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if enabled {
                            s.menu = if s.menu.as_ref().is_some_and(|m| m.0 == id) { None } else { Some((id.clone(), value.clone(), choices.clone(), anchor.clone(), width)) };
                            cx.notify();
                        }
                    })),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_switch(&mut self, appearance: ui::SwitchStyle, id: String, label: String, hint: String, enabled: bool, checked: bool, on: String, off: String, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let enabled = enabled && self.action_enabled(&id);
        let has_copy = !label.is_empty() || !hint.is_empty();
        div()
            .when(has_copy, |d| d.py(px(8.)).border_b_1().border_color(p.line))
            .flex()
            .items_center()
            .gap(px(12.))
            .when(has_copy, |d| {
                d.child(
                    div().flex_1().min_w_0().text_size(px(12.))
                        .when(!label.is_empty(), |d| d.child(label))
                        .when(!hint.is_empty(), |d| d.child(div().mt(px(3.)).text_size(px(11.)).text_color(rgb(p.muted)).child(hint))),
                )
            })
            .child(
                match appearance {
                    ui::SwitchStyle::Round => crate::widgets::toggle::option(cx, SharedString::from(format!("native-switch-{id}")), checked, !enabled),
                    ui::SwitchStyle::Rail => crate::widgets::toggle::rail(cx, SharedString::from(format!("native-switch-{id}")), checked, !enabled),
                }
                .debug_selector({ let id = id.clone(); move || format!("native-switch-{id}") })
                .on_click(cx.listener(move |s, _, _, cx| {
                    if enabled && s.action_enabled(&id) {
                        s.load(Some(Action { id: id.clone(), value: Some(if checked { off.clone() } else { on.clone() }) }), cx);
                    }
                })),
            )
            .into_any_element()
    }

    fn render_shortcut(&mut self, id: String, label: String, value: String, default: Option<String>, enabled: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let enabled = enabled && self.action_enabled(&id);
        let (capture, reset) = (id.clone(), id.clone());
        let is_xkb = default.is_some();
        let reset_value = default.unwrap_or_else(|| "0x2D".into());
        let display = if is_xkb {
            peligames_desktop::monitoring::shortcut_label(&value, self.context.language.starts_with("pt"))
        } else {
            shortcut::label(&value)
        };
        let recording = self.capturing.as_ref() == Some(&id);
        let accent = Hsla::from(rgb(p.accent));
        div()
            .when(!self.compact_fields, |d| d.py(px(9.)).w_full())
            .flex()
            .flex_col()
            .gap(px(6.))
            .min_w_0()
            .text_size(px(12.))
            .when(!label.is_empty(), |d| d.child(div().w_full().line_height(relative(1.35)).child(label)))
            .child(
                div().flex().flex_wrap().items_center().gap(px(8.))
                    .child(
                        button_frame(cx, SharedString::from(format!("native-key-{id}")))
                            .debug_selector({ let id = id.clone(); move || format!("native-key-{id}") })
                            .min_w(px(110.))
                            .when(recording, |d| d.border_color(rgb(p.accent)).bg(accent.opacity(0.16)).text_color(rgb(p.accent)))
                            .when(!enabled, |d| d.opacity(0.45))
                            .child(if recording { self.label("Pressione uma tecla…", "Press a key…") } else { display })
                            .on_click(cx.listener(move |s, _, w, cx| {
                                if enabled {
                                    s.capturing = if s.capturing.as_ref() == Some(&capture) { None } else { Some(capture.clone()) };
                                    s.capture_xkb = is_xkb;
                                    s.held_capture_keys.clear();
                                    w.focus(&s.focus);
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        button_frame(cx, SharedString::from(format!("native-key-reset-{id}")))
                            .when(!enabled, |d| d.opacity(0.45))
                            .child(self.label("Padrão", "Default"))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if enabled {
                                    s.load(Some(Action { id: reset.clone(), value: Some(reset_value.clone()) }), cx);
                                }
                            })),
                    ),
            )
            .child(div().text_size(px(11.)).text_color(rgb(p.muted)).child(self.label("Clique para gravar outro atalho.", "Click to record another shortcut.")))
            .into_any_element()
    }

    fn render_input(&mut self, id: String, label: String, placeholder: String, value: String, submit_label: String, enabled: bool, search_icon: bool, compact_width: Option<f32>, commit_on_blur: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let active = enabled && !self.busy;
        let is_live = submit_label.is_empty() && !commit_on_blur;
        let catalog_lookup = id == "catalog.lookup";
        let catalog_field = catalog_lookup || id == "catalog.search";
        let field_icon = if catalog_lookup {
            Some("connection-chainLinked")
        } else if is_live && search_icon {
            Some("search")
        } else {
            None
        };
        let prev_synced = self.input_synced.get(&id).cloned();
        let prev_seed = self.input_seed.get(&id).cloned();
        let entity = if let Some(existing) = self.inputs.get(&id).cloned() {
            let server_reset = if is_live || commit_on_blur {
                !self.debounce_tasks.contains_key(&id)
                    && !self.action_pending(&id)
                    && prev_synced.as_ref().is_some_and(|seed| seed != &value)
                    && (commit_on_blur || existing.read(cx).content.as_ref() == prev_synced.as_deref().unwrap_or(""))
            } else {
                prev_seed.as_ref().is_none_or(|v| v != &value)
            };
            if server_reset {
                self.input_seed.insert(id.clone(), value.clone());
            }
            existing.update(cx, |input, cx| {
                input.set_placeholder(placeholder.clone(), cx);
                if server_reset {
                    input.set_content(value.clone(), cx);
                }
            });
            existing
        } else {
            self.input_seed.insert(id.clone(), value.clone());
            let entity = cx.new(|cx| {
                let mut input = crate::widgets::input::TextInput::new(placeholder, cx);
                input.compact_chrome = true;
                input.compact_font_size = 12.5;
                input.emit_blur = commit_on_blur;
                input.set_content(value.clone(), cx);
                input
            });
            if is_live && self.focus_new_live {
                self.pending_focus = Some(entity.focus_handle(cx));
            }
            self.inputs.insert(id.clone(), entity.clone());
            entity
        };
        self.input_synced.insert(id.clone(), value);
        if is_live && !self.input_subs.contains_key(&id) {
            let live_id = id.clone();
            let sub = cx.observe(&entity, move |s, ent, cx| {
                let next = ent.read(cx).content.to_string();
                if s.input_seed.get(&live_id) != Some(&next) {
                    s.debounce_live_input(live_id.clone(), next, cx);
                }
            });
            self.input_subs.insert(id.clone(), sub);
        }
        if catalog_lookup && !self.input_subs.contains_key(&id) {
            let sub = cx.observe(&entity, |_, _, cx| cx.notify());
            self.input_subs.insert(id.clone(), sub);
        }
        let can_submit = active && (!catalog_lookup || !entity.read(cx).content.trim().is_empty());
        let (submit_id, key_id, key_entity, btn_entity, focus_entity) = (id.clone(), id.clone(), entity.clone(), entity.clone(), entity.clone());
        if commit_on_blur && !self.input_subs.contains_key(&id) {
            let field = id.clone();
            let sub = cx.subscribe(&entity, move |s, _, _: &crate::widgets::input::InputBlur, cx| {
                s.commit_numeric_input(&field, cx);
            });
            self.input_subs.insert(id.clone(), sub);
        }
        let show_button = !submit_label.is_empty();
        let accent = Hsla::from(rgb(p.accent));
        div()
            .py(px(if commit_on_blur { 0. } else if catalog_field || is_live && label.is_empty() { 2. } else { 6. }))
            // The box gets its width from here: held at a minimum of its own, it leaves none to the text.
            .map(|d| match compact_width {
                Some(width) => d.flex_none().w(px(width)),
                None => d.w_full().min_w_0(),
            })
            .flex()
            .flex_col()
            .gap(px(6.))
            .when(!label.is_empty(), |d| d.child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).child(label)))
            .child(
                div().flex().items_center().gap(px(8.)).min_w_0()
                    .child(
                        div()
                            .id(SharedString::from(format!("native-input-box-{id}")))
                            .debug_selector({
                                let id = id.clone();
                                move || format!("native-input-box-{id}")
                            })
                            .flex_1().min_w(px(if self.in_expandable_item || compact_width.is_some() { 0. } else { 140. })).px(px(10.)).py(px(5.)).rounded(px(8.)).border_1()
                            .border_color(if is_live { accent.opacity(0.32) } else { Hsla::from(p.line) })
                            .bg(p.card)
                            .when(commit_on_blur, |d| d.h(px(38.)).pl(px(8.)).pr(px(24.)).bg(p.card2))
                            .when(catalog_field, |d| d.h(px(34.)))
                            .flex().items_center().gap(px(8.))
                            .children(field_icon.map(|name| icon(cx, name).size(px(14.)).flex_shrink_0().text_color(if catalog_field { rgb(p.muted).into() } else { accent.opacity(0.85) })))
                            .when(active, |d| d.cursor_text())
                            .when(!active, |d| d.opacity(0.45))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |_, _, w, cx| {
                                if active {
                                    focus_entity.focus_handle(cx).focus(w);
                                }
                            }))
                            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                                if can_submit && event.keystroke.key == "enter" {
                                    if commit_on_blur {
                                        s.commit_numeric_input(&key_id, cx);
                                    } else {
                                        s.debounce_tasks.remove(&key_id);
                                        let value = key_entity.read(cx).content.to_string();
                                        s.load(Some(Action { id: key_id.clone(), value: Some(value) }), cx);
                                    }
                                    cx.stop_propagation();
                                }
                            }))
                            .child(div().flex_1().min_w_0().child(entity)),
                    )
                    .when(show_button, |d| {
                        d.child(
                            button_frame(cx, SharedString::from(format!("native-submit-{id}")))
                                .when(!can_submit, |b| b.opacity(0.4))
                                .child(submit_label)
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    if can_submit {
                                        let value = btn_entity.read(cx).content.to_string();
                                        s.load(Some(Action { id: submit_id.clone(), value: Some(value) }), cx);
                                    }
                                })),
                        )
                    }),
            )
            .into_any_element()
    }

    /// Puts the saved number back after a refusal, so that leaving the field does not send
    /// the refused one again. What the person typed meanwhile stays.
    pub(in super::super) fn restore_refused_number(&self, refused: &Action, cx: &mut Context<Self>) {
        if let Some(input) = self.inputs.get(&refused.id)
            && let Some(saved) = self.input_synced.get(&refused.id)
        {
            input.update(cx, |input, cx| {
                if input.emit_blur && refused.value.as_deref() == Some(input.content.trim()) {
                    input.set_content(saved.clone(), cx);
                }
            });
        }
    }

    fn commit_numeric_input(&mut self, id: &str, cx: &mut Context<Self>) {
        // A field also loses the focus when a refresh takes it off the screen; nobody asked
        // to save what was in it.
        if let Some(input) = self.inputs.get(id)
            && self.action_enabled(id)
            && self.view_input_ids().contains(id)
        {
            let value = input.read(cx).content.trim().to_owned();
            if self.input_synced.get(id) != Some(&value) {
                self.load(Some(Action { id: id.to_owned(), value: Some(value) }), cx);
            }
        }
    }

    fn render_radio_group(&mut self, id: String, label: String, value: String, choices: Vec<ui::RadioChoice>, enabled: bool, cards: Option<(Vec<String>, Vec<ui::ChoiceFile>)>, cx: &mut Context<Self>) -> AnyElement {
        let horizontal = cards.is_some();
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let mut group = div().py(px(6.)).w_full().min_w_0().flex().when(!horizontal, |d| d.flex_col()).gap(px(8.));
        if !label.is_empty() {
            group = group.child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child(label));
        }
        for (index, choice) in choices.into_iter().enumerate() {
            let symbol = cards.as_ref().and_then(|(icons, _)| icons.get(index)).filter(|icon| !icon.is_empty());
            let picker = cards.as_ref().and_then(|(_, pickers)| pickers.get(index)).cloned();
            let selected = choice.value == value;
            let action = picker.as_ref().map_or(id.as_str(), |picker| picker.id.as_str());
            let active = enabled && choice.enabled && self.action_enabled(action);
            let picker_title = picker.as_ref().map(|_| choice.label.clone());
            let action_id = id.clone();
            let cval = choice.value.clone();
            group = group.child(
                div()
                    .id(SharedString::from(format!("native-radio-{action_id}-{cval}")))
                    .when(horizontal, |d| d.flex_1().min_w_0())
                    .p(px(11.))
                    .rounded(px(11.))
                    .border_1()
                    .border_color(if selected { accent.opacity(0.75) } else { Hsla::from(p.line) })
                    .bg(if selected { accent.opacity(0.12) } else { Hsla::from(p.card) })
                    .flex()
                    .items_start()
                    .when(horizontal, |d| d.items_center())
                    .gap(px(10.))
                    .when(!active, |d| d.opacity(0.45))
                    .when(active, |d| {
                        d.tab_index(0).cursor_pointer().hover(|h| {
                            let h = h.border_color(accent.opacity(0.65));
                            if horizontal { h.bg(accent.opacity(0.15)) } else { h }
                        })
                    })
                    .when_some(symbol, |d, symbol| d.child(
                        crate::widgets::icons::icon_colored(symbol, if selected { accent } else { Hsla::from(rgb(p.muted)) })
                            .size(px(34.)).flex_shrink_0()
                    ))
                    .when(symbol.is_none(), |d| d.child(
                        div().mt(px(2.)).w(px(15.)).h(px(15.)).rounded_full().border_1()
                            .border_color(if selected { rgb(p.accent) } else { rgb(p.muted) })
                            .flex().items_center().justify_center().flex_shrink_0()
                            .when(selected, |d| d.child(div().w(px(7.)).h(px(7.)).rounded_full().bg(rgb(p.accent)))),
                    ))
                    .child(
                        div().flex_1().min_w_0().flex().flex_col().gap(px(2.))
                            .child(div().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(choice.label))
                            .when(!choice.detail.is_empty(), |d| d.child(div().text_size(px(11.5)).text_color(rgb(p.muted)).child(choice.detail))),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if !active {
                            return;
                        }
                        if let (Some(picker), Some(title)) = (&picker, &picker_title) {
                            s.choose_control_path(picker.id.clone(), title.clone(), false, picker.extensions.clone(), cx);
                        } else if !selected {
                            s.load(Some(Action { id: action_id.clone(), value: Some(cval.clone()) }), cx);
                        }
                    })),
            );
        }
        group.into_any_element()
    }
}
