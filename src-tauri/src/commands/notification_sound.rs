#[tauri::command]
pub fn play_notification_sound(volume:u32)->Result<bool,String>{peligames_core::notification_sound::play_notification_sound(volume)}
