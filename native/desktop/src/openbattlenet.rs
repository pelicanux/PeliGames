//! The native Battle.net client for the interface.
use crate::DesktopServices;
use peligames_core::openbattlenet as client;
pub use peligames_core::{
    launcher_updates::{Package, Progress, UpdateInfo},
    openbattlenet::Installed,
};
use std::{path::Path, sync::atomic::AtomicBool};

impl DesktopServices {
    pub fn openbattlenet(&self) -> Option<Installed> {
        client::installed()
    }

    pub fn check_openbattlenet(&self, installed: Option<&Installed>) -> Result<UpdateInfo, String> {
        let result = crate::proton::runtime()?.block_on(client::check(installed));
        self.log_result("Verificação do OpenBattlenet", &result);
        result
    }

    /// Blocks until the client is installed, `cancel` is set during the download or it fails.
    pub fn install_openbattlenet(
        &self,
        id: u64,
        cancel: &AtomicBool,
        emit: &(dyn Fn(Progress) + Sync),
        installing: impl FnOnce(),
    ) -> Result<(), String> {
        self.log_launcher("INFO", "Instalação do OpenBattlenet: iniciada");
        let installed = client::installed();
        let folder = self.root().join("cache/openbattlenet");
        let result = crate::proton::runtime()?.block_on(client::install(
            id,
            installed.as_ref(),
            &folder,
            cancel,
            emit,
            installing,
        ));
        self.log_result("Instalação do OpenBattlenet", &result);
        result
    }

    pub fn open_openbattlenet(&self, program: &Path) -> Result<(), String> {
        let result = client::open(program);
        self.log_result("Abertura do OpenBattlenet", &result);
        result
    }
}
