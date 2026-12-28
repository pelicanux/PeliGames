//! What the running job of a panel reports, and how fast its download goes.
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

#[derive(Default)]
pub(super) struct Transfer {
    report: Report,
    samples: VecDeque<(Instant, u64)>,
    /// Bytes per second.
    speed: Option<u64>,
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
        let changed = report != self.report || speed != self.speed;
        self.report = report;
        self.speed = speed;
        changed
    }

    pub(super) fn report(&self) -> &Report {
        &self.report
    }

    pub(super) fn speed(&self) -> Option<u64> {
        self.speed
    }

    /// `None` while the end is not known.
    pub(super) fn percent(&self) -> Option<u64> {
        let total = self.report.total.filter(|total| *total > 0)?;
        Some((u128::from(self.report.done) * 100 / u128::from(total)).min(100) as u64)
    }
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
        "extracting" => ["Extraindo…", "Extracting…"],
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
        assert_eq!(transfer.speed(), None);
        transfer.update(report("downloading", 1_000), at(1_000));
        assert_eq!(transfer.speed(), Some(1_000));
        assert_eq!(transfer.percent(), Some(10));
        assert!(!transfer.update(report("downloading", 1_000), at(1_000)));

        // A connection that stops brings the speed down without a new report.
        assert!(transfer.update(report("downloading", 1_000), at(2_000)));
        assert_eq!(transfer.speed(), Some(500));
        transfer.update(report("downloading", 1_000), at(6_000));
        assert_eq!(transfer.speed(), None);

        // Another file or phase starts again.
        transfer.update(report("downloading", 3_000), at(7_000));
        transfer.update(report("downloading", 10), at(7_250));
        assert_eq!(transfer.speed(), None);
        assert!(transfer.update(Report { phase: "extracting".into(), ..Default::default() }, at(8_000)));
        assert_eq!((transfer.speed(), transfer.percent()), (None, None));
    }

    #[test]
    fn suggested_phases_are_translated_and_other_texts_stay() {
        assert_eq!(phase("downloading", true), "Baixando…");
        assert_eq!(phase("downloading", false), "Downloading…");
        assert_eq!(phase("Copiando a DLL", true), "Copiando a DLL");
    }
}
