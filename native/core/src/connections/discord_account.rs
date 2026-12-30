//! Discord OAuth is handled by our relay; creator secrets never enter the launcher.
use serde::{Deserialize, Serialize};
static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
// Public service origin. OAuth secrets remain in Cloudflare.
const DEFAULT_DISCORD_RELAY: &str = "https://peligames-discord-auth.nairomarttins97.workers.dev";
#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub in_server: bool,
    pub benefit: Option<String>,
    pub valid_until: Option<u64>,
}
#[derive(Serialize, Deserialize)]
struct Session {
    id: String,
    secret: String,
    pub account: Option<Account>,
    #[serde(default)]
    entitlement: Option<String>,
}
#[derive(Clone, Serialize)]
pub struct Status {
    pub configured: bool,
    pub pending: bool,
    pub offline: bool,
    pub account: Option<Account>,
    pub session_id: Option<String>,
    pub entitlement: Option<String>,
}
#[derive(Deserialize)]
struct Started {
    id: String,
    secret: String,
    browser_url: String,
}
#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    pending: bool,
    account: Option<Account>,
    #[serde(default)]
    entitlement: Option<String>,
}
fn relay() -> Result<reqwest::Url, String> {
    let value = option_env!("PELIGAMES_DISCORD_RELAY").unwrap_or(DEFAULT_DISCORD_RELAY);
    let url = reqwest::Url::parse(value).map_err(|_| "Endereço do serviço Discord inválido.")?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
    {
        return Err("O serviço Discord exige uma origem HTTPS válida.".into());
    }
    Ok(url)
}
async fn credential(action: &'static str, value: Option<String>) -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(move || {
        super::credential_storage::credential_for(
            action,
            value.as_deref(),
            "discord-oauth-session",
            "PeliGames — Discord",
        )
    })
    .await
    .map_err(|_| "Não foi possível acessar o chaveiro.".to_string())?
}
async fn session() -> Result<Option<Session>, String> {
    credential("lookup", None)
        .await?
        .map(|value| {
            serde_json::from_str(&value)
                .map_err(|_| "Sessão Discord inválida. Desconecte e tente novamente.".to_string())
        })
        .transpose()
}
async fn save(value: &Session) -> Result<(), String> {
    credential(
        "store",
        Some(serde_json::to_string(value).map_err(|_| "Sessão inválida.")?),
    )
    .await?;
    Ok(())
}
fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Não foi possível iniciar a conexão.".into())
}
enum Failure {
    Expired,
    Other(String),
}
impl From<Failure> for String {
    fn from(failure: Failure) -> String {
        match failure {
            Failure::Expired => "A conexão Discord expirou. Entre novamente.".into(),
            Failure::Other(error) => error,
        }
    }
}
/// `Expired`: the relay no longer knows this session (it was removed after 90
/// days without use, or the sign-in expired); only the local copy is left.
async fn request(path: &str, session: &Session) -> Result<Response, Failure> {
    let url = relay()
        .map_err(Failure::Other)?
        .join(path)
        .map_err(|_| Failure::Other("Endereço inválido.".into()))?;
    let response = client()
        .map_err(Failure::Other)?
        .post(url)
        .header("X-Session-Id", &session.id)
        .bearer_auth(&session.secret)
        .send()
        .await
        .map_err(|_| Failure::Other("Sem conexão com o serviço Discord.".into()))?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err(Failure::Expired);
    }
    if !response.status().is_success() {
        return Err(Failure::Other(
            "Não foi possível validar a conexão Discord. Tente novamente ou reconecte a conta."
                .into(),
        ));
    }
    response
        .json()
        .await
        .map_err(|_| Failure::Other("Resposta Discord inválida.".into()))
}
/// Revokes the session on the relay; one it no longer knows is already gone.
async fn revoke(session: &Session) -> Result<(), String> {
    match request("disconnect", session).await {
        Ok(_) | Err(Failure::Expired) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
pub async fn load_discord_account() -> Result<Status, String> {
    let _guard = LOCK.lock().await;
    if relay().is_err() {
        return Ok(Status {
            configured: false,
            pending: false,
            offline: false,
            account: None,
            session_id: None,
            entitlement: None,
        });
    }
    let Some(mut stored) = session().await? else {
        return Ok(Status {
            configured: true,
            pending: false,
            offline: false,
            account: None,
            session_id: None,
            entitlement: None,
        });
    };
    match request("status", &stored).await {
        Ok(value) => {
            stored.account = value.account.clone();
            stored.entitlement = value.entitlement.clone();
            save(&stored).await?;
            Ok(Status {
                configured: true,
                pending: value.pending,
                offline: false,
                account: value.account,
                session_id: Some(stored.id),
                entitlement: value.entitlement,
            })
        }
        Err(Failure::Expired) => {
            credential("clear", None).await?;
            Ok(Status {
                configured: true,
                pending: false,
                offline: false,
                account: None,
                session_id: None,
                entitlement: None,
            })
        }
        Err(Failure::Other(error)) => {
            if stored.account.is_none() {
                return Err(error);
            }
            // The webview verifies the cached entitlement with its pinned public key.
            Ok(Status {
                configured: true,
                pending: false,
                offline: true,
                account: stored.account,
                session_id: Some(stored.id),
                entitlement: stored.entitlement,
            })
        }
    }
}
/// The last verified account kept in the keyring, without contacting the
/// relay: a still-valid signed entitlement applies at once when the launcher
/// opens, before the online check (exclusive themes do not flash).
pub async fn cached_discord_account() -> Result<Status, String> {
    let Some(stored) = session().await? else {
        return Ok(Status {
            configured: relay().is_ok(),
            pending: false,
            offline: true,
            account: None,
            session_id: None,
            entitlement: None,
        });
    };
    Ok(Status {
        configured: true,
        pending: false,
        offline: true,
        account: stored.account,
        session_id: Some(stored.id),
        entitlement: stored.entitlement,
    })
}
pub async fn connect_discord_account(browser: super::Browser) -> Result<(), String> {
    let _guard = LOCK.lock().await;
    if let Some(existing) = session().await? {
        revoke(&existing).await?;
        credential("clear", None).await?;
    }
    let base = relay()?;
    let response = client()?
        .post(base.join("start").map_err(|_| "Endereço inválido.")?)
        .send()
        .await
        .map_err(|_| "Não foi possível iniciar o login Discord.")?;
    if !response.status().is_success() {
        return Err("Serviço Discord indisponível ou não configurado.".into());
    }
    let started: Started = response
        .json()
        .await
        .map_err(|_| "Resposta do serviço inválida.")?;
    let url = reqwest::Url::parse(&started.browser_url).map_err(|_| "Link de login inválido.")?;
    if url.origin() != base.origin()
        || url.path() != "/authorize"
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Link de login não autorizado.".into());
    }
    let stored = Session {
        id: started.id,
        secret: started.secret,
        account: None,
        entitlement: None,
    };
    save(&stored).await?;
    if let Err(error) = browser(url.to_string()) {
        let _ = request("disconnect", &stored).await;
        let _ = credential("clear", None).await;
        return Err(error);
    }
    Ok(())
}
pub async fn disconnect_discord_account() -> Result<(), String> {
    let _guard = LOCK.lock().await;
    // Local removal must work even with a malformed session or unavailable relay.
    if let Ok(Some(stored)) = session().await {
        let _ = revoke(&stored).await;
    }
    credential("clear", None).await?;
    Ok(())
}

/// The service asks the Matrix several things, one after the other, and each may take 15 seconds.
const PREMIUM_WAIT: std::time::Duration = std::time::Duration::from_secs(110);

/// Only the native Matrix bridge uses these fixed routes. Session secrets never
/// reach the webview; the Worker independently checks Discord membership.
pub async fn matrix_premium_request(
    path: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    if !matches!(path, "matrix/challenge" | "matrix/confirm") {
        return Err("Operação premium inválida.".into());
    }
    let _guard = LOCK.lock().await;
    let stored = session()
        .await?
        .ok_or("Entre com Discord em Conexões para liberar o suporte premium.")?;
    let url = relay()?
        .join(path)
        .map_err(|_| "Endereço premium inválido.")?;
    let response = client()?
        .post(url)
        .header("X-Session-Id", &stored.id)
        .bearer_auth(&stored.secret)
        .json(body)
        .timeout(PREMIUM_WAIT)
        .send()
        .await
        .map_err(|error| {
            if error.is_timeout() {
                "O Matrix está demorando para responder ao serviço premium. Tente de novo em alguns minutos."
            } else {
                "Sem conexão com o serviço premium. Tente novamente."
            }
        })?;
    match response.status() {
        reqwest::StatusCode::UNAUTHORIZED => return Err("A conexão Discord expirou. Entre novamente em Conexões.".into()),
        reqwest::StatusCode::FORBIDDEN => return Err("O Discord não confirmou acesso premium ou a confirmação Matrix expirou. Verifique sua conta em Conexões e tente novamente.".into()),
        reqwest::StatusCode::SERVICE_UNAVAILABLE => return Err("O suporte premium Matrix ainda não está disponível no serviço.".into()),
        reqwest::StatusCode::TOO_MANY_REQUESTS => return Err("Aguarde um minuto antes de validar novamente.".into()),
        status if !status.is_success() => {
            let failure: serde_json::Value = response.json().await.unwrap_or_default();
            return Err(matrix_service_error(failure["code"].as_str()).into());
        },
        _ => {},
    }
    response
        .json()
        .await
        .map_err(|_| "Resposta premium inválida.".into())
}

fn matrix_service_error(code: Option<&str>) -> &'static str {
    match code {
        Some("MATRIX_BOT_SESSION") => {
            "A sessão da conta de automação Matrix expirou ou foi revogada. Atualize o token da automação no Cloudflare."
        }
        Some("MATRIX_BOT_ACCESS") => {
            "A conta de automação não tem acesso ou permissão nesta sala. Verifique se ela entrou na sala e pode convidar participantes."
        }
        Some("MATRIX_ROOM_NOT_FOUND") => {
            "A sala Matrix configurada não foi encontrada. Confira o ID interno da sala no serviço premium."
        }
        Some("MATRIX_ROOM_PRIVATE") => {
            "A sala premium precisa permitir entrada somente por convite. Ajuste a privacidade da sala no Element."
        }
        Some("MATRIX_ROOM_HISTORY") => {
            "O histórico da sala premium deve ser visível apenas para participantes ou convidados. Ajuste essa opção no Element."
        }
        Some("MATRIX_ROOM_ENCRYPTED") => {
            "A sala premium está criptografada. O chat interno ainda não oferece suporte a essa sala; use uma sala sem criptografia para esta integração."
        }
        Some("MATRIX_RATE_LIMIT") => {
            "O Matrix limitou temporariamente as solicitações. Aguarde alguns minutos antes de tentar novamente."
        }
        Some("MATRIX_NETWORK") => {
            "O serviço premium não conseguiu se comunicar com o Matrix. Tente novamente em alguns minutos."
        }
        Some("DISCORD_PREMIUM_CONNECTION") => {
            "Não foi possível revalidar a conexão Discord. Reconecte sua conta em Conexões."
        }
        Some("MATRIX_VALIDATION_FAILED") => {
            "A confirmação da conta Matrix não foi concluída. Tente novamente ou confira a configuração da automação."
        }
        _ => {
            "Não foi possível validar o suporte premium. Verifique a conexão Discord em Conexões e tente novamente."
        }
    }
}

#[cfg(test)]
mod matrix_diagnostic_tests {
    use super::*;
    #[test]
    fn explains_bot_failures_without_displaying_untrusted_server_text() {
        assert!(matrix_service_error(Some("MATRIX_BOT_SESSION")).contains("token da automação"));
        assert!(matrix_service_error(Some("MATRIX_ROOM_HISTORY")).contains("histórico"));
        assert_eq!(
            matrix_service_error(Some("arbitrary remote error")),
            matrix_service_error(None)
        );
    }
}
