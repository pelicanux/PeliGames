//! What the running job of a panel reports, and how fast its download goes.
use crate::widgets::{format_transfer_bytes, progress_outline::Progress};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

/// The speed is the average of this much time.
const WINDOW: Duration = Duration::from_secs(3);
/// Less than this says little about the speed.
const SHORTEST: Duration = Duration::from_millis(500);

/// One report, as the service sends it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Report {
    pub(super) phase: String,
    pub(super) done: u64,
    pub(super) total: Option<u64>,
}

impl Report {
    fn fraction(&self) -> Option<f64> {
        let total = self.total.filter(|total| *total > 0)?;
        Some((self.done as f64 / total as f64).min(1.))
    }

    /// These phases of a mod installation count files: their numbers are not bytes.
    pub(super) fn counts_files(&self) -> bool {
        matches!(self.phase.as_str(), "extract" | "copy" | "link")
    }
}

#[derive(Default)]
pub(super) struct Transfer {
    report: Report,
    samples: VecDeque<(Instant, u64)>,
    /// Bytes per second.
    speed: Option<u64>,
    line: Option<Progress>,
}

impl Transfer {
    /// Whether the person sees something different.
    pub(super) fn update(&mut self, report: Report, now: Instant) -> bool {
        if report.phase != self.report.phase || report.done < self.report.done {
            self.samples.clear();
        }
        self.samples.push_back((now, report.done));
        while self.samples.len() > 2 && now.duration_since(self.samples[1].0) >= WINDOW {
            self.samples.pop_front();
        }
        let (since, before) = self.samples[0];
        let elapsed = now.duration_since(since);
        let speed = (elapsed >= SHORTEST)
            .then(|| ((report.done - before) as f64 / elapsed.as_secs_f64()) as u64)
            .filter(|speed| *speed > 0);
        self.line = Some(self.line_to(report.fraction(), now));
        let changed = report != self.report || speed != self.speed;
        self.report = report;
        self.speed = speed;
        changed
    }

    pub(super) fn report(&self) -> &Report {
        &self.report
    }

    /// `None` while the end is not known.
    pub(super) fn percent(&self) -> Option<u64> {
        self.report.fraction().map(|fraction| (fraction * 100.) as u64)
    }

    /// `None` before the first report.
    pub(super) fn line(&self) -> Option<Progress> {
        self.line
    }

    fn line_to(&self, fraction: Option<f64>, now: Instant) -> Progress {
        let Some(to) = fraction.map(|fraction| fraction as f32) else {
            return match self.line {
                Some(line @ Progress::Unknown { .. }) => line,
                _ => Progress::Unknown { since: now },
            };
        };
        match self.line {
            Some(line @ Progress::Known { to: before, .. }) if before == to => line,
            Some(line @ Progress::Known { .. }) => Progress::Known { from: line.shown(now), to, since: now },
            _ => Progress::Known { from: 0., to, since: now },
        }
    }

    /// The percentage and the speed, or what is being done to the files. Without a known end, the
    /// phase and how much has arrived.
    pub(super) fn text(&self, portuguese: bool) -> String {
        if self.report.counts_files() {
            let phase = phase(&self.report.phase, portuguese);
            return self.percent().map_or(phase.into(), |percent| format!("{percent}% · {}", phase.trim_end_matches('…')));
        }
        let speed = self.speed.map(|speed| format!("{}/s", size(speed, portuguese)));
        let first = match self.percent() {
            Some(percent) => format!("{percent}%"),
            None if self.report.done > 0 => size(self.report.done, portuguese),
            None => return phase(&self.report.phase, portuguese).into(),
        };
        [first].into_iter().chain(speed).collect::<Vec<_>>().join(" · ")
    }
}

/// The longest text of a transfer, to keep the width of a button while the numbers change.
pub(super) const WIDEST: &str = "100% · 888.8 MB/s";

pub(super) fn size(bytes: u64, portuguese: bool) -> String {
    let text = format_transfer_bytes(bytes as f64);
    if portuguese { text.replace('.', ",") } else { text }
}

