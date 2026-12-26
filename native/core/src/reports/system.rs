//! Read-only system identification shared by both report hosts. No serial numbers.
use super::files::{section, technical};
use serde_json::json;
use std::fs;
pub(crate) fn system(out: &mut String) {
    let os = fs::read_to_string("/etc/os-release")
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("PRETTY_NAME=") || l.starts_with("VERSION_ID="))
        .collect::<Vec<_>>()
        .join("\n");
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    section(
        out,
        "SISTEMA",
        &format!(
            "{os}\nKernel: {}\nArquitetura: {}\nSessão: {}\nDesktop: {}",
            kernel.trim(),
            std::env::consts::ARCH,
            std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
            std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()
        ),
    );
    let mut gpus = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten().take(64) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name
                .strip_prefix("card")
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            {
                continue;
            }
            let read = |key| {
                fs::read_to_string(entry.path().join(key))
                    .unwrap_or_default()
                    .chars()
                    .take(128)
                    .collect::<String>()
                    .trim()
                    .to_string()
            };
            gpus.push(json!({"vendor":read("device/vendor"),"device":read("device/device"),"driver":fs::read_link(entry.path().join("device/driver")).ok().and_then(|p|p.file_name().map(|n|n.to_string_lossy().into_owned()))}));
        }
    }
    technical(
        out,
        "GPU (identificação PCI, sem número de série)",
        &json!(gpus),
    );
}
