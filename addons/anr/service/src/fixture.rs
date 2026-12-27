//! A component folder and a game folder shaped like the official packages, in a temporary place.
use crate::game::{ANR, RECORDER};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
};

pub const OPTISCALER: &str = "; comment\n[Upscalers]\nDx12Upscaler=dlss\n[FrameGen]\nFGInput=nvngxfg\nFGNvngxReplacement=Apex Neural Rendering FG\nDisableHudless=auto\n[Menu]\nOverlayMenu=auto\nScale=auto\nShortcutKey=auto\nShowFps=auto\n";
const ANR_PROFILE: &str =
    "; ANR FG\npath = auto\nnits_per_unit = 80\nmax_generated = 5\nscene_cut = 1\n";
const RECORDER_PROFILE: &str = "record_key = F6\ncapture_key = F9\ncapture_frames = 8\nforward =\n";

pub struct Fixture {
    base: PathBuf,
    pub root: PathBuf,
    pub game: PathBuf,
}

impl Fixture {
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = env::temp_dir().join(format!(
            "peligames-anr-test-{}-{}",
            process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&base);
        let own = Self {
            root: base.join("component"),
            game: base.join("game"),
            base,
        };
        fs::create_dir_all(&own.root).unwrap();
        fs::create_dir_all(&own.game).unwrap();
        own
    }

    /// The downloaded ANR.
    pub fn anr(&self) {
        let package = self.root.join("anr-fg");
        put(&package.join("version.txt"), "FG-V.1");
        put(&package.join("full/game/dxgi.dll"), "optiscaler");
        put(&package.join("full/game/OptiScaler.ini"), OPTISCALER);
        for folder in ["full/game/OptiScaler/custom", "addon"] {
            let files = package.join(folder).join(ANR).join("dlssg");
            put(&files.join("nvngx_dlssg.dll"), "anr");
            put(&files.join("nr_fg.ini"), ANR_PROFILE);
        }
    }

    /// The downloaded nr-record, inside a folder named after its version.
    pub fn recorder(&self) {
        let package = self.root.join("nr-record");
        put(&package.join("version.txt"), "1.2");
        let files = package
            .join("nr-record-1.2-linux/capture/OptiScaler/custom")
            .join(RECORDER);
        put(&files.join("dlssg/nr_record.ini"), RECORDER_PROFILE);
        put(&files.join("dlss/nr_record.ini"), "record_key = F6\n");
    }

    /// Writes a file of the game.
    pub fn write(&self, name: &str, text: &str) {
        put(&self.game.join(name), text);
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.game.join(name)).unwrap()
    }

    pub fn has(&self, name: &str) -> bool {
        self.game.join(name).exists()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
