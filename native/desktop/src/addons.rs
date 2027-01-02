//! Typed host facade for the shared add-on manager.
pub use peligames_core::addon_launch::{exclusive, frame_generators};
pub use peligames_core::addon_store::{
    CANCELLED, Cancel, Operation, Overview, Progress, Status, category, has_native_ui, local::Plan as LocalPlan,
};
use peligames_addon_kit::runtime::ErrorKind;

/// Why an external link did not reach its add-on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkFailure {
    /// The add-on is missing, disabled or did not start.
    NotReceived,
    /// The add-on read the link and did not accept it.
    Refused,
    /// The add-on may still have taken the link.
    Unanswered,
}

impl From<ErrorKind> for LinkFailure {
    fn from(kind: ErrorKind) -> Self {
        match kind {
            ErrorKind::Remote => Self::Refused,
            ErrorKind::Timeout => Self::Unanswered,
            _ => Self::NotReceived,
        }
    }
}

impl crate::DesktopServices {
    pub fn addon_overview(&self) -> Result<Overview, String> {
        crate::proton::runtime()?.block_on(self.addon_manager.snapshot())
    }
    pub fn refresh_addon_catalog(&self) -> Result<peligames_addon_kit::catalog::Catalog, String> {
        let result = crate::proton::runtime()?.block_on(self.addon_manager.refresh_catalog());
        match &result {
            Ok(catalog) => self.log_launcher(
                "INFO",
                &format!(
                    "Catálogo do Add-on Hub atualizado ({} add-ons)",
                    catalog.addons.len()
                ),
            ),
            Err(error) => self.log_launcher(
                "WARN",
                &format!(
                    "Não foi possível atualizar o catálogo remoto do Add-on Hub (usando catálogo local): {error}"
                ),
            ),
        }
        result
    }
    pub fn addon_inspect_local(&self, path: &std::path::Path) -> Result<LocalPlan, String> {
        self.addon_manager.inspect(path)
    }
    pub fn addon_operation(
        &self,
        operation: Operation,
        progress: std::sync::Arc<dyn Fn(Progress) + Send + Sync>,
    ) -> Result<Overview, String> {
        let label = match &operation {
            Operation::Install(id, _) => format!("Instalação do add-on {id}"),
            Operation::Enable(id, true) => format!("Ativação do add-on {id}"),
            Operation::Enable(id, false) => format!("Desativação do add-on {id}"),
            Operation::Select(id, version) => {
                format!("Seleção de versão do add-on {id} ({version})")
            }
            Operation::Remove(id) => format!("Remoção do add-on {id}"),
            Operation::Import(path, _) => {
                format!("Importação local de add-on ({})", path.display())
            }
            Operation::Complete => "Conclusão de configuração de add-ons".into(),
        };
        self.log_launcher("INFO", &format!("{label}: iniciada"));
        let before = self.launch_integrations();
        let result = crate::proton::runtime()?.block_on(self.addon_manager.run(operation, progress));
        if result.as_ref().err().is_some_and(|error| error == CANCELLED) {
            self.log_launcher("INFO", &format!("{label}: cancelada"));
        } else {
            self.log_result(&label, &result);
        }
        // A failed removal may already have disabled the package.
        if self.launch_integrations() != before {
            let refreshed = self.refresh_pelirun_profiles();
            self.log_result("Atualização dos perfis PeliRun", &refreshed);
        }
        result
    }
    pub fn addon_media_cached(&self, url: &str) -> Option<Vec<u8>> {
        let dir = peligames_core::paths::layout::join(self.root(), "cache/addons/media");
        peligames_core::addon_store::catalog::read_media_cache(&dir, url)
    }
    pub fn addon_media(&self, url: &str) -> Result<Vec<u8>, String> {
        let dir = peligames_core::paths::layout::join(self.root(), "cache/addons/media");
        crate::proton::runtime()?.block_on(
            peligames_core::addon_store::catalog::fetch_media_cached(&dir, url),
        )
    }
    pub fn addon_media_memory(&self, url: &str) -> Result<Vec<u8>, String> {
        crate::proton::runtime()?
            .block_on(peligames_core::addon_store::catalog::fetch_media(url))
    }
}

impl crate::DesktopServices {
    pub fn clear_cached_game_information(&self) -> Result<(), String> {
        peligames_core::game_info_cache::clear_files(self.root())
    }

    /// Hands an external link to the add-on that registered it. The link is never logged.
    pub fn open_addon_link(&self, id: &str, link: &str) -> Result<(), LinkFailure> {
        let result = crate::proton::runtime()
            .map_err(|error| (LinkFailure::NotReceived, error))
            .and_then(|runtime| {
                runtime
                    .block_on(self.addon_manager.open_link(id, link))
                    .map_err(|error| (error.kind.into(), error.to_string()))
            });
        let (failure, logged) = match result {
            Ok(()) => (Ok(()), Ok(())),
            Err((failure, error)) => (Err(failure), Err(error)),
        };
        self.log_result(&format!("Link externo para o add-on {id}"), &logged);
        failure
    }

    pub fn native_addon_session(
        &self,
        id: &str,
        target: peligames_addon_kit::manifest::Target,
        route: &str,
    ) -> Result<peligames_addon_kit::native_ui::Session, String> {
        crate::proton::runtime()?.block_on(self.addon_manager.native_session(id, target, route))
    }
    pub fn native_addon_call(
        &self,
        session: &peligames_addon_kit::native_ui::Session,
        method: &str,
        request: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        crate::proton::runtime()?.block_on(self.addon_manager.native_call(session, method, request))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_addon_is_reported_as_missing() {
        assert_eq!(LinkFailure::from(ErrorKind::Remote), LinkFailure::Refused);
        assert_eq!(LinkFailure::from(ErrorKind::Timeout), LinkFailure::Unanswered);
        for kind in [ErrorKind::Verification, ErrorKind::Startup, ErrorKind::Unavailable] {
            assert_eq!(LinkFailure::from(kind), LinkFailure::NotReceived);
        }
    }
}
