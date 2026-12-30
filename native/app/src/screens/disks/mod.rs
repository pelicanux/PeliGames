//! Disks & automount preferences (`SettingsPage::Storage`), ported from
//! `DiskAutomountPreferences.tsx` and `NtfsMigrationWizard.tsx`.
mod cards;
mod confirm_modal;
mod editor_modal;
mod ntfs_wizard;

use crate::{
    state::Shell,
    widgets::{icons::icon, input::TextInput, *},
};
use gpui::{prelude::*, *};
use peligames_desktop::storage::{
    self, FormatNtfsRequest, FstabEntry, PreparationKind, PrepareStorageRequest,
    SaveAutomountRequest, StorageOperation, Volume, is_valid_storage_name, storage_name_input,
};

pub use ntfs_wizard::NtfsWizardState;

#[derive(Clone, Debug, PartialEq)]
pub struct EditorState {
    pub volume: Volume,
    pub storage_name: String,
    pub mount_at_startup: bool,
    pub shared_between_systems: bool,
    pub wizard: Option<NtfsWizardState>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConfirmAction {
    SaveAutomount {
        volume: Volume,
        storage_name: String,
        mount_at_startup: bool,
        shared_between_systems: bool,
    },
    RemoveFstab {
        entry: FstabEntry,
        mounted: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultDialog {
    pub title: String,
    pub detail: String,
}

pub struct State {
    pub volumes: Vec<Volume>,
    pub fstab_entries: Vec<FstabEntry>,
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub info: Option<String>,
    pub operating: Option<String>,
    pub saving: bool,
    pub editor: Option<EditorState>,
    pub confirm: Option<ConfirmAction>,
    pub result: Option<ResultDialog>,
    pub storage_name_input: Entity<TextInput>,
    pub wizard_confirm_input: Entity<TextInput>,
    pub suppressing_name_sync: bool,
    pub observers_registered: bool,
    pub editor_material: crate::widgets::dialog::Material,
    pub confirm_material: crate::widgets::dialog::Material,
    pub result_material: crate::widgets::dialog::Material,
    pub editor_scrollbar: crate::widgets::scrollbar::ScrollbarState,
    pub editor_active_scrollbar: bool,
    pub editor_focus: FocusHandle,
    pub confirm_focus: FocusHandle,
    pub result_focus: FocusHandle,
    pub return_focus: Option<FocusHandle>,
}

impl State {
    pub fn new(cx: &mut App) -> Self {
        let storage_name_input = cx.new(|cx| {
            let mut input = TextInput::new("Games", cx);
            input.compact_chrome = true;
            input.compact_font_family = crate::widgets::typography::BODY.into();
            input.compact_font_size = 13.5;
            input.compact_line_height = Some(20.);
            input.set_max_len(Some(16));
            input
        });
        let wizard_confirm_input = cx.new(|cx| {
            let mut input = TextInput::new("", cx);
            input.compact_chrome = true;
            input.compact_font_family = crate::widgets::typography::BODY.into();
            input.compact_font_size = 13.5;
            input.compact_line_height = Some(20.);
            input
        });
        Self {
            volumes: Vec::new(),
            fstab_entries: Vec::new(),
            loaded: false,
            loading: false,
            error: None,
            info: None,
            operating: None,
            saving: false,
            editor: None,
            confirm: None,
            result: None,
            storage_name_input,
            wizard_confirm_input,
            suppressing_name_sync: false,
            observers_registered: false,
            editor_material: Default::default(),
            confirm_material: Default::default(),
            result_material: Default::default(),
            editor_scrollbar: crate::widgets::scrollbar::ScrollbarState::new(),
            editor_active_scrollbar: false,
            editor_focus: cx.focus_handle(),
            confirm_focus: cx.focus_handle(),
            result_focus: cx.focus_handle(),
            return_focus: None,
        }
    }

    pub fn busy(&self) -> bool {
        self.saving || self.operating.is_some()
    }

    pub fn blocks_navigation(&self) -> bool {
        self.saving
            || self.operating.is_some()
            || self.editor.is_some()
            || self.confirm.is_some()
            || self.result.is_some()
    }
}

pub(super) fn disk_input_field(
    window: &Window,
    cx: &App,
    input: &Entity<TextInput>,
    disabled: bool,
) -> Div {
    let colors = palette(cx);
    let focused = input.read(cx).focus_handle(cx).is_focused(window);
    div()
        .w_full()
        .px(px(12.))
        .py(px(9.))
        .rounded(px(10.))
        .border_1()
        .border_color(if focused {
            Hsla::from(rgb(colors.accent)).opacity(0.8)
        } else {
            colors.line.into()
        })
        .bg(if colors.light {
            rgb(colors.surface).into()
        } else {
            rgba(0x090d14cc)
        })
        .when(disabled, |d| d.opacity(0.5))
        .child(input.clone())
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut value = bytes as f64 / 1024.0;
    let mut unit_idx = 0;
    while value >= 1024.0 && unit_idx + 1 < UNITS.len() {
        value /= 1024.0;
        unit_idx += 1;
    }
    if (value - value.round()).abs() < 0.05 {
        format!("{:.0} {}", value, UNITS[unit_idx])
    } else {
        format!("{value:.1} {}", UNITS[unit_idx])
    }
}

pub fn editor_default_name(volume: &Volume) -> String {
    if let Some(stripped) = volume.configured_path.strip_prefix("/mnt/") {
        let cleaned = storage_name_input(stripped);
        if !cleaned.is_empty() {
            return cleaned;
        }
    }
    for candidate in [
        volume.label.as_str(),
        volume.partition_name.as_str(),
        volume.device.rsplit('/').next().unwrap_or(&volume.device),
    ] {
        let cleaned = storage_name_input(candidate);
        if !cleaned.is_empty() {
            return cleaned;
        }
    }
    "Games".into()
}

pub fn is_ntfs(volume: &Volume) -> bool {
    matches!(volume.filesystem.as_str(), "ntfs" | "ntfs3")
}

pub fn matches_fstab_entry(volume: &Volume, entry: &FstabEntry) -> bool {
    if !volume.configured_path.is_empty() && volume.configured_path == entry.mount_path {
        return true;
    }
    if !volume.uuid.is_empty()
        && (entry.source == format!("UUID={}", volume.uuid)
            || entry.source == format!("/dev/disk/by-uuid/{}", volume.uuid))
    {
        return true;
    }
    if !volume.label.is_empty() && entry.source == format!("LABEL={}", volume.label) {
        return true;
    }
    !volume.device.is_empty() && entry.source == volume.device
}

pub fn should_enter_wizard(volume: &Volume) -> bool {
    (is_ntfs(volume) || volume.preparation_kind.is_some())
        && volume.format_blocked_reason.is_empty()
}

fn volume_title<'a>(volume: &'a Volume, free_space_label: &'a str) -> &'a str {
    if volume.preparation_kind == Some(PreparationKind::FreeSpace) {
        return free_space_label;
    }
    if !volume.label.is_empty() {
        return &volume.label;
    }
    if !volume.partition_name.is_empty() {
        return &volume.partition_name;
    }
    volume
        .device
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(&volume.device)
}

impl Shell {
    pub(crate) fn td(&self, key: &str) -> String {
        self.i18n.section("ui-disk-automount-preferences", key)
    }

    pub(crate) fn tw(&self, key: &str) -> String {
        self.i18n.section("ui-ntfs-migration-wizard", key)
    }

    pub(crate) fn ensure_disks_input_observers(&mut self, cx: &mut Context<Self>) {
        if self.disks.observers_registered {
            return;
        }
        self.disks.observers_registered = true;
        let name_entity = self.disks.storage_name_input.clone();
        self._subscriptions.push(cx.observe(&name_entity, |s, entity, cx| {
            if s.disks.suppressing_name_sync {
                return;
            }
            let raw = entity.read(cx).content.to_string();
            let filtered = storage_name_input(&raw);
            if filtered != raw {
                s.disks.suppressing_name_sync = true;
                entity.update(cx, |input, cx| input.set_content(filtered.clone(), cx));
                s.disks.suppressing_name_sync = false;
            }
            if let Some(editor) = &mut s.disks.editor {
                editor.storage_name = filtered;
            }
            cx.notify();
        }));
        let confirm_entity = self.disks.wizard_confirm_input.clone();
        self._subscriptions
            .push(cx.observe(&confirm_entity, |_, _, cx| cx.notify()));
    }

    pub(crate) fn refresh_disks(&mut self, cx: &mut Context<Self>) {
        if self.disks.loading {
            return;
        }
        self.disks.loading = true;
        self.disks.loaded = true;
        self.disks.error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (volumes_res, fstab_res) = cx
                .background_executor()
                .spawn(async move { (storage::list_volumes(), storage::list_fstab_entries()) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.disks.loading = false;
                match volumes_res {
                    Ok(volumes) => s.disks.volumes = volumes,
                    Err(error) => s.disks.error = Some(error),
                }
                match fstab_res {
                    Ok(entries) => s.disks.fstab_entries = entries,
                    Err(error) => {
                        if s.disks.error.is_none() {
                            s.disks.error = Some(error);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_disk_editor(
        &mut self,
        volume: Volume,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disks.busy() {
            return;
        }
        self.disks.error = None;
        self.disks.info = None;
        self.disks.return_focus = window.focused(cx);
        let default_name = editor_default_name(&volume);
        let wizard = should_enter_wizard(&volume)
            .then(|| NtfsWizardState::new(&volume, &default_name));
        let mount_at_startup = if volume.configured_path.is_empty() {
            true
        } else {
            volume.mount_at_startup
        };
        let shared_between_systems = volume.shared_between_systems;

        self.disks.suppressing_name_sync = true;
        self.disks
            .storage_name_input
            .update(cx, |input, cx| input.set_content(default_name.clone(), cx));
        self.disks.suppressing_name_sync = false;
        self.disks
            .wizard_confirm_input
            .update(cx, |input, cx| input.clear(cx));

        self.disks.editor_scrollbar.scroll.set_offset(point(px(0.), px(0.)));
        self.disks.editor_scrollbar.end_thumb_drag();
        self.disks.editor_active_scrollbar = false;
        self.disks.editor = Some(EditorState {
            volume,
            storage_name: default_name,
            mount_at_startup,
            shared_between_systems,
            wizard,
        });
        self.disks.editor_focus.focus(window);
        cx.notify();
    }

    pub(crate) fn close_disk_editor(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if self.disks.saving {
            return;
        }
        self.disks.editor = None;
        if let Some(window) = window
            && let Some(target) = self.disks.return_focus.take()
        {
            target.focus(window);
        }
        cx.notify();
    }

    pub(crate) fn request_save_automount_confirmation(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = &self.disks.editor else {
            return;
        };
        if !editor.volume.blocked_reason.is_empty()
            || !is_valid_storage_name(&editor.storage_name)
            || self.disks.saving
        {
            return;
        }
        self.disks.confirm = Some(ConfirmAction::SaveAutomount {
            volume: editor.volume.clone(),
            storage_name: editor.storage_name.clone(),
            mount_at_startup: editor.mount_at_startup,
            shared_between_systems: editor.shared_between_systems,
        });
        self.disks.confirm_focus.focus(window);
        cx.notify();
    }

    pub(crate) fn request_remove_fstab_confirmation(
        &mut self,
        entry: FstabEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disks.busy() {
            return;
        }
        let mounted = self
            .disks
            .volumes
            .iter()
            .any(|v| matches_fstab_entry(v, &entry) && !v.mounts.is_empty());
        self.disks.return_focus = window.focused(cx);
        self.disks.confirm = Some(ConfirmAction::RemoveFstab { entry, mounted });
        self.disks.confirm_focus.focus(window);
        cx.notify();
    }

    pub(crate) fn execute_confirmed_disk_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(action) = self.disks.confirm.take() else {
            return;
        };
        match action {
            ConfirmAction::SaveAutomount {
                volume,
                storage_name,
                mount_at_startup,
                shared_between_systems,
            } => {
                self.disks.saving = true;
                self.disks.error = None;
                self.disks.info = None;
                cx.notify();
                let req = SaveAutomountRequest {
                    id: volume.id,
                    uuid: volume.uuid,
                    name: storage_name.clone(),
                    mount_at_startup,
                    shared_between_systems,
                };
                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_executor()
                        .spawn(async move { storage::save_automount(req) })
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        s.disks.saving = false;
                        match result {
                            Ok(op_res) => {
                                let mount_path = op_res
                                    .mount_path
                                    .unwrap_or_else(|| format!("/mnt/{storage_name}"));
                                let msg = s
                                    .td("settings_saved_volume_mounted_at")
                                    .replace("{{result_mount_path}}", &mount_path);
                                s.disks.info = Some(msg.clone());
                                s.disks.editor = None;
                                s.push_notice(
                                    "info",
                                    Some(&s.td("automatic_mounting")),
                                    msg,
                                    None,
                                    cx,
                                );
                                s.refresh_disks(cx);
                            }
                            Err(error) => {
                                s.disks.error = Some(error.clone());
                                s.disks.result = Some(ResultDialog {
                                    title: s.td("save_automatic_mounting"),
                                    detail: error,
                                });
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            ConfirmAction::RemoveFstab { entry, .. } => {
                self.disks.saving = true;
                self.disks.error = None;
                self.disks.info = None;
                let key = entry.key;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_executor()
                        .spawn(async move { storage::remove_fstab_entry(&key) })
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        s.disks.saving = false;
                        match result {
                            Ok(()) => {
                                let msg = s.td("entry_removed_from_fstab_this_configuration_will_no_longer_mount_the_drive_on_startup_it");
                                s.disks.info = Some(msg.clone());
                                s.push_notice(
                                    "info",
                                    Some(&s.td("remove_automatic_mounting")),
                                    msg,
                                    None,
                                    cx,
                                );
                                s.refresh_disks(cx);
                            }
                            Err(error) => {
                                s.disks.error = Some(error.clone());
                                s.disks.result = Some(ResultDialog {
                                    title: s.td("remove_automatic_mounting"),
                                    detail: error,
                                });
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        let _ = window;
    }

    pub(crate) fn run_disk_operation(
        &mut self,
        volume: Volume,
        operation: StorageOperation,
        cx: &mut Context<Self>,
    ) {
        if self.disks.busy() {
            return;
        }
        self.disks.operating = Some(volume.id.clone());
        self.disks.error = None;
        self.disks.info = None;
        cx.notify();
        let id = volume.id.clone();
        let uuid = volume.uuid.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { storage::manage_volume(&id, &uuid, operation) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.disks.operating = None;
                match result {
                    Ok(_) => {
                        let notice = match operation {
                            StorageOperation::Unmount => Some(
                                s.td("partition_unmounted_automatic_mounting_settings_were_preserved"),
                            ),
                            StorageOperation::Mount | StorageOperation::Remount => {
                                Some(s.td("partition_mounted_at_the_configured_path"))
                            }
                            StorageOperation::RemoveAutomount => None,
                        };
                        if let Some(msg) = notice {
                            s.disks.info = Some(msg.clone());
                            s.push_notice(
                                "info",
                                Some(&s.td("automatic_mounting")),
                                msg,
                                None,
                                cx,
                            );
                        }
                        s.refresh_disks(cx);
                    }
                    Err(error) => {
                        let action_label = match operation {
                            StorageOperation::Unmount => s.td("mount_confirmation_1"),
                            StorageOperation::Remount => s.td("mount_confirmation_2"),
                            StorageOperation::Mount | StorageOperation::RemoveAutomount => {
                                s.td("mount_confirmation_3")
                            }
                        };
                        let title = s
                            .td("mount_confirmation_4")
                            .replace("{{value1}}", &action_label);
                        s.disks.result = Some(ResultDialog {
                            title,
                            detail: error,
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn run_disk_wizard(&mut self, cx: &mut Context<Self>) {
        if self.disks.saving {
            return;
        }
        let confirm_word = self.disks.wizard_confirm_input.read(cx).content.trim().to_string();
        let expected_confirm = self.tw("confirm");
        let Some(editor) = &mut self.disks.editor else {
            return;
        };
        let volume = editor.volume.clone();
        let storage_name = editor.storage_name.clone();
        let mount_at_startup = editor.mount_at_startup;
        let shared_between_systems = editor.shared_between_systems;
        let Some(wizard) = &mut editor.wizard else {
            return;
        };
        if wizard.attempted
            || !is_valid_storage_name(&storage_name)
            || !confirm_word.eq_ignore_ascii_case(&expected_confirm)
        {
            return;
        }
        wizard.error = None;
        let filesystem = wizard.filesystem.clone();
        let backup_confirmed = wizard.backup_confirmed;
        let confirmation_device = volume.device.clone();

        self.disks.saving = true;
        cx.notify();

        let is_empty_prep = volume.preparation_kind.is_some();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if let Some(kind) = volume.preparation_kind {
                        storage::prepare_empty_storage(PrepareStorageRequest {
                            id: volume.id,
                            preparation_kind: kind,
                            preparation_identity: volume.preparation_identity,
                            parent_id: volume.parent_id,
                            offset: volume.offset,
                            extent_size: volume.extent_size,
                            name: storage_name.clone(),
                            filesystem,
                            mount_at_startup,
                            confirmation_device,
                            confirmation_word: confirm_word,
                            backup_confirmed,
                            shared_between_systems,
                        })
                        .map(|res| (res, storage_name))
                    } else {
                        storage::format_ntfs(FormatNtfsRequest {
                            id: volume.id,
                            uuid: volume.uuid,
                            name: storage_name.clone(),
                            filesystem,
                            mount_at_startup,
                            confirmation_device,
                            confirmation_word: confirm_word,
                            backup_confirmed,
                            shared_between_systems,
                        })
                        .map(|res| (res, storage_name))
                    }
                })
                .await;

            let _ = this.update(cx, |s, cx| {
                s.disks.saving = false;
                match result {
                    Ok((res, name)) => {
                        let mount_path = res.mount_path.unwrap_or_else(|| format!("/mnt/{name}"));
                        let msg = s
                            .td("partition_formatted_and_mounted_at")
                            .replace("{{mountpath}}", &mount_path);
                        s.disks.info = Some(msg.clone());
                        s.disks.editor = None;
                        s.push_notice(
                            "info",
                            Some(&s.td("automatic_mounting")),
                            msg,
                            None,
                            cx,
                        );
                        s.refresh_disks(cx);
                    }
                    Err(error) => {
                        let _ = is_empty_prep;
                        if let Some(ed) = &mut s.disks.editor
                            && let Some(wiz) = &mut ed.wizard
                        {
                            wiz.attempted = true;
                            wiz.error = Some(error);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn disks_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.disks.loaded && !self.disks.loading {
            self.refresh_disks(cx);
        }
        self.render_disks_page(window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ConfirmAction, editor_default_name, format_bytes, matches_fstab_entry,
        should_enter_wizard,
    };
    use crate::state::Shell;
    use gpui::{Modifiers, MouseButton};
    use peligames_desktop::storage::{FstabEntry, PreparationKind, Volume};

    fn sample_volume(fs: &str) -> Volume {
        Volume {
            id: "/org/freedesktop/UDisks2/block_devices/nvme0n1p1".into(),
            uuid: "abcd-1234".into(),
            device: "/dev/nvme0n1p1".into(),
            label: "Jogos NVMe".into(),
            partition_name: String::new(),
            filesystem: fs.into(),
            size: 512 * 1024 * 1024 * 1024,
            mounts: vec![],
            mount_at_startup: false,
            configured_path: String::new(),
            blocked_reason: String::new(),
            operations_blocked_reason: String::new(),
            format_blocked_reason: String::new(),
            shared_between_systems: false,
            preparation_kind: None,
            preparation_identity: None,
            parent_id: None,
            offset: None,
            extent_size: None,
        }
    }

    #[test]
    fn default_storage_name_strips_mnt_and_sanitizes() {
        let mut vol = sample_volume("ext4");
        assert_eq!(editor_default_name(&vol), "JogosNVMe");
        vol.configured_path = "/mnt/Steam_SSD".into();
        assert_eq!(editor_default_name(&vol), "Steam_SSD");
    }

    #[test]
    fn wizard_activates_only_when_ntfs_or_empty_and_unblocked() {
        let ntfs = sample_volume("ntfs");
        assert!(should_enter_wizard(&ntfs));

        let mut blocked_ntfs = sample_volume("ntfs");
        blocked_ntfs.format_blocked_reason = "Partition in use".into();
        assert!(!should_enter_wizard(&blocked_ntfs));

        let ext4 = sample_volume("ext4");
        assert!(!should_enter_wizard(&ext4));

        let mut free_space = sample_volume("");
        free_space.preparation_kind = Some(PreparationKind::FreeSpace);
        assert!(should_enter_wizard(&free_space));
    }

    #[test]
    fn format_bytes_uses_expected_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1 KB");
        assert_eq!(format_bytes(500 * 1024 * 1024 * 1024), "500 GB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024 * 1024), "2 TB");
    }

    #[test]
    fn fstab_entry_matches_volume_by_uuid_label_or_path() {
        let mut vol = sample_volume("ext4");
        vol.configured_path = "/mnt/Games".into();
        let by_uuid = FstabEntry {
            key: "k1".into(),
            source: "UUID=abcd-1234".into(),
            mount_path: "/mnt/Other".into(),
            line: String::new(),
            managed: true,
            automatic: true,
        };
        assert!(matches_fstab_entry(&vol, &by_uuid));

        let unrelated = FstabEntry {
            key: "k2".into(),
            source: "UUID=other-9999".into(),
            mount_path: "/mnt/Archive".into(),
            line: String::new(),
            managed: false,
            automatic: false,
        };
        assert!(!matches_fstab_entry(&vol, &unrelated));
    }

    #[gpui::test]
    fn disks_screen_renders_volumes_fstab_and_editor_wizard_modals(cx: &mut gpui::TestAppContext) {
        let root = std::env::temp_dir().join(format!("peligames-disks-ui-test-{}", std::process::id()));
        struct Fixture(std::path::PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _fixture = Fixture(root.clone());
        let services = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
        let (view, cx) =
            cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
        cx.update(|window, _| window.activate_window());
        cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(900.)));

        let mut ext4 = sample_volume("ext4");
        ext4.configured_path = "/mnt/Games".into();
        ext4.mount_at_startup = true;
        ext4.mounts = vec!["/mnt/Games".into()];

        let mut ntfs = sample_volume("ntfs");
        ntfs.id = "/org/freedesktop/UDisks2/block_devices/sda1".into();
        ntfs.uuid = "ntfs-9999".into();
        ntfs.device = "/dev/sda1".into();
        ntfs.label = "Windows Games".into();

        view.update(cx, |shell, cx| {
            shell.disks.loaded = true;
            shell.disks.volumes = vec![ext4, ntfs];
            shell.disks.fstab_entries = vec![FstabEntry {
                key: "row-1".into(),
                source: "UUID=abcd-1234".into(),
                mount_path: "/mnt/Games".into(),
                line: "UUID=abcd-1234 /mnt/Games ext4 defaults,nofail 0 2".into(),
                managed: true,
                automatic: true,
            }];
            shell.activate_navigation(
                crate::navigation::NavDestination::Settings(
                    crate::navigation::SettingsPage::Storage,
                ),
                cx,
            );
        });
        cx.run_until_parked();

        let ext4_bounds = cx
            .debug_bounds("disk-volume-card-0")
            .expect("ext4 card should render");
        cx.simulate_mouse_down(ext4_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(ext4_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();

        cx.update(|_, cx| {
            let ed = view
                .read(cx)
                .disks
                .editor
                .as_ref()
                .expect("standard editor should open");
            assert!(ed.wizard.is_none());
            assert_eq!(ed.storage_name, "Games");
        });

        let save_bounds = cx
            .debug_bounds("disk-editor-save")
            .expect("save button should render");
        cx.simulate_mouse_down(save_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(save_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();

        cx.update(|_, cx| {
            assert!(matches!(
                view.read(cx).disks.confirm,
                Some(ConfirmAction::SaveAutomount { .. })
            ));
        });

        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).disks.confirm.is_none()));

        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).disks.editor.is_none()));

        let ntfs_bounds = cx
            .debug_bounds("disk-volume-card-1")
            .expect("ntfs card should render");
        cx.simulate_mouse_down(ntfs_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(ntfs_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();

        cx.update(|_, cx| {
            let wiz = view
                .read(cx)
                .disks
                .editor
                .as_ref()
                .and_then(|e| e.wizard.as_ref())
                .expect("wizard should open for NTFS");
            assert_eq!(wiz.step, 1);
        });

        let modal_bounds_1 = cx
            .debug_bounds("disk-editor-modal")
            .expect("wizard modal should render");
        let next_bounds = cx.debug_bounds("disk-wizard-next").unwrap();
        cx.simulate_mouse_down(next_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(next_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let wiz = view
                .read(cx)
                .disks
                .editor
                .as_ref()
                .and_then(|e| e.wizard.as_ref())
                .unwrap();
            assert_eq!(wiz.step, 1, "cannot advance without confirming backup");
        });

        let backup_bounds = cx.debug_bounds("disk-wizard-backup-toggle").unwrap();
        cx.simulate_mouse_down(backup_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(backup_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();

        let next_bounds = cx.debug_bounds("disk-wizard-next").unwrap();
        cx.simulate_mouse_down(next_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(next_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        let modal_bounds_2 = cx.debug_bounds("disk-editor-modal").unwrap();
        assert_eq!(modal_bounds_2.size, modal_bounds_1.size);

        let btrfs_bounds = cx.debug_bounds("disk-wizard-fs-btrfs").unwrap();
        cx.simulate_mouse_down(btrfs_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(btrfs_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();

        let next_bounds = cx.debug_bounds("disk-wizard-next").unwrap();
        cx.simulate_mouse_down(next_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(next_bounds.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        let modal_bounds_3 = cx.debug_bounds("disk-editor-modal").unwrap();
        assert_eq!(modal_bounds_3.size, modal_bounds_1.size);

        cx.update(|_, cx| {
            let wiz = view
                .read(cx)
                .disks
                .editor
                .as_ref()
                .and_then(|e| e.wizard.as_ref())
                .unwrap();
            assert_eq!(wiz.step, 3);
            assert_eq!(wiz.filesystem, "btrfs");
            assert!(wiz.backup_confirmed);
        });

        cx.simulate_keystrokes("escape");
        cx.run_until_parked();

        let fstab_remove = cx
            .debug_bounds("disk-fstab-remove-0")
            .expect("fstab remove button should render");
        cx.simulate_mouse_down(fstab_remove.center(), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(fstab_remove.center(), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();

        cx.update(|_, cx| {
            assert!(matches!(
                view.read(cx).disks.confirm,
                Some(ConfirmAction::RemoveFstab { .. })
            ));
        });
    }
}
