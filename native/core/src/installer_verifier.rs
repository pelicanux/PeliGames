//! Confirms who signed a launcher installer before it runs, with the osslsigncode embedded in
//! the program. No system installation, PATH lookup, persistent extraction or root is involved.
use std::{
    fs::File,
    io::{self, Read, Write},
    os::fd::{AsRawFd, FromRawFd},
    path::Path,
    process::Command,
};

const UNAVAILABLE: &str =
    "O verificador interno não está disponível nesta compilação do PeliGames.";
const REJECTED: &str = "Não foi possível confirmar a assinatura e o fornecedor do instalador. Nenhum executável foi iniciado.";

/// A verifier program held in a sealed, anonymous file while this value lives.
#[derive(Debug)]
pub struct Verifier {
    executable: File,
}

impl Verifier {
    /// The osslsigncode embedded by `installer_verifier.rs` of the build script.
    pub fn embedded() -> Result<Self, String> {
        let payload = include_bytes!(env!("PELIGAMES_INSTALLER_VERIFIER_EMBEDDED"));
        if payload.is_empty() {
            return Err(UNAVAILABLE.into());
        }
        Self::load(
            flate2::read::GzDecoder::new(payload.as_slice()),
            env!("PELIGAMES_INSTALLER_VERIFIER_VERSION"),
        )
    }

    /// Prepares `program` and confirms that it runs and is the expected osslsigncode version.
    pub fn load(mut program: impl Read, version: &str) -> Result<Self, String> {
        let flags = libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING;
        let name = c"peligames-installer-verifier".as_ptr();
        let mut fd = unsafe { libc::memfd_create(name, flags | libc::MFD_EXEC) };
        // MFD_EXEC is required by hardened kernels; older kernels predate the flag.
        if fd < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::EINVAL) {
            fd = unsafe { libc::memfd_create(name, flags) };
        }
        if fd < 0 {
            return Err(format!(
                "Não foi possível preparar o verificador interno: {}",
                io::Error::last_os_error()
            ));
        }
        // SAFETY: the descriptor was just created and has no other owner.
        let mut executable = unsafe { File::from_raw_fd(fd) };
        io::copy(&mut program, &mut executable)
            .map_err(|e| format!("Verificador interno inválido: {e}"))?;
        executable.flush().map_err(|e| e.to_string())?;
        let seals =
            libc::F_SEAL_SEAL | libc::F_SEAL_SHRINK | libc::F_SEAL_GROW | libc::F_SEAL_WRITE;
        if unsafe { libc::fcntl(fd, libc::F_ADD_SEALS, seals) } < 0 {
            return Err(format!(
                "Não foi possível proteger o verificador interno: {}",
                io::Error::last_os_error()
            ));
        }
        let verifier = Self { executable };
        let output = verifier
            .command()
            .arg("--version")
            .output()
            .map_err(|e| format!("Não foi possível iniciar o verificador interno: {e}"))?;
        if !output.status.success()
            || !String::from_utf8_lossy(&output.stdout).contains(&format!("osslsigncode {version}"))
        {
            return Err(UNAVAILABLE.into());
        }
        Ok(verifier)
    }

    /// Accepts `installer` only with an intact signature, trusted by the certificate authorities
    /// of the system, from the publisher of the launcher called `id`.
    pub fn verify(&self, id: &str, installer: &Path) -> Result<(), String> {
        let authorities = [
            "/etc/ssl/certs/ca-certificates.crt",
            "/etc/pki/tls/certs/ca-bundle.crt",
            "/etc/ssl/ca-bundle.pem",
        ]
        .into_iter()
        .map(Path::new)
        .find(|path| path.is_file())
        .ok_or("Pacote de certificados CA não encontrado no sistema.")?;
        self.verify_with(authorities, id, installer)
    }

    fn verify_with(&self, authorities: &Path, id: &str, installer: &Path) -> Result<(), String> {
        // -index 0 restricts the check to the same signature whose signer is inspected.
        let output = self
            .command()
            .args(["verify", "-index", "0", "-CAfile"])
            .arg(authorities)
            .arg("-TSA-CAfile")
            .arg(authorities)
            .arg("-in")
            .arg(installer)
            .output()
            .map_err(|e| format!("Não foi possível verificar a assinatura do instalador: {e}"))?;
        let text = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() || !publisher_matches(id, &text) {
            return Err(REJECTED.into());
        }
        Ok(())
    }

    fn command(&self) -> Command {
        // This process keeps the sealed file open through the child's entire execution.
        let mut command = Command::new(format!(
            "/proc/{}/fd/{}",
            std::process::id(),
            self.executable.as_raw_fd()
        ));
        command
            .env_remove("LD_LIBRARY_PATH")
            .env_remove("LD_PRELOAD")
            .env_remove("LD_AUDIT")
            .env("OPENSSL_CONF", "/dev/null")
            .env_remove("OPENSSL_MODULES");
        command
    }
}

fn normalized(value: &str) -> String {
    value
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether the certificate that signed the installer belongs to the publisher of the launcher.
fn publisher_matches(id: &str, output: &str) -> bool {
    let expected: &[&str] = match id {
        "ubisoft-connect" => &["Ubisoft Entertainment", "Ubisoft Entertainment SA"],
        "ea-app" => &["Electronic Arts Inc.", "Electronic Arts, Inc."],
        "battle-net" => &["Blizzard Entertainment, Inc.", "Blizzard Entertainment Inc."],
        _ => return false,
    };
    let Some(subject) = output
        .split("Signer's certificate:")
        .nth(1)
        .and_then(|section| section.lines().find_map(|line| line.trim().strip_prefix("Subject:")))
    else {
        return false;
    };
    organization(subject)
        .map(|name| normalized(&name))
        .is_some_and(|name| expected.iter().any(|publisher| name == normalized(publisher)))
}

/// The only organization of a certificate subject.
fn organization(subject: &str) -> Option<String> {
    let subject = subject.trim();
    if subject.starts_with('/') {
        let (_, rest) = subject.split_once("/O=")?;
        return rest.split('/').next().map(str::to_owned);
    }
    // Current osslsigncode prints RFC 2253 names; commas inside a value are escaped.
    let mut attributes = vec![String::new()];
    let mut escaped = false;
    for c in subject.chars() {
        match c {
            '\\' if !escaped => {
                escaped = true;
                continue;
            }
            ',' | '+' if !escaped => attributes.push(String::new()),
            _ => attributes.last_mut()?.push(c),
        }
        escaped = false;
    }
    let mut organizations =
        attributes.iter().filter_map(|attribute| attribute.trim().strip_prefix("O="));
    let organization = organizations.next()?;
    organizations.next().is_none().then(|| organization.to_owned())
}

#[cfg(test)]
mod tests;
