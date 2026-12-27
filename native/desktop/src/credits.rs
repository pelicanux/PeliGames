//! Bounded offline reader of the license documents shipped with the launcher.
pub fn notices() -> Vec<String> {
    let documents = [
        (
            "PeliGames",
            "GPL-3.0-only · © 2026 Pelicano",
            include_str!("../../../LICENSE"),
        ),
        (
            "Verificação dos instaladores",
            "osslsigncode · OpenSSL · zlib",
            "Gerado ao empacotar o PeliGames: licenses/generated/Installer-Verifier-Notices.txt",
        ),
        (
            "Rust",
            "Bibliotecas do launcher, PeliRun e overlay",
            "Gerado ao empacotar o PeliGames: licenses/generated/Rust-Dependencies.txt",
        ),
        (
            "Overlay",
            "Atribuições do código adaptado",
            include_str!("../../../licenses/PeliGames-Overlay-NOTICES.md"),
        ),
        (
            "WebRTC · LiveKit",
            "Transmissão de tela",
            include_str!("../../../licenses/LiveKit-WebRTC-Third-Party.md"),
        ),
        (
            "musl libc",
            "MIT · auxiliar PeliRun",
            include_str!("../../../licenses/Musl-COPYRIGHT.txt"),
        ),
        (
            "Jersey 10",
            "OFL-1.1 · The Soft Type Project Authors",
            include_str!("../../app/assets/fonts/jersey-10/OFL.txt"),
        ),
        (
            "Inter",
            "OFL-1.1 · The Inter Project Authors",
            include_str!("../../app/assets/fonts/inter/OFL.txt"),
        ),
        (
            "Oxanium",
            "OFL-1.1 · The Oxanium Project Authors",
            include_str!("../../app/assets/fonts/oxanium/OFL.txt"),
        ),
        (
            "AppImage · Linux",
            "Avisos dos componentes nativos",
            include_str!("../../../licenses/AppImage-Native-Notices.txt"),
        ),
    ];
    let text = documents
        .into_iter()
        .map(|(name, label, text)| format!("{name}\n{label}\n\n{text}"))
        .collect::<Vec<_>>()
        .join("\n\n────────────────────────────────────────\n\n");
    paginate(&text)
}
pub fn paginate(text: &str) -> Vec<String> {
    let mut pages = Vec::new();
    let mut page = String::new();
    let (mut units, mut lines) = (0, 0);
    for c in text.chars() {
        if units + c.len_utf16() > 8192 || lines >= 128 {
            if page.ends_with('\r') && c == '\n' {
                page.pop();
                pages.push(std::mem::take(&mut page));
                page.push('\r');
                units = 1;
            } else {
                pages.push(std::mem::take(&mut page));
                units = 0;
            }
            lines = 0;
        }
        page.push(c);
        units += c.len_utf16();
        if c == '\n' {
            lines += 1;
        }
    }
    if !page.is_empty() || pages.is_empty() {
        pages.push(page);
    }
    pages
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legal_documents_are_complete_paginated_and_utf8_safe() {
        let text = format!("{}{}", "a\r\n".repeat(200), "🦆".repeat(9000));
        let pages = paginate(&text);
        assert_eq!(pages.concat(), text);
        assert!(
            pages
                .iter()
                .all(|p| p.encode_utf16().count() <= 8192 && p.lines().count() <= 128)
        );
        assert_eq!(paginate(""), vec![""]);
        assert!(notices().len() > 1);
    }
}
