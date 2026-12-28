//! The words that every card shares.
use super::versions::now;

pub(super) struct Text {
    pub(super) missing: &'static str,
    pub(super) installed: &'static str,
    pub(super) current: &'static str,
    pub(super) outdated: &'static str,
    pub(super) downloading: &'static str,
    pub(super) repairing: &'static str,
    pub(super) incomplete: &'static str,
    pub(super) failed: &'static str,
    pub(super) in_use: &'static str,
    pub(super) version: &'static str,
    pub(super) available: &'static str,
    pub(super) unknown: &'static str,
    pub(super) unpublished: &'static str,
    pub(super) not_checked: &'static str,
    /// About a version that no origin is asked for.
    pub(super) fixed: &'static str,
    pub(super) checking: &'static str,
    pub(super) unanswered: &'static str,
    pub(super) check_cancelled: &'static str,
    pub(super) checked: &'static str,
    pub(super) now: &'static str,
    /// Before and after the number, then minutes, hours, a day and days.
    ago: [&'static str; 6],
    pub(super) downloaded: &'static str,
    pub(super) repaired: &'static str,
    pub(super) cancelled: &'static str,
    pub(super) download: &'static str,
    pub(super) update: &'static str,
    pub(super) retry: &'static str,
    pub(super) check: &'static str,
    pub(super) repair: &'static str,
    pub(super) folder: &'static str,
    pub(super) remove: &'static str,
}

const PORTUGUESE: Text = Text {
    missing: "Não instalado",
    installed: "Instalado",
    current: "Em dia",
    outdated: "Atualização disponível",
    downloading: "Baixando",
    repairing: "Reparando",
    incomplete: "Arquivos incompletos",
    failed: "Falhou",
    in_use: "Instalada:",
    version: "Versão",
    available: "Disponível:",
    unknown: "desconhecida",
    unpublished: "nenhuma publicada",
    not_checked: "ainda não verificada",
    fixed: "definida por esta versão do add-on",
    checking: "verificando…",
    unanswered: "não foi possível verificar agora",
    check_cancelled: "verificação cancelada",
    checked: "verificado",
    now: "agora",
    ago: ["há ", "", " min", " h", " dia", " dias"],
    downloaded: "Pronto: os arquivos foram baixados.",
    repaired: "Pronto: os arquivos foram baixados de novo.",
    cancelled: "Cancelado. Nada foi alterado.",
    download: "Baixar",
    update: "Atualizar para",
    retry: "Tentar de novo",
    check: "Verificar atualização",
    repair: "Reparar",
    folder: "Abrir pasta",
    remove: "Remover",
};

const ENGLISH: Text = Text {
    missing: "Not installed",
    installed: "Installed",
    current: "Up to date",
    outdated: "Update available",
    downloading: "Downloading",
    repairing: "Repairing",
    incomplete: "Incomplete files",
    failed: "Failed",
    in_use: "Installed:",
    version: "Version",
    available: "Available:",
    unknown: "unknown",
    unpublished: "none published",
    not_checked: "not checked yet",
    fixed: "set by this version of the add-on",
    checking: "checking…",
    unanswered: "could not check now",
    check_cancelled: "check cancelled",
    checked: "checked",
    now: "just now",
    ago: ["", " ago", " min", " h", " day", " days"],
    downloaded: "Done: the files were downloaded.",
    repaired: "Done: the files were downloaded again.",
    cancelled: "Cancelled. Nothing was changed.",
    download: "Download",
    update: "Update to",
    retry: "Try again",
    check: "Check for updates",
    repair: "Repair",
    folder: "Open folder",
    remove: "Remove",
};

impl Text {
    pub(super) fn of(language: &str) -> &'static Self {
        if language.starts_with("pt") {
            &PORTUGUESE
        } else {
            &ENGLISH
        }
    }

    /// How long ago, in the largest unit that fits.
    pub(super) fn since(&self, moment: u64) -> String {
        let [before, after, minutes, hours, day, days] = self.ago;
        let elapsed = now().saturating_sub(moment) / 60;
        let (number, unit) = match elapsed {
            0 => return self.now.into(),
            1..60 => (elapsed, minutes),
            60..1440 => (elapsed / 60, hours),
            1440..2880 => (1, day),
            _ => (elapsed / 1440, days),
        };
        format!("{before}{number}{unit}{after}")
    }
}
