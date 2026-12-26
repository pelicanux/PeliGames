//! Native adapter for frozen, contextual reports.
use crate::DesktopServices;
pub use peligames_core::reports::{
    Context, Report,
    delivery::{Submission, prepare_report_submission, report_relay_configured},
};
impl DesktopServices {
    pub fn export_feature_report(&self, context: &Context) -> Result<Report, String> {
        let logs = self.game_logs(&context.path)?;
        peligames_core::reports::export(self.root(), context, &logs)
    }
    pub fn export_addon_report(&self, id: &str) -> Result<Report, String> {
        let overview = self.addon_overview().ok();
        let entry = overview
            .as_ref()
            .and_then(|o| o.entries().into_iter().find(|e| e.manifest.id == id));
        let installed = overview.as_ref().and_then(|o| o.state.addons.get(id));
        let name = entry
            .as_ref()
            .map(|e| format!("{} (v{})", e.manifest.name, e.manifest.version))
            .unwrap_or_else(|| {
                if id.is_empty() {
                    "Add-on Hub".into()
                } else {
                    id.into()
                }
            });
        let summary = serde_json::json!({
            "addon_id": id,
            "installed_version": installed.and_then(|a| a.selected.clone()),
            "enabled": installed.map(|a| a.enabled),
            "platform": overview.as_ref().map(|o| o.platform.clone()),
            "host_version": overview.as_ref().map(|o| o.host_version.clone()),
        });
        let context = Context {
            name,
            path: format!("addon:{}", if id.is_empty() { "hub" } else { id }),
            category: "Add-on Hub".into(),
            launcher: "PeliGames Add-on Hub".into(),
            proton: String::new(),
            advanced: serde_json::Value::Null,
        };
        let logs = peligames_core::game_logs::GameLogs {
            current: serde_json::to_string_pretty(&summary).unwrap_or_default(),
            previous: String::new(),
        };
        peligames_core::reports::export(self.root(), &context, &logs)
    }
    pub fn send_reviewed_report(&self, submission: Submission) -> Result<Option<String>, String> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?
            .block_on(peligames_core::reports::delivery::send_reviewed_report(
                submission,
            ))
    }
}
