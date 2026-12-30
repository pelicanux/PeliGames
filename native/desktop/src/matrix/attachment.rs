//! A file of this computer that is posted: a picture, a GIF or a video. What the file says about
//! where and how it was made stays here.
use crate::chosen_image;
use image::{
    DynamicImage, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder, imageops::FilterType,
};
use peligames_core::{
    appimage::outside_appimage,
    matrix::chat::{Attachment, MediaKind, Picture},
};
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
    process::{Command, Stdio},
};

const LIMITS: chosen_image::Limits = chosen_image::Limits { megabytes: 60, side: 8192 };
const SIZE: u32 = 1920;
const QUALITY: u8 = 86;
/// It goes as it is, to still move, and everyone keeps all of it in memory.
pub const GIF_MEGABYTES: u64 = 8;
const GIF_SIDE: u32 = 2048;
/// The server says how much it takes. This is only for a file that would not fit in the memory.
const VIDEO_MEGABYTES: u64 = 512;
const PREVIEW: u32 = 640;

/// The extensions of each kind.
pub fn extensions(kind: MediaKind) -> &'static [&'static str] {
    match kind {
        MediaKind::Picture => &["png", "jpg", "jpeg", "webp"],
        MediaKind::Gif => &["gif"],
        MediaKind::Video => &["mp4", "webm", "mkv", "mov"],
    }
}

/// What a file says that it is, by its name.
pub fn kind_of(path: &Path) -> Option<MediaKind> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let kinds = [MediaKind::Picture, MediaKind::Gif, MediaKind::Video];
    kinds.into_iter().find(|kind| extensions(*kind).contains(&extension.as_str()))
}

/// What is posted.
pub(super) fn prepare(path: &Path) -> Result<Attachment, String> {
    match kind_of(path) {
        Some(MediaKind::Picture) => picture(path),
        Some(MediaKind::Gif) => gif(path),
        Some(MediaKind::Video) => video(path),
        None => Err("Escolha uma imagem, um GIF ou um vídeo.".into()),
    }
}

/// A small copy, as a JPEG, to know the file by.
pub fn preview(path: &Path) -> Result<Vec<u8>, String> {
    let whole = match kind_of(path) {
        Some(MediaKind::Gif) => first_frame(&read_gif(path)?)?,
        Some(MediaKind::Video) => frame(path).ok_or("Vídeo sem prévia.")?,
        _ => chosen_image::read(path, LIMITS)?,
    };
    Ok(jpeg(whole.thumbnail(PREVIEW, PREVIEW))?.bytes)
}

fn picture(path: &Path) -> Result<Attachment, String> {
    let picture = chosen_image::read(path, LIMITS)?;
    let big = picture.width().max(picture.height()) > SIZE;
    let ready = jpeg(if big { picture.resize(SIZE, SIZE, FilterType::Lanczos3) } else { picture })?;
    Ok(Attachment {
        kind: MediaKind::Picture,
        mime: "image/jpeg",
        extension: "jpg",
        size: Some((ready.width, ready.height)),
        bytes: ready.bytes,
        preview: None,
    })
}

fn gif(path: &Path) -> Result<Attachment, String> {
    let bytes = read_gif(path)?;
    let first = first_frame(&bytes)?;
    Ok(Attachment {
        kind: MediaKind::Gif,
        mime: "image/gif",
        extension: "gif",
        size: Some((first.width(), first.height())),
        bytes,
        preview: None,
    })
}

fn read_gif(path: &Path) -> Result<Vec<u8>, String> {
    let size = fs::metadata(path).map_err(|error| error.to_string())?.len();
    if size > GIF_MEGABYTES * 1024 * 1024 {
        return Err(format!("Escolha um GIF de até {GIF_MEGABYTES} MB."));
    }
    fs::read(path).map_err(|error| error.to_string())
}

fn first_frame(gif: &[u8]) -> Result<DynamicImage, String> {
    let reader = ImageReader::with_format(Cursor::new(gif), ImageFormat::Gif);
    chosen_image::decode(reader, GIF_SIDE)
}

fn video(path: &Path) -> Result<Attachment, String> {
    let size = fs::metadata(path).map_err(|error| error.to_string())?.len();
    if size > VIDEO_MEGABYTES * 1024 * 1024 {
        return Err(format!("Escolha um vídeo de até {VIDEO_MEGABYTES} MB."));
    }
    let mut start = [0; 64];
    let read = fs::File::open(path)
        .and_then(|file| file.take(64).read(&mut start))
        .map_err(|error| error.to_string())?;
    let (mime, extension) =
        format_of(&start[..read]).ok_or("Escolha um vídeo MP4, WebM, MKV ou MOV.")?;
    let first = frame(path);
    let bytes = without_details(path, extension)
        .map_or_else(|| fs::read(path).map_err(|error| error.to_string()), Ok)?;
    Ok(Attachment {
        kind: MediaKind::Video,
        mime,
        extension,
        size: first.as_ref().map(|first| (first.width(), first.height())),
        bytes,
        preview: first.and_then(|first| jpeg(first.thumbnail(1280, 1280)).ok()),
    })
}

