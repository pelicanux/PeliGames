//! Basic community chat. Tokens stay in libsecret; encrypted rooms are never sent plaintext.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::time::{Duration, Instant};
pub const API: &str = "https://matrix-client.matrix.org";
const EXPIRED: &str = "Sua sessão Matrix expirou ou foi encerrada. Entre novamente.";
static AUTH: tokio::sync::Mutex<bool> = tokio::sync::Mutex::const_new(false);
static AUTH_ERROR: tokio::sync::Mutex<Option<String>> = tokio::sync::Mutex::const_new(None);
// Read once from the keyring; every request afterwards uses this copy.
static SESSION: tokio::sync::Mutex<Option<Session>> = tokio::sync::Mutex::const_new(None);
fn login_page(received: bool) -> String {
    // The token has only arrived at this point; account validation happens next
    // in the launcher. Never claim the account is connected before that check.
    include_str!("matrix-login.html")
        .replace("{{BRAND_STYLES}}", include_str!("connection-brand.css"))
        .replace("{{BRAND_MARKUP}}", include_str!("connection-brand-markup.html"))
        .replace("{{STATUS}}", if received { "" } else { "error" })
        .replace("{{ICON}}", if received { "<path d=\"M5 12h14m-6-6 6 6-6 6\" />" } else { "<path d=\"M12 5v8M12 18h.01\" />" })
        .replace("{{TITLE}}", if received { "Autorização recebida" } else { "Retorno de login inválido" })
        .replace("{{MESSAGE}}", if received { "Continue no PeliGames para acompanhar a conexão da sua conta Matrix." } else { "Não foi possível reconhecer este retorno do Matrix. Inicie uma nova conexão pelo PeliGames." })
        .replace("{{NEXT}}", "Você pode fechar esta aba e voltar ao aplicativo.")
}
fn write_login_page(stream: &mut std::net::TcpStream, received: bool) {
    let body = login_page(received);
    let _ = write!(
        stream,
        "HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\nConnection: close\r\n\r\n{}",
        if received { "200 OK" } else { "404 Not Found" },
        body.len(),
        body
    );
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub access_token: String,
    pub user_id: String,
}
async fn stored(action: &'static str, value: Option<String>) -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(move || {
        super::credential_storage::credential_for(
            action,
            value.as_deref(),
            "matrix-community-chat",
            "PeliGames — Matrix",
        )
    })
    .await
    .map_err(|_| "Chaveiro Matrix indisponível.".to_string())?
}
// One shared pool: a new client per request paid DNS, TCP and the TLS
// handshake (several round trips to matrix.org) on every message.
pub fn client() -> Result<reqwest::Client, String> {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Conexão Matrix indisponível.")?;
    Ok(CLIENT.get_or_init(|| client).clone())
}
pub async fn current() -> Result<Option<Session>, String> {
    let mut cached = SESSION.lock().await;
    if cached.is_none() {
        if let Some(value) = stored("lookup", None).await? {
            *cached = Some(
                serde_json::from_str(&value)
                    .map_err(|_| "Sessão Matrix inválida. Reconecte sua conta.")?,
            );
        }
    }
    Ok(cached.clone())
}
pub async fn session() -> Result<Session, String> {
    current()
        .await?
        .ok_or_else(|| "Entre com Matrix para acessar o chat.".into())
}
/// The server no longer accepts the token (signed out elsewhere, revoked):
/// the local session goes away, so the chat offers the sign-in again.
pub async fn forget() -> Result<(), String> {
    stored("clear", None).await?;
    *SESSION.lock().await = None;
    Ok(())
}
pub async fn checked(response: reqwest::Response) -> Result<reqwest::Response, String> {
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        let _ = forget().await;
        return Err(EXPIRED.into());
    }
    Ok(response)
}
pub async fn get(path: &str, token: &str) -> Result<Option<Value>, String> {
    let response = checked(
        client()?
            .get(format!("{API}{path}"))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| "Não foi possível consultar o Matrix.")?,
    )
    .await?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err("Acesso Matrix indisponível. Confira o login e o acesso à sala.".into());
    }
    response
        .json()
        .await
        .map(Some)
        .map_err(|_| "Resposta Matrix inválida.".into())
}
pub async fn matrix_chat_status() -> Result<Value, String> {
    let pending = *AUTH.lock().await;
    let error = AUTH_ERROR.lock().await.clone();
    let user = current().await?.map(|data| data.user_id);
    Ok(json!({"pending":pending,"error":error,"user_id":user}))
}
pub async fn connect_matrix_chat(browser: super::Browser) -> Result<(), String> {
    let mut auth = AUTH.lock().await;
    if *auth {
        return Err("Um login Matrix já está em andamento.".into());
    }
    if current().await?.is_some() {
        return Err("Desconecte a conta atual antes de iniciar outro login.".into());
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0")
        .map_err(|_| "Não foi possível preparar o retorno do login.")?;
    listener
        .set_nonblocking(true)
        .map_err(|_| "Retorno de login indisponível.")?;
    let port = listener
        .local_addr()
        .map_err(|_| "Porta local indisponível.")?
        .port();
    let nonce = uuid::Uuid::new_v4().to_string();
    let path = format!("/matrix/{nonce}");
    let redirect = format!("http://127.0.0.1:{port}{path}");
    let url = format!(
        "{API}/_matrix/client/v3/login/sso/redirect?redirectUrl={}",
        urlencoding::encode(&redirect)
    );
    browser(url)?;
    *AUTH_ERROR.lock().await = None;
    *auth = true;
    drop(auth);
    tokio::task::spawn(async move {
        let received = tokio::task::spawn_blocking(move || -> Result<String, String> {
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(180) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        // Anything else reaching this port (a scan, a stray request) is ignored.
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                        let mut buffer = [0_u8; 8192];
                        let Ok(count) = stream.read(&mut buffer) else {
                            continue;
                        };
                        let first = String::from_utf8_lossy(&buffer[..count])
                            .lines()
                            .next()
                            .unwrap_or("")
                            .to_string();
                        let mut parts = first.split_whitespace();
                        if parts.next() != Some("GET") {
                            continue;
                        }
                        let Some(target) = parts.next() else {
                            continue;
                        };
                        let Ok(url) =
                            reqwest::Url::parse(&format!("http://127.0.0.1:{port}{target}"))
                        else {
                            continue;
                        };
                        let token = url
                            .query_pairs()
                            .find(|(key, _)| key == "loginToken")
                            .map(|(_, value)| value.into_owned());
                        let Some(token) = token.filter(|token| {
                            url.path() == path && !token.is_empty() && token.len() <= 4096
                        }) else {
                            write_login_page(&mut stream, false);
                            continue;
                        };
                        write_login_page(&mut stream, true);
                        return Ok(token);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(100))
                    }
                    Err(_) => return Err("Não foi possível receber o login.".into()),
                }
            }
            Err("Login Matrix expirado.".into())
        })
        .await;
        if let Ok(Ok(token)) = received {
            let result = async {
                let response = client()?.post(format!("{API}/_matrix/client/v3/login")).json(&json!({"type":"m.login.token","token":token,"initial_device_display_name":"PeliGames — Chat retrô"})).send().await.map_err(|_| "Login indisponível.")?;
                if !response.status().is_success() { return Err("Login não autorizado.".to_string()); }
                let value: Value = response.json().await.map_err(|_| "Login inválido.")?;
                let data = Session { access_token: value["access_token"].as_str().ok_or("Token ausente.")?.into(), user_id: value["user_id"].as_str().ok_or("Conta ausente.")?.into() };
                stored("store", Some(serde_json::to_string(&data).map_err(|_|"Conta inválida.")?)).await?;
                *SESSION.lock().await = Some(data);
                Ok::<(),String>(())
            }.await;
            if result.is_err() {
                *AUTH_ERROR.lock().await =
                    Some("Não foi possível concluir o login Matrix. Tente novamente.".into());
            }
        } else {
            *AUTH_ERROR.lock().await =
                Some("Login Matrix não concluído ou expirado. Tente novamente.".into());
        }
        *AUTH.lock().await = false;
    });
    Ok(())
}
/// Returns whether the server confirmed the sign-out. Without a connection the
/// account still leaves this computer; the server session can be ended in Element.
pub async fn disconnect_matrix_chat() -> Result<bool, String> {
    if *AUTH.lock().await {
        return Err("Aguarde o login atual concluir ou expirar.".into());
    }
    // Cleanup must remain available with an invalid stored session or offline.
    let data = current().await.ok().flatten();
    let revoked = if let Some(data) = data {
        match client() {
            Ok(client) => client
                .post(format!("{API}/_matrix/client/v3/logout"))
                .bearer_auth(&data.access_token)
                .send()
                .await
                .is_ok_and(|response| {
                    response.status().is_success()
                        || response.status() == reqwest::StatusCode::UNAUTHORIZED
                }),
            Err(_) => false,
        }
    } else {
        false
    };
    forget().await?;
    *AUTH_ERROR.lock().await = None;
    Ok(revoked)
}