/// The name of a phase in the language of the person. Services send either a text of theirs or
/// one of the names that the protocol suggests.
pub(super) fn phase(name: &str, portuguese: bool) -> &str {
    let [pt, en] = match name {
        "" => ["Aguarde…", "Please wait…"],
        "checking" => ["Verificando…", "Checking…"],
        "connecting" => ["Conectando…", "Connecting…"],
        "downloading" => ["Baixando…", "Downloading…"],
        "verifying" => ["Conferindo os arquivos…", "Verifying the files…"],
        "extracting" | "extract" => ["Extraindo…", "Extracting…"],
        "copy" | "link" => ["Aplicando…", "Applying…"],
        "installing" => ["Instalando…", "Installing…"],
        "complete" => ["Concluindo…", "Finishing…"],
        text => return text,
    };
    if portuguese { pt } else { en }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(phase: &str, done: u64) -> Report {
        Report { phase: phase.into(), done, total: Some(10_000) }
    }

    #[test]
    fn the_speed_follows_the_last_seconds() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut transfer = Transfer::default();
        assert!(transfer.update(report("downloading", 0), at(0)));
        assert!(transfer.update(report("downloading", 100), at(250)));
        assert_eq!(transfer.speed, None);
        transfer.update(report("downloading", 1_000), at(1_000));
        assert_eq!(transfer.speed, Some(1_000));
        assert_eq!(transfer.percent(), Some(10));
        assert!(!transfer.update(report("downloading", 1_000), at(1_000)));

        // A connection that stops brings the speed down without a new report.
        assert!(transfer.update(report("downloading", 1_000), at(2_000)));
        assert_eq!(transfer.speed, Some(500));
        transfer.update(report("downloading", 1_000), at(6_000));
        assert_eq!(transfer.speed, None);

        // Another file or phase starts again.
        transfer.update(report("downloading", 3_000), at(7_000));
        transfer.update(report("downloading", 10), at(7_250));
        assert_eq!(transfer.speed, None);
        assert!(transfer.update(Report { phase: "extracting".into(), ..Default::default() }, at(8_000)));
        assert_eq!((transfer.speed, transfer.percent()), (None, None));
    }

    #[test]
    fn the_text_has_the_percentage_and_the_speed() {
        let start = Instant::now();
        let mut transfer = Transfer::default();
        transfer.update(Report { phase: "connecting".into(), ..Default::default() }, start);
        assert_eq!(transfer.text(true), "Conectando…");
        let part = |done| Report { phase: "downloading".into(), done, total: Some(40_000_000) };
        transfer.update(part(0), start);
        assert_eq!(transfer.text(true), "0%");
        transfer.update(part(18_200_000), start + Duration::from_secs(1));
        assert_eq!(transfer.text(true), "45% · 18,2 MB/s");
        assert_eq!(transfer.text(false), "45% · 18.2 MB/s");
        let unknown = Report { total: None, ..part(20_000_000) };
        transfer.update(unknown, start + Duration::from_secs(1));
        assert!(transfer.text(false).starts_with("20.0 MB · "));
    }

    #[test]
    fn a_count_of_files_is_not_shown_as_bytes() {
        let start = Instant::now();
        let mut transfer = Transfer::default();
        let part = |phase: &str, done| Report { phase: phase.into(), done, total: Some(68_000) };
        transfer.update(part("extract", 0), start);
        transfer.update(part("extract", 46_240), start + Duration::from_secs(2));
        assert_eq!(transfer.text(true), "68% · Extraindo");
        transfer.update(part("link", 34_000), start + Duration::from_secs(3));
        assert_eq!(transfer.text(false), "50% · Applying");
    }

    #[test]
    fn the_line_continues_from_where_it_is() {
        let start = Instant::now();
        let mut transfer = Transfer::default();
        transfer.update(report("connecting", 0), start);
        transfer.update(report("connecting", 5_000), start);
        let later = start + Duration::from_millis(100);
        let shown = transfer.line().unwrap().shown(later);
        transfer.update(report("connecting", 8_000), later);
        assert_eq!(transfer.line().unwrap().shown(later), shown);
        let same = transfer.line();
        transfer.update(report("connecting", 8_000), start + Duration::from_secs(1));
        assert_eq!(transfer.line(), same);
    }

    #[test]
    fn suggested_phases_are_translated_and_other_texts_stay() {
        assert_eq!(phase("downloading", true), "Baixando…");
        assert_eq!(phase("downloading", false), "Downloading…");
        assert_eq!(phase("Copiando a DLL", true), "Copiando a DLL");
    }
}
