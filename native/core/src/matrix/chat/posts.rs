//! What is posted in the gallery of the community: a text and, when the person wants, a picture,
//! a GIF or a video.
use super::media::{publish, receive, upload_url};
use super::models::*;
use crate::connections::matrix_account::{checked, client, get, session};
use bytes::Bytes;
use http_body::{Body, Frame, SizeHint};
use serde_json::{Value, json};
use std::{
    convert::Infallible,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    task::{Context, Poll},
    time::Duration,
};

/// How many letters a post may have.
pub const POST_LETTERS: usize = 1000;
/// What the server takes when it does not say.
const USUAL_LIMIT: u64 = 50 * 1024 * 1024;
/// A video on a slow connection takes its time. Who waits can cancel.
const LONGEST: Duration = Duration::from_secs(60 * 60);
const PIECE: usize = 32 * 1024;

/// A JPEG picture.
#[derive(Clone, Debug)]
pub struct Picture {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// A file ready to be posted. Its name in the computer of the person is not here.
#[derive(Clone, Debug)]
pub struct Attachment {
    pub kind: MediaKind,
    pub mime: &'static str,
    pub extension: &'static str,
    pub bytes: Vec<u8>,
    pub size: Option<(u32, u32)>,
    /// What is seen of a video before it plays.
    pub preview: Option<Picture>,
}

impl Attachment {
    fn name(&self) -> String {
        format!("gameplay.{}", self.extension)
    }
}

/// How much of a file already went or came, for who waits for it, who may also cancel it.
#[derive(Debug, Default)]
pub struct Transfer {
    done: AtomicU64,
    total: AtomicU64,
    cancelled: AtomicBool,
}

impl Transfer {
    pub fn done(&self) -> u64 {
        self.done.load(Relaxed)
    }

    /// `None` before it is known.
    pub fn total(&self) -> Option<u64> {
        Some(self.total.load(Relaxed)).filter(|total| *total > 0)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    pub fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Relaxed) {
            return Err("Cancelado.".into());
        }
        Ok(())
    }

    pub(super) fn begin(&self, total: u64) {
        self.done.store(0, Relaxed);
        self.total.store(total, Relaxed);
    }

    pub(super) fn advance(&self, bytes: usize) {
        self.done.fetch_add(bytes as u64, Relaxed);
    }

    /// Does `work` until it ends or is cancelled, even when the connection is stuck.
    pub(super) async fn or_cancel<T>(
        &self,
        work: impl Future<Output = Result<T, String>>,
    ) -> Result<T, String> {
        let cancelled = async {
            loop {
                if let Err(error) = self.check() {
                    return error;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        };
        tokio::select! {
            result = work => result,
            error = cancelled => Err(error),
        }
    }
}

/// A file on its way, which counts what already went.
struct Outgoing {
    left: Bytes,
    transfer: Arc<Transfer>,
}

impl Body for Outgoing {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        if self.left.is_empty() {
            return Poll::Ready(None);
        }
        let size = self.left.len().min(PIECE);
        let piece = self.left.split_to(size);
        self.transfer.advance(size);
        Poll::Ready(Some(Ok(Frame::data(piece))))
    }

    fn is_end_stream(&self) -> bool {
        self.left.is_empty()
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.left.len() as u64)
    }
}

/// The largest file that the server takes.
pub(super) async fn limit() -> Result<u64, String> {
    let data = session().await?;
    let config = get("/_matrix/client/v1/media/config", &data.access_token).await;
    let said = config.ok().flatten().and_then(|config| config["m.upload.size"].as_u64());
    Ok(said.unwrap_or(USUAL_LIMIT))
}

pub(super) fn too_big(size: u64, limit: u64) -> Option<String> {
    let megabytes = |bytes: u64| bytes as f64 / (1024. * 1024.);
    (size > limit).then(|| {
        format!(
            "O arquivo tem {:.0} MB e o servidor da comunidade aceita até {:.0} MB. Escolha um menor.",
            megabytes(size).ceil(),
            megabytes(limit).floor()
        )
    })
}

pub(super) async fn send_file(
    name: &str,
    mime: &str,
    bytes: Vec<u8>,
    transfer: &Arc<Transfer>,
) -> Result<String, String> {
    let data = session().await?;
    let body = Outgoing { left: bytes.into(), transfer: transfer.clone() };
    let sending = client()?
        .post(upload_url(name))
        .bearer_auth(&data.access_token)
        .header("Content-Type", mime)
        .timeout(LONGEST)
        .body(reqwest::Body::wrap(body))
        .send();
    let response = sending.await.map_err(|_| "Não foi possível enviar o arquivo.".to_string())?;
    super::media::uploaded(checked(response).await?).await
}

