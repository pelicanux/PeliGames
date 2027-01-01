//! Interface texts from the JSON catalogs in `native/app/locales`.
use std::collections::BTreeMap;
pub struct Translations {
    modern: BTreeMap<String, String>,
    sections: BTreeMap<String, BTreeMap<String, String>>,
}
impl Translations {
    pub fn new(language: &str) -> Self {
        let modern = catalog(
            include_str!("../locales/en/modern.json"),
            include_str!("../locales/pt-BR/modern.json"),
            language,
        );
        let mut sections = BTreeMap::new();
        for (name, pt, en) in [
            ("ui-report-modal", include_str!("../locales/pt-BR/ui-report-modal.json"), include_str!("../locales/en/ui-report-modal.json")),
            ("installedSettings", include_str!("../locales/pt-BR/installedSettings.json"), include_str!("../locales/en/installedSettings.json")),
            (
                "ui-installed-game-panels",
                include_str!("../locales/pt-BR/ui-installed-game-panels.json"),
                include_str!("../locales/en/ui-installed-game-panels.json"),
            ),
            ("ui-installed-launch-options", include_str!("../locales/pt-BR/ui-installed-launch-options.json"), include_str!("../locales/en/ui-installed-launch-options.json")),
            ("ui-retractable-input", include_str!("../locales/pt-BR/ui-retractable-input.json"), include_str!("../locales/en/ui-retractable-input.json")),
            ("game-suggestions", include_str!("../locales/pt-BR/game-suggestions.json"), include_str!("../locales/en/game-suggestions.json")),
            ("battle-net", include_str!("../locales/pt-BR/battle-net.json"), include_str!("../locales/en/battle-net.json")),
            ("full-screen", include_str!("../locales/pt-BR/full-screen.json"), include_str!("../locales/en/full-screen.json")),
            ("linux-support", include_str!("../locales/pt-BR/linux-support.json"), include_str!("../locales/en/linux-support.json")),
            ("text-field", include_str!("../locales/pt-BR/text-field.json"), include_str!("../locales/en/text-field.json")),
            ("social", include_str!("../locales/pt-BR/social.json"), include_str!("../locales/en/social.json")),
            ("trophies", include_str!("../locales/pt-BR/trophies.json"), include_str!("../locales/en/trophies.json")),
            ("welcome", include_str!("../locales/pt-BR/welcome.json"), include_str!("../locales/en/welcome.json")),
            (
                "settings",
                include_str!("../locales/pt-BR/settings.json"),
                include_str!("../locales/en/settings.json"),
            ),
            (
                "launcherUpdate",
                include_str!("../locales/pt-BR/launcherUpdate.json"),
                include_str!("../locales/en/launcherUpdate.json"),
            ),
            (
                "ui-notification-center",
                include_str!("../locales/pt-BR/ui-notification-center.json"),
                include_str!("../locales/en/ui-notification-center.json"),
            ),
            (
                "localization",
                include_str!("../locales/pt-BR/localization.json"),
                include_str!("../locales/en/localization.json"),
            ),
            (
                "native-chrome",
                include_str!("../locales/pt-BR/native-chrome.json"),
                include_str!("../locales/en/native-chrome.json"),
            ),
            (
                "steamgrid",
                include_str!("../locales/pt-BR/steamgrid.json"),
                include_str!("../locales/en/steamgrid.json"),
            ),
            (
                "gameExecution",
                include_str!("../locales/pt-BR/gameExecution.json"),
                include_str!("../locales/en/gameExecution.json"),
            ),
            (
                "ui-game-cover-menu",
                include_str!("../locales/pt-BR/ui-game-cover-menu.json"),
                include_str!("../locales/en/ui-game-cover-menu.json"),
            ),
            (
                "native-library-recovery",
                include_str!("../locales/pt-BR/native-library-recovery.json"),
                include_str!("../locales/en/native-library-recovery.json"),
            ),
            (
                "welcomeTour",
                include_str!("../locales/pt-BR/welcomeTour.json"),
                include_str!("../locales/en/welcomeTour.json"),
            ),
            (
                "ui-welcome-modal",
                include_str!("../locales/pt-BR/ui-welcome-modal.json"),
                include_str!("../locales/en/ui-welcome-modal.json"),
            ),
            (
                "ui-app-image-install-prompt",
                include_str!("../locales/pt-BR/ui-app-image-install-prompt.json"),
                include_str!("../locales/en/ui-app-image-install-prompt.json"),
            ),
            (
                "removed-prefix-notice",
                include_str!("../locales/pt-BR/removed-prefix-notice.json"),
                include_str!("../locales/en/removed-prefix-notice.json"),
            ),
            (
                "ui-installer-settings-menu",
                include_str!("../locales/pt-BR/ui-installer-settings-menu.json"),
                include_str!("../locales/en/ui-installer-settings-menu.json"),
            ),
            (
                "pelinstall",
                include_str!("../locales/pt-BR/pelinstall.json"),
                include_str!("../locales/en/pelinstall.json"),
            ),
            (
                "native-startup",
                include_str!("../locales/pt-BR/native-startup.json"),
                include_str!("../locales/en/native-startup.json"),
            ),
            (
                "ui-reset-startup-gate",
                include_str!("../locales/pt-BR/ui-reset-startup-gate.json"),
                include_str!("../locales/en/ui-reset-startup-gate.json"),
            ),
            (
                "ui-window-controls",
                include_str!("../locales/pt-BR/ui-window-controls.json"),
                include_str!("../locales/en/ui-window-controls.json"),
            ),
            (
                "native-cover-menu",
                include_str!("../locales/pt-BR/native-cover-menu.json"),
                include_str!("../locales/en/native-cover-menu.json"),
            ),
            (
                "ui-prefix-uninstall-modal",
                include_str!("../locales/pt-BR/ui-prefix-uninstall-modal.json"),
                include_str!("../locales/en/ui-prefix-uninstall-modal.json"),
            ),
            (
                "ui-monitoring-preferences",
                include_str!("../locales/pt-BR/ui-monitoring-preferences.json"),
                include_str!("../locales/en/ui-monitoring-preferences.json"),
            ),
            (
                "ui-maintenance-preferences",
                include_str!("../locales/pt-BR/ui-maintenance-preferences.json"),
                include_str!("../locales/en/ui-maintenance-preferences.json"),
            ),
            (
                "native-maintenance",
                include_str!("../locales/pt-BR/native-maintenance.json"),
                include_str!("../locales/en/native-maintenance.json"),
            ),
            (
                "connections",
                include_str!("../locales/pt-BR/connections.json"),
                include_str!("../locales/en/connections.json"),
            ),
            (
                "ui-connection-storage-choice",
                include_str!("../locales/pt-BR/ui-connection-storage-choice.json"),
                include_str!("../locales/en/ui-connection-storage-choice.json"),
            ),
            (
                "reports",
                r#"{"reportError":"Reportar erro","reportFolder":"Abrir pasta do relatório","reportChannel":"Abrir canal do Discord","reportInvite":"Entrar no servidor","reportHint":"Revise o relatório e envie o arquivo no canal do Discord.","reportRefresh":"Atualizar relatório","reportCopy":"Copiar relatório","reportCopied":"Relatório copiado","reportSendHint":"Revise o relatório e envie direto para o fórum do Discord, ou salve o arquivo e envie pelo canal.","reportTitleLabel":"Título da postagem","reportDetailsLabel":"O que aconteceu?","reportDiscordLabel":"Seu nome no Discord (opcional, para respondermos)","reportPublicNotice":"O relatório será público no fórum do Discord. Dados privados são filtrados; confira o texto. Seu nome no Discord, se informado, será publicado para contato.","reportSend":"Enviar para o fórum","reportSending":"Enviando…","reportSent":"Relatório publicado no fórum do Discord. Obrigado!","reportOpenPost":"Abrir postagem","loading":"Carregando…"}"#,
                r#"{"reportError":"Report error","reportFolder":"Open report folder","reportChannel":"Open Discord channel","reportInvite":"Join the server","reportHint":"Review the report and send the file in the Discord channel.","reportRefresh":"Refresh report","reportCopy":"Copy report","reportCopied":"Report copied","reportSendHint":"Review the report and send it straight to the Discord forum, or save the file and send it in the channel.","reportTitleLabel":"Post title","reportDetailsLabel":"What happened?","reportDiscordLabel":"Your Discord name (optional, so we can reply)","reportPublicNotice":"The report will be public in the Discord forum. Private data is filtered; review the text. Your Discord name, if provided, will be published for contact.","reportSend":"Send to the forum","reportSending":"Sending…","reportSent":"Report posted in the Discord forum. Thank you!","reportOpenPost":"Open post","loading":"Loading…"}"#,
            ),
            (
                "ui-settings-modal",
                include_str!("../locales/pt-BR/ui-settings-modal.json"),
                include_str!("../locales/en/ui-settings-modal.json"),
            ),
            (
                "ui-disk-automount-preferences",
                include_str!(
                    "../locales/pt-BR/ui-disk-automount-preferences.json"
                ),
                include_str!("../locales/en/ui-disk-automount-preferences.json"),
            ),
            (
                "ui-ntfs-migration-wizard",
                include_str!("../locales/pt-BR/ui-ntfs-migration-wizard.json"),
                include_str!("../locales/en/ui-ntfs-migration-wizard.json"),
            ),
            (
                "ui-proton-distribution-cards",
                include_str!("../locales/pt-BR/ui-proton-distribution-cards.json"),
                include_str!("../locales/en/ui-proton-distribution-cards.json"),
            ),
            (
                "runners",
                include_str!("../locales/pt-BR/runners.json"),
                include_str!("../locales/en/runners.json"),
            ),
            (
                "confirm",
                include_str!("../locales/pt-BR/confirm.json"),
                include_str!("../locales/en/confirm.json"),
            ),
            (
                "updater",
                include_str!("../locales/pt-BR/updater.json"),
                include_str!("../locales/en/updater.json"),
            ),
            (
                "console",
                include_str!("../locales/pt-BR/console.json"),
                include_str!("../locales/en/console.json"),
            ),
            (
                "ui-preference-pages",
                include_str!("../locales/pt-BR/ui-preference-pages.json"),
                include_str!("../locales/en/ui-preference-pages.json"),
            ),
            (
                "ui-cover-launch-teleport",
                include_str!("../locales/pt-BR/ui-cover-launch-teleport.json"),
                include_str!("../locales/en/ui-cover-launch-teleport.json"),
            ),
            (
                "ui-discord-panel",
                include_str!("../locales/pt-BR/ui-discord-panel.json"),
                include_str!("../locales/en/ui-discord-panel.json"),
            ),
            (
                "ui-matrix-call-indicator",
                include_str!("../locales/pt-BR/ui-matrix-call-indicator.json"),
                include_str!("../locales/en/ui-matrix-call-indicator.json"),
            ),
            (
                "ui-matrix-call-stage",
                include_str!("../locales/pt-BR/ui-matrix-call-stage.json"),
                include_str!("../locales/en/ui-matrix-call-stage.json"),
            ),
            (
                "ui-matrix-channel-list",
                include_str!("../locales/pt-BR/ui-matrix-channel-list.json"),
                include_str!("../locales/en/ui-matrix-channel-list.json"),
            ),
            (
                "ui-matrix-channel-settings",
                include_str!("../locales/pt-BR/ui-matrix-channel-settings.json"),
                include_str!("../locales/en/ui-matrix-channel-settings.json"),
            ),
            (
                "ui-matrix-chat-panel",
                include_str!("../locales/pt-BR/ui-matrix-chat-panel.json"),
                include_str!("../locales/en/ui-matrix-chat-panel.json"),
            ),
            (
                "ui-matrix-game-activity",
                include_str!("../locales/pt-BR/ui-matrix-game-activity.json"),
                include_str!("../locales/en/ui-matrix-game-activity.json"),
            ),
            (
                "ui-matrix-presence-badge",
                include_str!("../locales/pt-BR/ui-matrix-presence-badge.json"),
                include_str!("../locales/en/ui-matrix-presence-badge.json"),
            ),
            (
                "ui-matrix-settings",
                include_str!("../locales/pt-BR/ui-matrix-settings.json"),
                include_str!("../locales/en/ui-matrix-settings.json"),
            ),
            (
                "ui-matrix-share-button",
                include_str!("../locales/pt-BR/ui-matrix-share-button.json"),
                include_str!("../locales/en/ui-matrix-share-button.json"),
            ),
            (
                "ui-matrix-shortcut-settings",
                include_str!("../locales/pt-BR/ui-matrix-shortcut-settings.json"),
                include_str!("../locales/en/ui-matrix-shortcut-settings.json"),
            ),
            (
                "ui-matrix-stream-dock",
                include_str!("../locales/pt-BR/ui-matrix-stream-dock.json"),
                include_str!("../locales/en/ui-matrix-stream-dock.json"),
            ),
            (
                "ui-matrix-user-menu",
                include_str!("../locales/pt-BR/ui-matrix-user-menu.json"),
                include_str!("../locales/en/ui-matrix-user-menu.json"),
            ),
            (
                "ui-matrix-user-panel",
                include_str!("../locales/pt-BR/ui-matrix-user-panel.json"),
                include_str!("../locales/en/ui-matrix-user-panel.json"),
            ),
            (
                "theme",
                include_str!("../locales/pt-BR/theme.json"),
                include_str!("../locales/en/theme.json"),
            ),
            (
                "ui-neon-wave-preferences",
                include_str!("../locales/pt-BR/ui-neon-wave-preferences.json"),
                include_str!("../locales/en/ui-neon-wave-preferences.json"),
            ),
            (
                "ui-openrgb-preferences",
                include_str!("../locales/pt-BR/ui-openrgb-preferences.json"),
                include_str!("../locales/en/ui-openrgb-preferences.json"),
            ),
            (
                "installAction",
                include_str!("../locales/pt-BR/installAction.json"),
                include_str!("../locales/en/installAction.json"),
            ),
            (
                "ui-app",
                include_str!("../locales/pt-BR/ui-app.json"),
                include_str!("../locales/en/ui-app.json"),
            ),
            (
                "ui-game-details-tabs",
                include_str!("../locales/pt-BR/ui-game-details-tabs.json"),
                include_str!("../locales/en/ui-game-details-tabs.json"),
            ),
            (
                "ui-game-performance-panel",
                include_str!("../locales/pt-BR/ui-game-performance-panel.json"),
                include_str!("../locales/en/ui-game-performance-panel.json"),
            ),
            (
                "ui-winetricks-modal",
                include_str!("../locales/pt-BR/ui-winetricks-modal.json"),
                include_str!("../locales/en/ui-winetricks-modal.json"),
            ),
            (
                "ui-modern-game-options",
                include_str!("../locales/pt-BR/ui-modern-game-options.json"),
                include_str!("../locales/en/ui-modern-game-options.json"),
            ),
            (
                "ui-game-benchmark-view",
                include_str!("../locales/pt-BR/ui-game-benchmark-view.json"),
                include_str!("../locales/en/ui-game-benchmark-view.json"),
            ),
            (
                "ui-steam-pending-actions",
                include_str!("../locales/pt-BR/ui-steam-pending-actions.json"),
                include_str!("../locales/en/ui-steam-pending-actions.json"),
            ),
            (
                "ui-peli-run-profile",
                include_str!("../locales/pt-BR/ui-peli-run-profile.json"),
                include_str!("../locales/en/ui-peli-run-profile.json"),
            ),
            (
                "ui-wine-dll-priorities",
                include_str!("../locales/pt-BR/ui-wine-dll-priorities.json"),
                include_str!("../locales/en/ui-wine-dll-priorities.json"),
            ),
            (
                "gameConfigurationBadges",
                include_str!("../locales/pt-BR/gameConfigurationBadges.json"),
                include_str!("../locales/en/gameConfigurationBadges.json"),
            ),
            (
                "ui-game-configuration-chips",
                include_str!("../locales/pt-BR/ui-game-configuration-chips.json"),
                include_str!("../locales/en/ui-game-configuration-chips.json"),
            ),
            (
                "ui-game-reset-panel",
                include_str!("../locales/pt-BR/ui-game-reset-panel.json"),
                include_str!("../locales/en/ui-game-reset-panel.json"),
            ),
            (
                "gameInfo",
                include_str!("../locales/pt-BR/gameInfo.json"),
                include_str!("../locales/en/gameInfo.json"),
            ),
            (
                "installation-steps",
                include_str!("../locales/pt-BR/installation-steps.json"),
                include_str!("../locales/en/installation-steps.json"),
            ),
            (
                "gameModes",
                include_str!("../locales/pt-BR/gameModes.json"),
                include_str!("../locales/en/gameModes.json"),
            ),
            (
                "ui-game-entry-modal",
                include_str!("../locales/pt-BR/ui-game-entry-modal.json"),
                include_str!("../locales/en/ui-game-entry-modal.json"),
            ),
            (
                "ui-launcher-install-wizard",
                include_str!("../locales/pt-BR/ui-launcher-install-wizard.json"),
                include_str!("../locales/en/ui-launcher-install-wizard.json"),
            ),
            (
                "gameGrid",
                include_str!("../locales/pt-BR/gameGrid.json"),
                include_str!("../locales/en/gameGrid.json"),
            ),
            (
                "ui-modern-library-filters",
                include_str!("../locales/pt-BR/ui-modern-library-filters.json"),
                include_str!("../locales/en/ui-modern-library-filters.json"),
            ),
            (
                "addons",
                include_str!("../locales/pt-BR/addons.json"),
                include_str!("../locales/en/addons.json"),
            ),
            (
                "credits",
                include_str!("../locales/pt-BR/credits.json"),
                include_str!("../locales/en/credits.json"),
            ),
            (
                "preferences",
                include_str!("../locales/pt-BR/preferences.json"),
                include_str!("../locales/en/preferences.json"),
            ),
        ] {
            sections.insert(name.into(), catalog(en, pt, language));
        }
        Self { sections, modern }
    }
    pub fn section(&self, section: &str, key: &str) -> String {
        self.sections
            .get(section)
            .and_then(|s| s.get(key))
            .cloned()
            .unwrap_or_else(|| key.into())
    }
    /// Texts of one section, for views that outlive the borrow of the shell.
    pub fn section_texts(&self, section: &str) -> BTreeMap<String, String> {
        self.sections.get(section).cloned().unwrap_or_default()
    }
    pub fn modern(&self, key: &str) -> String {
        self.modern.get(key).cloned().unwrap_or_else(|| key.into())
    }
}

// English is the base: a message missing from the selected catalog falls back to it
// instead of leaking an internal key.
fn catalog(en: &str, pt: &str, language: &str) -> BTreeMap<String, String> {
    let mut values: BTreeMap<String, String> =
        serde_json::from_str(en).expect("bundled English catalog");
    if language == "pt-BR" {
        values.extend(
            serde_json::from_str::<BTreeMap<String, String>>(pt)
                .expect("bundled Portuguese catalog"),
        );
    }
    values
}

#[cfg(test)]
mod tests;
