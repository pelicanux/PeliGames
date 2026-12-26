pub use peligames_core::game_activity::{Activity,merge,epic_records};
use std::path::Path;
fn epic(home: &Path, activity: &mut Activity) {
    let games = super::epic_library::scan(home);
    for root in super::epic_library::roots(home) {
        let journal = super::epic_library::read_json(&root.join("playtime/journal.json")).unwrap_or_default();
        let last = super::epic_library::read_json(&root.join("last-played.json")).unwrap_or_default();
        let records = epic_records(&journal, &last);
        for game in &games {
            let Some(id) = game.external_id.as_deref() else { continue };
            let Ok((_, _, artifact)) = super::epic_library::parts(id) else { continue };
            if let Some(record) = records.get(artifact) { merge(activity, format!("Epic Games:native:{id}"), *record); }
        }
    }
}

fn collect()->Activity {
    let Some(home)=dirs::home_dir() else {return Activity::new();};
    let mut activity=crate::core::paths::app_path("playtime.json").map(|path|peligames_core::game_activity::read_at(&home,&path)).unwrap_or_default();
    epic(&home,&mut activity);activity
}
#[tauri::command]
pub async fn game_activity()->Result<Activity,String>{tauri::async_runtime::spawn_blocking(collect).await.map_err(|_|"Não foi possível ler o tempo de jogo.".into())}
