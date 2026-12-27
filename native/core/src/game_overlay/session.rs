//! What happened to the overlay the last time a game was opened, read from the runner's logs.
use crate::paths;
use std::{
    cmp::Reverse,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const LOG_LIMIT: u64 = 256 * 1024;
const MAX_STEPS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Working,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// Seconds since the Unix epoch, from the file name.
    pub started: u64,
    pub level: Level,
    pub summary: String,
    pub steps: Vec<String>,
}

/// The newest log whose command ran something inside `directory`. Flatpak Steam keeps its own
/// logs, so there may be more than one root.
pub fn last_session(roots: &[PathBuf], directory: &Path) -> Option<Session> {
    let wanted: Vec<PathBuf> = [Some(directory.to_owned()), directory.canonicalize().ok()]
        .into_iter()
        .flatten()
        .collect();
    let mut files: Vec<PathBuf> = roots
        .iter()
        .filter_map(|root| fs::read_dir(paths::layout::join(root, "overlay-logs")).ok())
        .flat_map(|entries| entries.flatten().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "log"))
        .collect();
    files.sort_by_key(|path| Reverse(path.file_name().map(|name| name.to_owned())));
    files.iter().find_map(|path| {
        let text = read(path)?;
        let ours = text
            .lines()
            .filter_map(|line| line.strip_prefix("cmd\t"))
            .any(|word| wanted.iter().any(|folder| Path::new(word).starts_with(folder)));
        if !ours {
            return None;
        }
        let name = path.file_stem()?.to_str()?;
        let (level, summary, steps) = diagnose(&text);
        Some(Session {
            started: name.split('-').next()?.parse().unwrap_or(0),
            level,
            summary,
            steps,
        })
    })
}

fn read(path: &Path) -> Option<String> {
    if !fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(LOG_LIMIT)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn diagnose(text: &str) -> (Level, String, Vec<String>) {
    // Every process of the launch writes here (a launcher, then the game): keep who said what,
    // and let the success of one outweigh the refusal of another.
    let mut entries: Vec<(&str, &str)> = Vec::new();
    for line in text.lines().filter(|line| !line.starts_with("cmd\t")) {
        let (process, message) = line.split_once('\t').unwrap_or(("", line));
        let entry = (process.trim(), message.trim());
        if !entry.1.is_empty() && !entries.contains(&entry) && entries.len() < MAX_STEPS {
            entries.push(entry);
        }
    }
    let steps = entries
        .iter()
        .map(|(process, message)| match *process {
            "" | "runner" => message.to_string(),
            process => format!("{process}: {message}"),
        })
        .collect();
    let has = |text: &str| entries.iter().any(|(_, message)| message.contains(text));
    let refused = entries
        .iter()
        .find_map(|(_, message)| message.strip_prefix("Runner: overlay não carregado: "));
    let swapchain = entries.iter().find_map(|(_, message)| {
        message
            .strip_prefix("Swapchain: ")
            .filter(|reason| !reason.starts_with("compatível"))
            .and_then(|reason| reason.split(';').next())
    });
    let (level, summary) = if let Some(error) = refused {
        (Level::Error, format!("O overlay não foi carregado: {error}"))
    } else if has("Entrada do jogo reconhecida") {
        (
            Level::Working,
            "Funcionou na última execução: painel pronto e atalho disponível.".into(),
        )
    } else if let Some(reason) = swapchain {
        let hint = if reason.contains("rota de entrada") {
            " Jogos nativos Linux só têm entrada no Wayland nativo; em X11/XWayland, o overlay atende jogos executados pelo Wine/Proton."
        } else {
            ""
        };
        (
            Level::Error,
            format!("O jogo usa uma imagem que o overlay ainda não cobre ({reason}).{hint}"),
        )
    } else if has("Renderer preparado") || has("Aguardando uma rota de entrada") {
        (
            Level::Warning,
            "O painel foi desenhado, mas o overlay não recebeu teclado e mouse do jogo. Em X11/XWayland isso só funciona com jogos executados pelo Wine/Proton; jogos nativos Linux precisam do Wayland nativo.".into(),
        )
    } else if has("Rota de entrada Wayland não suportada") {
        (
            Level::Warning,
            "O compositor ou o jogo usa uma rota de entrada Wayland não suportada.".into(),
        )
    } else if has("Runner: camada Vulkan e entrada preparadas") {
        (
            Level::Warning,
            "O overlay foi preparado, mas o jogo não criou uma tela Vulkan com ele. Causas comuns: jogo em OpenGL, jogo Windows de 32 bits sem o novo WoW64, ou fechado antes de abrir a janela.".into(),
        )
    } else {
        (
            Level::Warning,
            "A sessão não registrou nenhuma etapa do overlay.".into(),
        )
    };
    (level, summary, steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREPARED: &str = "runner\tRunner: camada Vulkan e entrada preparadas.\n";
    const RECOGNIZED: &str = "Game.exe\tRenderer preparado; painel inicia oculto.\nGame.exe\tEntrada do jogo reconhecida; atalho do overlay disponível com o jogo em foco.\n";

    #[test]
    fn sessions_explain_the_last_launch_of_each_game() {
        let root = std::env::temp_dir()
            .join(format!("peligames-overlay-sessions-{}", uuid::Uuid::new_v4()));
        let logs = paths::layout::join(&root, "overlay-logs");
        fs::create_dir_all(&logs).unwrap();
        let log = |name: &str, folder: &str, text: &str| {
            fs::write(logs.join(name), format!("cmd\t/games/{folder}/game\n{text}")).unwrap();
        };
        log("000000000050-9.log", "Hades", "runner\tRunner: overlay não carregado: antigo\n");
        log("000000000100-1.log", "Hades", &format!("{PREPARED}{RECOGNIZED}"));
        log(
            "000000000200-2.log",
            "Hades2",
            "runner\tRunner: overlay não carregado: Biblioteca sem propriedade/permissões seguras.\n",
        );
        log(
            "000000000300-3.log",
            "Native",
            &format!("{PREPARED}game\tSwapchain: superfície sem uma rota de entrada compatível; superfície=Unavailable\n"),
        );
        let roots = [root.join("missing"), root.clone()];
        let find = |game: &str| last_session(&roots, &Path::new("/games").join(game));
        let hades = find("Hades").unwrap();
        assert_eq!((hades.started, hades.level), (100, Level::Working));
        let refused = find("Hades2").unwrap();
        assert_eq!(refused.level, Level::Error);
        assert!(refused.summary.contains("permissões seguras"));
        assert!(find("Native").unwrap().summary.contains("Wayland nativo"));
        assert_eq!(find("Celeste"), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_working_process_outweighs_the_launcher_window_that_was_refused() {
        assert!(diagnose(PREPARED).1.contains("OpenGL"));
        let (level, _, steps) = diagnose(&format!(
            "{PREPARED}Launcher.exe\tSwapchain: flags de criação da swapchain ainda não cobertas; superfície=Xlib(1)\n{RECOGNIZED}"
        ));
        assert_eq!(level, Level::Working);
        assert!(steps.iter().any(|step| step.starts_with("Launcher.exe: Swapchain")));
        assert!(steps.iter().any(|step| step.starts_with("Game.exe: Entrada")));
    }
}
