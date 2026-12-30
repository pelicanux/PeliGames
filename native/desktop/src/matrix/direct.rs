//! The files of a conversation between two people.
use super::{attachment::kind_of, gallery::chosen_folder};
use crate::{DesktopServices, proton::runtime};
use peligames_core::matrix::chat::{Document, Transfer, fetch_file, send_document};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

/// The server says how much it takes. This is only for a file that would not fit in the memory.
const MOST: usize = 512 * 1024 * 1024;
const LETTERS: usize = 120;

/// Where a file that was received is put, unless the person chooses another place.
pub fn downloads_folder(home: &Path) -> PathBuf {
    chosen_folder(home, "XDG_DOWNLOAD_DIR", "Downloads")
}

/// The name that someone else gave to a file, without what could take it to another folder, hide
/// it or make it look like something else.
pub fn safe_name(name: &str) -> String {
    // The marks that turn the direction of the text hide the real extension.
    let turns = |letter: char| matches!(letter, '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last.chars().filter(|c| !c.is_control() && !turns(*c)).collect();
    let clean = clean.trim_matches(['.', ' ']);
    let letters = clean.chars().count();
    match clean {
        "" => "arquivo".into(),
        // The end has the extension.
        _ => clean.chars().skip(letters.saturating_sub(LETTERS)).collect(),
    }
}

fn read(path: &Path) -> Result<Document, String> {
    let known = fs::metadata(path).map_err(|error| error.to_string())?;
    if !known.is_file() {
        return Err("Escolha um arquivo, e não uma pasta.".into());
    }
    if known.len() == 0 {
        return Err("Este arquivo está vazio.".into());
    }
    if known.len() > MOST as u64 {
        return Err(format!("Escolha um arquivo de até {} MB.", MOST / 1024 / 1024));
    }
    let name = safe_name(&path.file_name().unwrap_or_default().to_string_lossy());
    Ok(Document { name, bytes: fs::read(path).map_err(|error| error.to_string())? })
}

impl DesktopServices {
    /// Sends the file at `path`. Pictures, GIFs and videos go as the ones of a post do, without
    /// what they say about where they were made.
    pub fn matrix_say_file(
        &self,
        room: &str,
        path: &Path,
        transfer: Arc<Transfer>,
    ) -> Result<String, String> {
        if kind_of(path).is_some() {
            return self.matrix_post(room, "", &[path.to_owned()], None, transfer);
        }
        let document = read(path)?;
        transfer.check()?;
        runtime()?.block_on(send_document(room, document, transfer))
    }

    /// Brings the file at `mxc` to `path`, which is only there once it is whole.
    pub fn matrix_keep_file(
        &self,
        mxc: &str,
        path: &Path,
        transfer: &Transfer,
    ) -> Result<(), String> {
        let bytes = runtime()?.block_on(fetch_file(mxc, MOST, transfer))?;
        keep(path, &bytes)
    }
}

fn keep(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let folder = path.parent().ok_or("Pasta indisponível.")?;
    let failed = |error: std::io::Error| format!("Não foi possível salvar o arquivo: {error}");
    let mut incoming =
        tempfile::Builder::new().prefix(".peligames-").tempfile_in(folder).map_err(failed)?;
    std::io::Write::write_all(&mut incoming, bytes).map_err(failed)?;
    incoming.persist(path).map(drop).map_err(|error| failed(error.error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_received_file_stays_in_its_folder() {
        assert_eq!(safe_name("Meu save.zip"), "Meu save.zip");
        assert_eq!(safe_name("../../.bashrc"), "bashrc");
        assert_eq!(safe_name("C:\\jogos\\a.log"), "a.log");
        assert_eq!(safe_name("foto\u{202e}gpj.exe\n"), "fotogpj.exe");
        assert_eq!(safe_name("/.."), "arquivo");
        let long = safe_name(&format!("{}.zip", "a".repeat(300)));
        assert!(long.ends_with(".zip") && long.chars().count() == LETTERS);
    }

    #[test]
    fn a_file_is_read_and_kept_whole() {
        let home = tempfile::tempdir().unwrap();
        let (sent, kept) = (home.path().join("a.log"), home.path().join("b.log"));
        assert!(read(home.path()).is_err(), "a folder is not sent");
        fs::write(&sent, "").unwrap();
        assert!(read(&sent).is_err(), "nothing to send");
        fs::write(&sent, "linha").unwrap();
        let document = read(&sent).unwrap();
        assert_eq!((document.name.as_str(), document.bytes.as_slice()), ("a.log", &b"linha"[..]));
        keep(&kept, &document.bytes).unwrap();
        assert_eq!(fs::read(&kept).unwrap(), b"linha");
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 2);
    }
}
