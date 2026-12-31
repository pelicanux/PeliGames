//! Native Matrix community, voice, screen-sharing, and desktop shortcut core.
pub mod audio;
pub mod call;
pub mod channel_settings;
pub mod chat;
pub mod friends;
pub mod gifs;
pub mod rtc;
pub mod screen;
pub mod screen_audio;
pub mod shortcuts;
pub mod temporary;
pub mod voice;

/// Installs the process-wide Rustls crypto provider needed by LiveKit and Matrix HTTPS clients.
pub fn choose_tls_backend() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

#[cfg(test)]
mod tests {
    use super::choose_tls_backend;

    #[test]
    fn tls_provider_installs_idempotently() {
        choose_tls_backend();
        choose_tls_backend();
        assert!(rustls::crypto::CryptoProvider::get_default().is_some());
    }
}
