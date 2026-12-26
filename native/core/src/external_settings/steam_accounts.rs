use std::{fs, path::PathBuf};
fn login_field<'a>(value: &'a serde_json::Value, name: &str) -> Option<&'a str> {
    value
        .as_object()?
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))?
        .1
        .as_str()
}
fn login_account(users: &serde_json::Value) -> Result<u32, String> {
    let users = users
        .as_object()
        .and_then(|map| {
            map.iter()
                .find(|(key, _)| key.eq_ignore_ascii_case("users"))
        })
        .and_then(|(_, value)| value.as_object())
        .ok_or("Arquivo de contas Steam inválido.")?;
    let candidates: Vec<_> = users
        .iter()
        .filter_map(|(id, info)| {
            let account = id.parse::<u64>().ok()?.checked_sub(76561197960265728)?;
            let account = u32::try_from(account).ok().filter(|id| *id != 0)?;
            Some((account, info))
        })
        .collect();
    let recent: Vec<_> = candidates
        .iter()
        .filter(|(_, info)| login_field(info, "MostRecent") == Some("1"))
        .collect();
    if recent.len() == 1 {
        return Ok(recent[0].0);
    }
    if recent.len() > 1 {
        return Err("Há mais de uma conta marcada como recente na Steam.".into());
    }
    // Current Steam builds may omit MostRecent entirely. AutoLogin is accepted
    // only when unique and not contradicted by a newer login timestamp.
    let automatic: Vec<_> = candidates
        .iter()
        .filter(|(_, info)| login_field(info, "AutoLogin") == Some("1"))
        .collect();
    if automatic.len() == 1 {
        let selected = automatic[0];
        let timestamp = login_field(selected.1, "timestamp").and_then(|v| v.parse::<u64>().ok());
        let contradicted =
            candidates
                .iter()
                .filter(|(id, _)| *id != selected.0)
                .any(|(_, info)| {
                    let other = login_field(info, "timestamp").and_then(|v| v.parse::<u64>().ok());
                    matches!((timestamp, other), (Some(a), Some(b)) if b >= a)
                });
        if !contradicted {
            return Ok(selected.0);
        }
    }
    if candidates.len() == 1 {
        return Ok(candidates[0].0);
    }
    Err("A Steam não identificou uma única conta recente. Faça login na conta desejada e tente novamente.".into())
}
pub(super) fn manual_account_configs(
    roots: impl IntoIterator<Item = PathBuf>,
) -> Result<Vec<PathBuf>, String> {
    let mut configs = Vec::new();
    let mut visited = Vec::new();
    for root in roots {
        let Ok(root) = fs::canonicalize(root) else {
            continue;
        };
        if visited.contains(&root) {
            continue;
        }
        visited.push(root.clone());
        let login = root.join("config/loginusers.vdf");
        if !login.is_file() {
            continue;
        }
        let users = super::vdf::vdf(&fs::read_to_string(login).map_err(|e| e.to_string())?)?;
        let account = login_account(&users)?;
        let path = fs::canonicalize(root.join(format!("userdata/{account}/config/localconfig.vdf"))).map_err(|_| "A configuração da conta identificada não está disponível. Abra a Steam nessa conta e tente novamente.")?;
        if !configs.contains(&path) {
            configs.push(path);
        }
    }
    if configs.len() != 1 {
        return Err("Não foi possível identificar uma única instalação e conta Steam. Abra a Steam desejada e tente novamente.".into());
    }
    Ok(configs)
}