/// The type of a video and its extension, by what is inside it.
pub(super) fn format_of(start: &[u8]) -> Option<(&'static str, &'static str)> {
    if start.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        let webm = start.windows(4).any(|piece| piece == b"webm");
        return Some(if webm { ("video/webm", "webm") } else { ("video/x-matroska", "mkv") });
    }
    if start.get(4..8) != Some(b"ftyp") {
        return None;
    }
    match start.get(8..12)? {
        b"qt  " => Some(("video/quicktime", "mov")),
        // Pictures and sounds that are kept in the same way.
        b"heic" | b"heix" | b"mif1" | b"avif" | b"avis" | b"M4A " | b"M4B " => None,
        _ => Some(("video/mp4", "mp4")),
    }
}

/// The program that the computer may have. Without it a video is posted as it is and without a
/// picture.
fn ffmpeg(input: &Path) -> Command {
    let mut command = Command::new("ffmpeg");
    outside_appimage(&mut command);
    command.args(["-nostdin", "-v", "error", "-y", "-i"]).arg(input).stderr(Stdio::null());
    command
}

/// A picture of the first seconds of a video, one that says something about it.
fn frame(path: &Path) -> Option<DynamicImage> {
    let output = ffmpeg(path)
        .args(["-an", "-vf", "thumbnail=60", "-frames:v", "1", "-f", "image2pipe", "-c:v", "png"])
        .arg("-")
        .output()
        .ok()?;
    let reader = ImageReader::with_format(Cursor::new(output.stdout), ImageFormat::Png);
    chosen_image::decode(reader, LIMITS.side).ok()
}

/// The same video without its place, its date and what else was written in it.
fn without_details(path: &Path, extension: &str) -> Option<Vec<u8>> {
    let folder = tempfile::Builder::new().prefix("peligames-video-").tempdir().ok()?;
    let clean = folder.path().join("video").with_extension(extension);
    let done = ffmpeg(path)
        .args(["-map", "0:v:0", "-map", "0:a?", "-c", "copy", "-map_metadata", "-1"])
        .args(["-map_chapters", "-1"])
        .args(
            (extension != "webm" && extension != "mkv")
                .then_some(["-movflags", "+faststart"])
                .into_iter()
                .flatten(),
        )
        .arg(&clean)
        .stdout(Stdio::null())
        .status();
    done.ok().filter(|status| status.success())?;
    fs::read(clean).ok().filter(|bytes| !bytes.is_empty())
}

fn jpeg(picture: DynamicImage) -> Result<Picture, String> {
    let picture = picture.into_rgb8();
    let mut bytes = vec![];
    picture
        .write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, QUALITY))
        .map_err(|error| error.to_string())?;
    Ok(Picture { bytes, width: picture.width(), height: picture.height() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Frame, RgbImage, RgbaImage, codecs::gif::GifEncoder};

    #[test]
    fn a_picture_is_posted_smaller_and_another_file_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("big.png");
        RgbImage::new(3840, 2160).save(&path).unwrap();
        let ready = prepare(&path).unwrap();
        assert_eq!((ready.kind, ready.size), (MediaKind::Picture, Some((1920, 1080))));
        assert!(ready.bytes.starts_with(&[0xff, 0xd8]));
        assert!(preview(&path).unwrap().len() < ready.bytes.len());
        for name in ["text.png", "text.gif", "text.mp4", "text.txt"] {
            let text = folder.path().join(name);
            fs::write(&text, "text").unwrap();
            assert!(prepare(&text).is_err(), "{name}");
        }
    }

    #[test]
    fn a_gif_is_posted_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("dance.GIF");
        let mut bytes = vec![];
        let frames = (0..3).map(|_| Frame::new(RgbaImage::new(12, 8)));
        GifEncoder::new(&mut bytes).encode_frames(frames).unwrap();
        fs::write(&path, &bytes).unwrap();
        let ready = prepare(&path).unwrap();
        assert_eq!((ready.kind, ready.size), (MediaKind::Gif, Some((12, 8))));
        assert_eq!(ready.bytes, bytes);
        assert!(preview(&path).unwrap().starts_with(&[0xff, 0xd8]));

        fs::write(&path, vec![0; (GIF_MEGABYTES * 1024 * 1024) as usize + 1]).unwrap();
        assert!(prepare(&path).unwrap_err().contains("8 MB"));
    }

    #[test]
    fn a_video_is_known_by_what_is_inside_it() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("clip.mp4");
        // Not one that plays: it goes as it is and without a picture.
        let bytes = b"\0\0\0\x18ftypisom\0\0\0\0isomavc1";
        fs::write(&path, bytes).unwrap();
        let ready = prepare(&path).unwrap();
        assert_eq!((ready.kind, ready.mime), (MediaKind::Video, "video/mp4"));
        assert_eq!((ready.bytes.as_slice(), ready.size), (bytes.as_slice(), None));
        assert!(ready.preview.is_none() && preview(&path).is_err());

        let of = |start: &[u8]| format_of(start).map(|(_, extension)| extension);
        assert_eq!(of(b"\0\0\0\x18ftypqt  "), Some("mov"));
        assert_eq!(of(b"\0\0\0\x18ftypheic"), None);
        assert_eq!(of(b"\x1a\x45\xdf\xa3\x01\x42\x82\x84webm"), Some("webm"));
        assert_eq!(of(b"\x1a\x45\xdf\xa3\x01\x42\x82\x88matroska"), Some("mkv"));
        assert_eq!(of(b"#!/bin/sh\necho"), None);
    }
}