/// Sends the bytes of `file`, which are not needed after it. Returns where it is and its size.
async fn send_attachment(
    file: &mut Attachment,
    transfer: &Arc<Transfer>,
) -> Result<(String, usize), String> {
    let bytes = std::mem::take(&mut file.bytes);
    let size = bytes.len();
    let name = file.name();
    let sending = send_file(&name, file.mime, bytes, transfer);
    Ok((transfer.or_cancel(sending).await?, size))
}

/// Posts `text`, with a file or some pictures when there are any.
pub async fn send_post(
    room: &str,
    text: &str,
    files: Vec<Attachment>,
    game: Option<&str>,
    transfer: Arc<Transfer>,
) -> Result<String, String> {
    let text: String = text.trim().chars().take(POST_LETTERS).collect();
    if text.is_empty() && files.is_empty() {
        return Err("Escreva algo ou adicione uma imagem, um GIF ou um vídeo.".into());
    }
    if files.len() > POST_PICTURES {
        return Err(format!("Um post pode ter até {POST_PICTURES} imagens."));
    }
    if files.len() > 1 && files.iter().any(|file| file.kind == MediaKind::Video) {
        return Err("Um vídeo vai sozinho no post.".into());
    }
    let mut files = files.into_iter();
    let content = match files.next() {
        None => text_content(&text, game),
        Some(mut file) => {
            let limit = transfer.or_cancel(limit()).await?;
            let sizes: Vec<_> = std::iter::once(&file)
                .chain(files.as_slice())
                .map(|file| file.bytes.len() as u64)
                .collect();
            if let Some(error) = sizes.iter().find_map(|size| too_big(*size, limit)) {
                return Err(error);
            }
            // A video without its picture is still a video.
            let preview = match &file.preview {
                Some(preview) => {
                    let small = Arc::new(Transfer::default());
                    let sending =
                        send_file("preview.jpg", "image/jpeg", preview.bytes.clone(), &small);
                    transfer.or_cancel(sending).await.ok()
                }
                None => None,
            };
            transfer.check()?;
            transfer.begin(sizes.iter().sum());
            let (url, size) = send_attachment(&mut file, &transfer).await?;
            let first = file_content(&file, size, &url, preview.as_deref(), &text, game);
            let mut more = vec![];
            for mut file in files {
                let (url, size) = send_attachment(&mut file, &transfer).await?;
                more.push(json!({ "url": url, "info": file_info(&file, size) }));
            }
            with_more(first, more)
        }
    };
    transfer.check()?;
    publish(room, &content).await
}

/// `sent` has the first file, and gets the other pictures.
fn with_more(mut sent: Value, more: Vec<Value>) -> Value {
    if !more.is_empty() {
        sent[MORE_KEY] = json!(more);
    }
    sent
}

fn file_info(file: &Attachment, size: usize) -> Value {
    let mut info = json!({ "mimetype": file.mime, "size": size });
    if let Some((width, height)) = file.size {
        info["w"] = json!(width);
        info["h"] = json!(height);
    }
    info
}

fn with_game(mut content: Value, game: Option<&str>) -> Value {
    if let Some(game) = game.and_then(clean_activity) {
        content[GAME_KEY] = json!(game);
    }
    content
}

fn text_content(text: &str, game: Option<&str>) -> Value {
    with_game(json!({ "msgtype": "m.text", "body": text }), game)
}

fn file_content(
    file: &Attachment,
    size: usize,
    url: &str,
    preview: Option<&str>,
    text: &str,
    game: Option<&str>,
) -> Value {
    let mut info = file_info(file, size);
    if let Some((url, picture)) = preview.zip(file.preview.as_ref()) {
        info["thumbnail_url"] = json!(url);
        info["thumbnail_info"] = json!({
            "mimetype": "image/jpeg", "size": picture.bytes.len(),
            "w": picture.width, "h": picture.height
        });
    }
    let name = file.name();
    // Other clients show the body as the caption when it is not the name of the file.
    let body = if text.is_empty() { &name } else { text };
    let msgtype = if file.kind == MediaKind::Video { "m.video" } else { "m.image" };
    let content = json!({
        "msgtype": msgtype, "body": body, "filename": name, "url": url, "info": info
    });
    with_game(content, game)
}

