use super::*;
use std::{fs, path::PathBuf};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir()
            .join(format!("peligames-installer-verifier-{name}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, content).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn subject(line: &str) -> String {
    format!("Signature Index: 0\nSigner's certificate:\n\tSubject: {line}\n\tIssuer : CN=CA\n")
}

#[test]
fn only_the_organization_of_the_signer_identifies_the_publisher() {
    for accepted in [
        "/C=US/O=Electronic Arts, Inc./CN=Electronic Arts, Inc.",
        "CN=Electronic Arts\\, Inc.,O=Electronic Arts\\, Inc.,C=US",
        "CN=Electronic Arts Inc.,O=Electronic Arts Inc.,C=US",
    ] {
        assert!(publisher_matches("ea-app", &subject(accepted)), "{accepted}");
    }
    for rejected in [
        "/O=Attacker/CN=Electronic Arts, Inc.",
        "CN=Electronic Arts\\, Inc.,O=Attacker,C=US",
        "CN=x\\,O=Electronic Arts Inc.,O=Attacker",
        "CN=x/O=Electronic Arts Inc./y,O=Attacker",
        "O=Electronic Arts Inc.,O=Attacker",
        "CN=Electronic Arts Inc.",
    ] {
        assert!(!publisher_matches("ea-app", &subject(rejected)), "{rejected}");
    }
    let ea = subject("/O=Electronic Arts Inc.");
    assert!(!publisher_matches("ubisoft-connect", &ea));
    assert!(!publisher_matches("unknown", &ea));
    assert!(!publisher_matches("ea-app", "Subject: /O=Electronic Arts Inc."));
    assert!(publisher_matches("ubisoft-connect", &subject("O=Ubisoft Entertainment SA")));
    assert!(publisher_matches("battle-net", &subject("O=Blizzard Entertainment\\, Inc.")));
}

/// Stands in for osslsigncode where it is not embedded: the "signature" of a file is the
/// SHA-256 of its first line and the organization, in the last line.
const STAND_IN: &str = r#"#!/bin/sh
if [ "$1" = --version ]; then echo 'osslsigncode 9.9, using: stand-in'; exit; fi
[ "$1 $2 $3 $4 $6 $8" = 'verify -index 0 -CAfile -TSA-CAfile -in' ] || exit 2
[ -s "$5" ] && [ "$5" = "$7" ] || exit 2
file=$9
set -- $(sed -n 's/^signature //p' "$file")
[ -n "$1" ] || { echo 'No signature found'; exit 1; }
printf "Signer's certificate:\n\tSubject: O=%s\n" "$2"
[ "$1" = "$(head -n1 "$file" | sha256sum | cut -d' ' -f1)" ]
"#;

fn stand_in_signed(organization: &str) -> String {
    use sha2::{Digest, Sha256};
    let content = "MZinstaller\n";
    format!("{content}signature {:x} {organization}\n", Sha256::digest(content))
}

#[test]
fn installer_needs_an_intact_signature_from_its_publisher() {
    let folder = Folder::new("rules");
    let verifier = Verifier::load(STAND_IN.as_bytes(), "9.9").unwrap();
    let signed = stand_in_signed("ElectronicArtsInc.");

    let valid = folder.file("valid.exe", &signed);
    assert_eq!(verifier.verify("ea-app", &valid), Ok(()));
    let unsigned = folder.file("unsigned.exe", "MZinstaller\n");
    let tampered = folder.file("tampered.exe", signed.replace("MZinstaller", "MZtampered"));
    let other = folder.file("other.exe", stand_in_signed("Attacker"));
    for installer in [unsigned, tampered, other, folder.0.join("missing.exe")] {
        assert_eq!(verifier.verify("ea-app", &installer), Err(REJECTED.into()), "{installer:?}");
    }
    // The signature is good, but of another launcher.
    assert_eq!(verifier.verify("battle-net", &valid), Err(REJECTED.into()));
}

#[test]
fn a_verifier_that_is_not_the_expected_one_is_unavailable() {
    let error = |program: &str| Verifier::load(program.as_bytes(), "2.14").unwrap_err();
    assert_eq!(error(STAND_IN), UNAVAILABLE);
    assert_eq!(error("#!/bin/sh\necho 'osslsigncode 2.14'\nexit 1\n"), UNAVAILABLE);
    assert!(error("not a program").starts_with("Não foi possível iniciar o verificador interno"));
}

/// Tests of the real osslsigncode, in a build made with `PELIGAMES_INSTALLER_VERIFIER`.
mod embedded {
    use super::*;

    #[test]
    #[ignore = "needs a build with PELIGAMES_INSTALLER_VERIFIER"]
    fn runs_without_system_tools_and_cannot_be_modified() {
        let mut verifier = Verifier::embedded().unwrap();
        let output = verifier.command().env("PATH", "/nonexistent").arg("--version").output().unwrap();
        assert!(output.status.success());
        assert!(verifier.executable.write_all(b"changed").is_err());
        let path = format!("/proc/{}/fd/{}", std::process::id(), verifier.executable.as_raw_fd());
        assert!(Path::new(&path).exists());
        drop(verifier);
        assert!(!fs::read_link(path).is_ok_and(|file| {
            file.to_string_lossy().contains("peligames-installer-verifier")
        }));
    }

    #[test]
    #[ignore = "needs a build with PELIGAMES_INSTALLER_VERIFIER, and openssl"]
    fn checks_real_authenticode_signatures() {
        let folder = Folder::new("authenticode");
        let verifier = Verifier::embedded().unwrap();
        let extensions = folder.file("signer.ext", "extendedKeyUsage=codeSigning\n");
        let openssl = |arguments: &[&str]| {
            let output =
                Command::new("openssl").current_dir(&folder.0).args(arguments).output().unwrap();
            assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        };
        openssl(&[
            "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=Test CA",
            "-keyout", "ca.key", "-out", "ca.crt",
        ]);
        let unsigned = folder.file("unsigned.exe", portable_executable());
        let sign = |name: &str, organization: &str| {
            let (key, request, certificate) =
                (format!("{name}.key"), format!("{name}.csr"), format!("{name}.crt"));
            openssl(&[
                "req", "-newkey", "rsa:2048", "-nodes", "-subj",
                &format!("/C=US/O={organization}/CN={organization}"), "-keyout", &key, "-out", &request,
            ]);
            openssl(&[
                "x509", "-req", "-in", &request, "-CA", "ca.crt", "-CAkey", "ca.key",
                "-CAcreateserial", "-days", "2", "-extfile", extensions.to_str().unwrap(), "-out",
                &certificate,
            ]);
            let signed = folder.0.join(format!("{name}.exe"));
            let output = verifier
                .command()
                .current_dir(&folder.0)
                .args(["sign", "-h", "sha256", "-certs", &certificate, "-key", &key, "-in"])
                .arg(&unsigned)
                .arg("-out")
                .arg(&signed)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            signed
        };
        let authorities = folder.0.join("ca.crt");
        let valid = sign("ea", "Electronic Arts, Inc.");
        assert_eq!(verifier.verify_with(&authorities, "ea-app", &valid), Ok(()));

        let mut bytes = fs::read(&valid).unwrap();
        *bytes.get_mut(0x250).unwrap() ^= 1;
        let tampered = folder.file("tampered.exe", bytes);
        for (id, installer) in [
            ("ea-app", &unsigned),
            ("ea-app", &tampered),
            ("ea-app", &sign("attacker", "Attacker")),
            ("battle-net", &valid),
        ] {
            assert_eq!(
                verifier.verify_with(&authorities, id, installer),
                Err(REJECTED.into()),
                "{id} {installer:?}"
            );
        }
        // The system does not trust the authority of this test.
        assert_eq!(verifier.verify("ea-app", &valid), Err(REJECTED.into()));
    }

    /// The smallest 64-bit Windows program that can be signed: headers and one section.
    fn portable_executable() -> Vec<u8> {
        let mut file = vec![0u8; 0x400];
        let mut put = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
        put(0, b"MZ");
        put(0x3c, &0x40u32.to_le_bytes());
        put(0x40, b"PE\0\0");
        put(0x44, &0x8664u16.to_le_bytes()); // x86-64
        put(0x46, &1u16.to_le_bytes()); // sections
        put(0x54, &0xf0u16.to_le_bytes()); // size of the optional header
        put(0x56, &0x22u16.to_le_bytes()); // executable
        put(0x58, &0x20bu16.to_le_bytes()); // PE32+
        put(0x58 + 32, &0x1000u32.to_le_bytes()); // section alignment
        put(0x58 + 36, &0x200u32.to_le_bytes()); // file alignment
        put(0x58 + 56, &0x2000u32.to_le_bytes()); // size of the image
        put(0x58 + 60, &0x200u32.to_le_bytes()); // size of the headers
        put(0x58 + 108, &16u32.to_le_bytes()); // data directories
        put(0x148, b".text");
        put(0x148 + 8, &0x200u32.to_le_bytes()); // virtual size
        put(0x148 + 12, &0x1000u32.to_le_bytes()); // virtual address
        put(0x148 + 16, &0x200u32.to_le_bytes()); // size in the file
        put(0x148 + 20, &0x200u32.to_le_bytes()); // position in the file
        file
    }
}
