//! Whether the overlay can run in a game, before the person turns it on.
use crate::{
    analyzer::{analyze_pe_header, scan_directory_for_exe},
    game_executable::best_executable_dir,
};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

/// Flatpak Steam runs its own copy of the overlay; the other sandboxes cannot read one.
pub fn reaches_launcher(launcher: &str, flatpak: bool) -> bool {
    !flatpak || launcher == "Steam"
}

/// MangoHud applies the unfocused FPS limit, and a command names the program of this computer,
/// which a sandbox may not have: the game would not open.
pub fn limits_unfocused_fps(flatpak: bool) -> bool {
    !flatpak
}

/// `sandboxed` is a game of a Flatpak launcher that cannot read the overlay.
pub fn check_game(
    directory: &Path,
    executable: Option<&str>,
    sandboxed: bool,
) -> Result<(), String> {
    if sandboxed {
        return Err("O overlay interno ainda não está disponível no Flatpak.".into());
    }
    if !super::bundled() {
        return Err(super::MISSING.into());
    }
    let directory = directory
        .canonicalize()
        .map_err(|_| "Pasta do jogo indisponível. Verifique a montagem do disco.")?;
    let executable = executable
        .map(PathBuf::from)
        .and_then(|path| path.canonicalize().ok())
        .filter(|path| path.is_file() && path.starts_with(&directory))
        .or_else(|| {
            best_executable_dir(&directory, 5).and_then(|folder| scan_directory_for_exe(&folder))
        })
        .or_else(|| scan_directory_for_exe(&directory));
    let architecture = executable.as_deref().and_then(analyze_pe_header);
    match (architecture.as_deref(), executable) {
        (Some("64-bits"), _) => Ok(()),
        // A 32-bit Windows game draws through a 64-bit Linux process under the new WoW64, so its
        // own architecture cannot rule the overlay out.
        (Some("32-bits"), Some(path)) if windows(&path) => Ok(()),
        (Some("32-bits"), _) => Err("Processos Linux de 32 bits ainda não são suportados pelo overlay. O teste WoW64 é destinado a executáveis Windows.".into()),
        _ => Err("Não foi possível confirmar a arquitetura do executável deste jogo. O MAKO pode ser usado sem o overlay.".into()),
    }
}

fn windows(path: &Path) -> bool {
    let mut magic = [0; 2];
    fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut magic))
        .is_ok()
        && &magic == b"MZ"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_32_bit_games_can_opt_in_for_wow64_testing() {
        let root =
            std::env::temp_dir().join(format!("peligames-overlay-abi-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let exe = root.join("Game.exe");
        let check = |bytes: &[u8], sandboxed| {
            fs::write(&exe, bytes).unwrap();
            check_game(&root, exe.to_str(), sandboxed)
        };
        let mut bytes = vec![0u8; 512];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&64u32.to_le_bytes());
        bytes[64..68].copy_from_slice(b"PE\0\0");
        for machine in [0x8664u16, 0x014c] {
            bytes[68..70].copy_from_slice(&machine.to_le_bytes());
            check(&bytes, false).unwrap();
            assert!(check(&bytes, true).unwrap_err().contains("Flatpak"));
        }
        bytes[68..70].copy_from_slice(&0xffffu16.to_le_bytes());
        assert!(check(&bytes, false).unwrap_err().contains("arquitetura"));
        // Allowing 32-bit Windows games must not allow 32-bit Linux ones.
        bytes[..4].copy_from_slice(b"\x7fELF");
        bytes[4] = 1;
        assert!(check(&bytes, false).unwrap_err().contains("Linux de 32 bits"));
        bytes[4] = 2;
        check(&bytes, false).unwrap();
        assert!(check_game(&root.join("missing"), exe.to_str(), false).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