/// Brings a posted file whole, of up to `most` bytes.
pub async fn fetch_file(mxc: &str, most: usize, transfer: &Transfer) -> Result<Vec<u8>, String> {
    let receiving = receive(mxc, None, most, Some((transfer, LONGEST)));
    let received = transfer.or_cancel(receiving).await?;
    received.map(|(_, bytes)| bytes).ok_or_else(|| "O arquivo não está mais disponível.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(content: Value) -> ChatMessage {
        let event = json!({
            "type": "m.room.message", "event_id": "$a", "sender": "@ana:x", "content": content
        });
        match chat_event(&event) {
            Some(TimelineItem::Message(message)) => message,
            other => panic!("{other:?}"),
        }
    }

    fn file(kind: MediaKind, mime: &'static str, extension: &'static str) -> Attachment {
        let preview = Picture { bytes: vec![1], width: 4, height: 3 };
        let preview = (kind == MediaKind::Video).then_some(preview);
        Attachment { kind, mime, extension, bytes: vec![], size: Some((4, 3)), preview }
    }

    #[test]
    fn a_post_is_read_with_its_text_its_file_and_its_game() {
        let message = read(text_content("Zerei!", Some("Hades")));
        assert_eq!((message.caption(), message.game.as_deref()), (Some("Zerei!"), Some("Hades")));
        assert_eq!(message.media(), None);

        let picture = file(MediaKind::Picture, "image/jpeg", "jpg");
        let message = read(file_content(&picture, 9, "mxc://x/a", None, "Olha", None));
        assert_eq!((message.caption(), message.media()), (Some("Olha"), Some(MediaKind::Picture)));
        assert_eq!(message.url.as_deref(), Some("mxc://x/a"));
        let message = read(file_content(&picture, 9, "mxc://x/a", None, "", None));
        assert_eq!((message.caption(), message.game.as_deref()), (None, None));
        assert_eq!(message.more, vec![]);

        let gif = file(MediaKind::Gif, "image/gif", "gif");
        let message = read(file_content(&gif, 9, "mxc://x/a", None, "", None));
        assert_eq!(message.media(), Some(MediaKind::Gif));

        let video = file(MediaKind::Video, "video/mp4", "mp4");
        let message = read(file_content(&video, 9, "mxc://x/a", Some("mxc://x/b"), "", None));
        assert_eq!(message.media(), Some(MediaKind::Video));
        assert_eq!((message.caption(), message.preview()), (None, Some("mxc://x/b")));
        let message = read(file_content(&video, 9, "mxc://x/a", None, "", None));
        assert_eq!(message.preview(), None, "the video is not a picture");
    }

    #[test]
    fn a_post_has_other_pictures_after_the_first() {
        let first = file(MediaKind::Picture, "image/jpeg", "jpg");
        let first = file_content(&first, 9, "mxc://x/a", None, "", None);
        let one = |url: &str, mime: &str| json!({ "url": url, "info": { "mimetype": mime } });
        let more = vec![
            one("mxc://x/b", "image/jpeg"),
            one("https://x/c", "image/jpeg"),
            one("mxc://x/d", "video/mp4"),
            one("mxc://x/e", "image/gif"),
        ];
        let message = read(with_more(first.clone(), more));
        assert_eq!(message.url.as_deref(), Some("mxc://x/a"));
        let picture = |kind, url: &str| MorePicture { kind, url: url.into() };
        let seen = [picture(MediaKind::Picture, "mxc://x/b"), picture(MediaKind::Gif, "mxc://x/e")];
        assert_eq!(message.more, seen);
        let many = vec![one("mxc://x/b", "image/png"); 40];
        assert_eq!(read(with_more(first, many)).more.len(), POST_PICTURES - 1);
    }

    #[test]
    fn a_file_over_the_limit_says_both_sizes() {
        assert_eq!(too_big(5, 5), None);
        let error = too_big(61 * 1024 * 1024, USUAL_LIMIT).unwrap();
        assert!(error.contains("61 MB") && error.contains("50 MB"), "{error}");
    }

    #[test]
    fn what_goes_is_counted_and_what_is_cancelled_ends() {
        let transfer = Arc::new(Transfer::default());
        assert_eq!(transfer.total(), None);
        transfer.begin(PIECE as u64 + 1);
        let mut body = Outgoing { left: vec![7; PIECE + 1].into(), transfer: transfer.clone() };
        assert_eq!(body.size_hint().exact(), Some(PIECE as u64 + 1));
        let mut context = Context::from_waker(std::task::Waker::noop());
        let mut next = || Pin::new(&mut body).poll_frame(&mut context);
        assert!(matches!(next(), Poll::Ready(Some(Ok(_)))));
        assert_eq!(transfer.done(), PIECE as u64);
        assert!(matches!(next(), Poll::Ready(Some(Ok(_)))));
        assert!(matches!(next(), Poll::Ready(None)));
        assert_eq!(Some(transfer.done()), transfer.total());

        transfer.cancel();
        let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let stuck = std::future::pending::<Result<(), String>>();
        assert!(runtime.block_on(transfer.or_cancel(stuck)).is_err());
    }
}
