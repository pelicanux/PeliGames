//! The same runner manager used by the Tauri host, with typed progress callbacks.
use crate::DesktopServices;
pub use peligames_core::proton_manager::{Family, Progress, RunnerRelease};
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Default)]
pub struct Operations(Arc<Mutex<Option<Arc<AtomicBool>>>>);
struct Guard(Operations);
impl Drop for Guard {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.0.0.lock() {
            *slot = None;
        }
    }
}
impl Operations {
    fn begin(&self) -> Result<(Guard, Arc<AtomicBool>), String> {
        let mut slot = self.0.lock().map_err(|e| e.to_string())?;
        if slot.is_some() {
            return Err("Uma operação de Proton já está em andamento.".into());
        }
        let flag = Arc::new(AtomicBool::new(false));
        *slot = Some(flag.clone());
        Ok((Guard(self.clone()), flag))
    }
    pub fn cancel(&self) {
        if let Ok(slot) = self.0.lock() {
            if let Some(flag) = slot.as_ref() {
                flag.store(true, Ordering::Relaxed);
            }
        }
    }
}
pub(crate) fn runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    static RUNTIME: OnceLock<Result<tokio::runtime::Runtime, String>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
}
impl DesktopServices {
    pub fn check_runner(&self, family: Family) -> Result<RunnerRelease, String> {
        runtime()?.block_on(peligames_core::proton_manager::check_at(
            family,
            &self.runner_root(),
        ))
    }
    pub fn install_runner(
        &self,
        family: Family,
        operations: &Operations,
        emit: Arc<dyn Fn(Progress) + Send + Sync>,
    ) -> Result<String, String> {
        self.log_launcher(
            "INFO",
            &format!("Download/instalação do Proton ({family:?}): iniciado"),
        );
        let (_guard, flag) = operations.begin()?;
        let result = runtime()?.block_on(peligames_core::proton_manager::install_at(
            family,
            self.runner_root(),
            flag,
            emit,
        ));
        self.log_result(&format!("Instalação do Proton ({family:?})"), &result);
        result
    }
    pub fn uninstall_runner(
        &self,
        family: Family,
        version: &str,
        operations: &Operations,
    ) -> Result<(), String> {
        let (_guard, _) = operations.begin()?;
        let result =
            peligames_core::proton_manager::uninstall_at(family, &self.runner_root(), version);
        self.log_result(&format!("Remoção do Proton ({family:?} {version})"), &result);
        result
    }
    pub fn runner_root(&self) -> std::path::PathBuf {
        peligames_core::paths::layout::join(self.root(), "runners/proton")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operations_serialize_mutations_and_release_after_failure() {
        let operations = Operations::default();
        let (guard, flag) = operations.begin().unwrap();
        assert!(operations.begin().is_err());
        operations.cancel();
        assert!(flag.load(Ordering::Relaxed));
        drop(guard);
        let (_, next) = operations.begin().unwrap();
        assert!(!next.load(Ordering::Relaxed));
    }
}
