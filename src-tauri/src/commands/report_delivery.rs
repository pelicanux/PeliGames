//! Tauri adapter; report validation and delivery are shared with the native host.
#[path = "../../../native/core/src/reports/privacy_adapter.rs"]
pub(super) mod privacy;
#[path = "../../../native/core/src/reports/delivery.rs"]
mod shared;
pub use shared::Submission;
pub(super) use shared::MAX_REPORT_BYTES;
#[tauri::command]
pub fn report_relay_configured() -> bool {
    shared::report_relay_configured()
}
#[tauri::command]
pub fn prepare_report_submission(
    title: String,
    description: String,
    discord: String,
    version: String,
    report: String,
) -> Result<Submission, String> {
    shared::prepare_report_submission(title, description, discord, version, report)
}
#[tauri::command]
pub async fn send_reviewed_report(submission: Submission) -> Result<Option<String>, String> {
    shared::send_reviewed_report(submission).await
}
