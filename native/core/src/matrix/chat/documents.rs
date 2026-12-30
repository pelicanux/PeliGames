//! A file of any kind that is sent in a conversation, as it is.
use super::media::publish;
use super::posts::{Transfer, limit, send_file, too_big};
use serde_json::{Value, json};
use std::sync::Arc;

pub struct Document {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// What a file is, by its name. The other side only trusts it to choose a drawing.
fn mime_of(name: &str) -> &'static str {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase());
    match extension.as_deref().unwrap_or_default() {
        "txt" | "log" | "ini" | "cfg" | "md" => "text/plain",
        "json" => "application/json",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "7z" => "application/x-7z-compressed",
        "rar" => "application/vnd.rar",
        "mp3" => "audio/mpeg",
        "ogg" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        _ => "application/octet-stream",
    }
}

fn content(name: &str, mime: &str, size: usize, url: &str) -> Value {
    let msgtype = if mime.starts_with("audio/") { "m.audio" } else { "m.file" };
    json!({
        "msgtype": msgtype, "body": name, "filename": name, "url": url,
        "info": { "mimetype": mime, "size": size }
    })
}

pub async fn send_document(
    room: &str,
    document: Document,
    transfer: Arc<Transfer>,
) -> Result<String, String> {
    let Document { name, bytes } = document;
    let size = bytes.len();
    let limit = transfer.or_cancel(limit()).await?;
    if let Some(error) = too_big(size as u64, limit) {
        return Err(error);
    }
    transfer.begin(size as u64);
    let mime = mime_of(&name);
    let url = transfer.or_cancel(send_file(&name, mime, bytes, &transfer)).await?;
    transfer.check()?;
    publish(room, &content(&name, mime, size, &url)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrix::chat::{TimelineItem, chat_event};

    #[test]
    fn a_file_is_read_with_its_name_and_its_size() {
        let mime = mime_of("Save 01.ZIP");
        let event = json!({
            "type": "m.room.message", "event_id": "$a", "sender": "@ana:x",
            "content": content("Save 01.ZIP", mime, 9, "mxc://x/a")
        });
        let Some(TimelineItem::Message(message)) = chat_event(&event) else { panic!() };
        assert_eq!((message.msgtype.as_str(), message.size), ("m.file", Some(9)));
        assert_eq!(message.filename.as_deref(), Some("Save 01.ZIP"));
        assert_eq!((message.caption(), message.media()), (None, None));
        assert_eq!(content("a.ogg", mime_of("a.ogg"), 1, "")["msgtype"], "m.audio");
        assert_eq!(mime_of("sem extensão"), "application/octet-stream");
    }
}
