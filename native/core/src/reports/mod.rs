//! Technical snapshots: fixed log files, allowlisted settings and the shared redactor.
#[path = "../../../../src-tauri/src/commands/feature_reports/files.rs"]
mod files;
#[path = "../../../../src-tauri/src/core/report_privacy.rs"]
pub mod privacy;
#[path = "../../../../src-tauri/src/commands/feature_reports/projection.rs"]
mod projection;
// Also used by the legacy adapter and forthcoming neural add-on reports.
pub use projection::{neural_settings_snapshot, same_installation};
pub mod delivery;
mod system;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
#[derive(Clone)]
pub struct Context {
    pub name: String,
    pub path: String,
    pub category: String,
    pub launcher: String,
    pub proton: String,
    pub advanced: Value,
}
#[derive(Clone)]
pub struct Report {
    pub path: PathBuf,
    pub content: String,
    pub truncated: bool,
}
pub fn export(
    root: &Path,
    context: &Context,
    logs: &crate::game_logs::GameLogs,
) -> Result<Report, String> {
    use files::{section, technical};
    let mut content = format!(
        "PELIGAMES — RELATÓRIO\nJogo: {}\nÁrea: {}\nLauncher: PeliGames GPUI experimental\nOrigem: {}\n\nAjustes configurados; não comprovam ativação no jogo. Logs podem pertencer à última execução.\n",
        context.name.replace(['\n', '\r'], " "),
        context.category,
        context.launcher
    );
    system::system(&mut content);
    if !context.proton.is_empty() {
        let runner = Path::new(&context.proton);
        section(
            &mut content,
            "PROTON",
            &format!(
                "{}\n{}",
                runner.file_name().unwrap_or_default().to_string_lossy(),
                files::read_at(runner, "version").unwrap_or_default()
            ),
        );
    }
    technical(
        &mut content,
        "CONFIGURAÇÃO DE EXECUÇÃO",
        &projection::advanced(&context.advanced),
    );
    if context.category == "Desempenho e overlay" {
        let configured = context
            .advanced
            .pointer("/mangohud_preset/settings")
            .and_then(Value::as_object)
            .cloned();
        let settings = configured.or_else(|| {
            crate::mangohud_config::load_from(&crate::paths::layout::join(root, "MangoHUD"))
                .ok()
                .map(|p| p.settings.into_iter().collect())
        });
        if let Some(settings) = settings {
            let safe = settings
                .into_iter()
                .filter(|(_, v)| v.is_boolean() || v.is_number())
                .collect::<serde_json::Map<_, _>>();
            technical(
                &mut content,
                "MANGOHUD (valores numéricos e indicadores)",
                &safe.into(),
            );
        }
    }
    section(&mut content, "EXECUÇÃO ATUAL", &logs.current);
    section(&mut content, "EXECUÇÃO ANTERIOR", &logs.previous);
    content = privacy::sanitize(&content);
    let truncated = content.len() > 512 * 1024;
    if truncated {
        let mut end = 512 * 1024;
        while !content.is_char_boundary(end) {
            end -= 1;
        }
        content.truncate(end);
        content.push_str("\n[Relatório reduzido.]\n");
    }
    let mut dir = root.to_path_buf();
    for part in ["logs", "reports"] {
        dir.push(part);
        match fs::symlink_metadata(&dir) {
            Ok(m) if m.is_dir() && !m.file_type().is_symlink() => (),
            Ok(_) => return Err("Pasta de relatórios inválida.".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                use std::os::unix::fs::DirBuilderExt;
                fs::DirBuilder::new()
                    .mode(0o700)
                    .create(&dir)
                    .map_err(|e| e.to_string())?;
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    let path = crate::paths::names::allocate(
        &dir,
        &format!("{} {}", context.name, context.category),
        &format!("{}:{}", context.path, context.category),
    )?
    .with_extension("txt");
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let temp = dir.join(format!(".relatorio-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        f.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        fs::rename(&temp, &path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result?;
    Ok(Report {
        path,
        content,
        truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_keeps_technical_flags_but_removes_private_fields_and_symlink_targets() {
        let root =
            std::env::temp_dir().join(format!("peligames-report-export-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let context = Context {
            name: "Fixture".into(),
            path: "/fixture/game.exe".into(),
            category: "Opções de execução".into(),
            launcher: "PeliGames".into(),
            proton: String::new(),
            advanced: serde_json::json!({"overlay_enabled":true,"launch_options":"token=secret-value", "username":"private-person", "options":{"gamemode":true}}),
        };
        let logs = crate::game_logs::GameLogs {
            current: "FPS: 120\nAuthorization: Bearer secret-value\n/home/private-person/game.exe"
                .into(),
            previous: "previous: ok".into(),
        };
        let report = export(&root, &context, &logs).unwrap();
        assert!(report.content.contains("FPS: 120"));
        assert!(report.content.contains("overlay_enabled"));
        assert!(!report.content.contains("secret-value"));
        assert!(!report.content.contains("private-person"));
        assert_eq!(fs::read_to_string(&report.path).unwrap(), report.content);
        use std::os::unix::fs::{PermissionsExt, symlink};
        assert_eq!(
            fs::metadata(&report.path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::remove_dir_all(root.join("logs")).unwrap();
        symlink(&root, root.join("logs")).unwrap();
        assert!(export(&root, &context, &logs).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
