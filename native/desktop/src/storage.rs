use peligames_core::storage::{
    automount::{self, Call, Entry, EntryValue, Objects, PathState, Reply, System, B, F, P, T, U},
    fstab,
};
use peligames_mod_config::process::host_environment;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::Mutex,
    time::Duration,
};

pub use peligames_core::storage::fstab::Row as FstabEntry;

pub const ROOT_FLAG: &str = "--storage-root";
const MANAGER: &str = "org.freedesktop.UDisks2.Manager";
const ROOT_ACTIONS: &[&str] = &["save", "operation", "format_ntfs", "prepare_storage"];
const REQUEST_LIMIT: u64 = 65536;

static SAVE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreparationKind {
    Disk,
    Partition,
    FreeSpace,
}

impl PreparationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Disk => "disk",
            Self::Partition => "partition",
            Self::FreeSpace => "free_space",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageOperation {
    Mount,
    Unmount,
    RemoveAutomount,
    Remount,
}

impl StorageOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mount => "mount",
            Self::Unmount => "unmount",
            Self::RemoveAutomount => "remove_automount",
            Self::Remount => "remount",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Volume {
    pub id: String,
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub partition_name: String,
    #[serde(default)]
    pub filesystem: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub mounts: Vec<String>,
    #[serde(default)]
    pub mount_at_startup: bool,
    #[serde(default)]
    pub configured_path: String,
    #[serde(default)]
    pub blocked_reason: String,
    #[serde(default)]
    pub operations_blocked_reason: String,
    #[serde(default)]
    pub format_blocked_reason: String,
    #[serde(default)]
    pub shared_between_systems: bool,
    #[serde(default)]
    pub preparation_kind: Option<PreparationKind>,
    #[serde(default)]
    pub preparation_identity: Option<Value>,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub offset: Option<u64>,
    #[serde(default)]
    pub extent_size: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationResult {
    #[serde(default)]
    pub mount_path: Option<String>,
    #[serde(default)]
    pub formatted: bool,
    #[serde(default)]
    pub shared_between_systems: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveAutomountRequest {
    pub id: String,
    pub uuid: String,
    pub name: String,
    pub mount_at_startup: bool,
    pub shared_between_systems: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatNtfsRequest {
    pub id: String,
    pub uuid: String,
    pub name: String,
    pub filesystem: String,
    pub mount_at_startup: bool,
    pub confirmation_device: String,
    pub confirmation_word: String,
    pub backup_confirmed: bool,
    pub shared_between_systems: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrepareStorageRequest {
    pub id: String,
    pub preparation_kind: PreparationKind,
    pub preparation_identity: Option<Value>,
    pub parent_id: Option<String>,
    pub offset: Option<u64>,
    pub extent_size: Option<u64>,
    pub name: String,
    pub filesystem: String,
    pub mount_at_startup: bool,
    pub confirmation_device: String,
    pub confirmation_word: String,
    pub backup_confirmed: bool,
    pub shared_between_systems: bool,
}

pub fn storage_name_input(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .skip_while(|c| !c.is_ascii_alphanumeric())
        .take(16)
        .collect()
}

pub fn is_valid_storage_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && name.len() <= 16
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

pub fn run_root_helper(args: &[String]) -> Option<i32> {
    if args.get(1).map(String::as_str) == Some(ROOT_FLAG) {
        Some(run_root())
    } else {
        None
    }
}

pub fn list_volumes() -> Result<Vec<Volume>, String> {
    let value = run(json!({ "action": "list" }))?;
    serde_json::from_value(value).map_err(|error| error.to_string())
}

pub fn list_fstab_entries() -> Result<Vec<FstabEntry>, String> {
    let text = fstab::read()?;
    Ok(fstab::rows(&text))
}

pub fn remove_fstab_entry(key: &str) -> Result<(), String> {
    let _guard = SAVE_LOCK
        .try_lock()
        .map_err(|_| "Já existe uma alteração de montagem em andamento.".to_string())?;
    fstab::remove(key)
}

pub fn save_automount(request: SaveAutomountRequest) -> Result<OperationResult, String> {
    let _guard = SAVE_LOCK
        .try_lock()
        .map_err(|_| "Já existe uma alteração de montagem em andamento.".to_string())?;
    let value = run_admin(json!({
        "action": "save",
        "id": request.id,
        "uuid": request.uuid,
        "name": request.name,
        "mount_at_startup": request.mount_at_startup,
        "shared_between_systems": request.shared_between_systems,
    }))?;
    serde_json::from_value(value).map_err(|error| error.to_string())
}

pub fn format_ntfs(request: FormatNtfsRequest) -> Result<OperationResult, String> {
    let _guard = SAVE_LOCK
        .try_lock()
        .map_err(|_| "Já existe uma alteração de armazenamento em andamento.".to_string())?;
    let value = run_admin(json!({
        "action": "format_ntfs",
        "id": request.id,
        "uuid": request.uuid,
        "name": request.name,
        "filesystem": request.filesystem,
        "mount_at_startup": request.mount_at_startup,
        "confirmation_device": request.confirmation_device,
        "confirmation_word": request.confirmation_word,
        "backup_confirmed": request.backup_confirmed,
        "shared_between_systems": request.shared_between_systems,
    }))?;
    serde_json::from_value(value).map_err(|error| error.to_string())
}

pub fn prepare_empty_storage(request: PrepareStorageRequest) -> Result<OperationResult, String> {
    let mut payload = serde_json::to_value(request).map_err(|error| error.to_string())?;
    if payload.to_string().len() as u64 > REQUEST_LIMIT {
        return Err("Pedido de preparação muito grande.".into());
    }
    payload
        .as_object_mut()
        .ok_or_else(|| "Pedido de preparação inválido.".to_string())?
        .insert("action".into(), "prepare_storage".into());
    let _guard = SAVE_LOCK
        .try_lock()
        .map_err(|_| "Já existe uma alteração de armazenamento em andamento.".to_string())?;
    let value = run_admin(payload)?;
    serde_json::from_value(value).map_err(|error| error.to_string())
}

pub fn manage_volume(
    id: &str,
    uuid: &str,
    operation: StorageOperation,
) -> Result<OperationResult, String> {
    let _guard = SAVE_LOCK
        .try_lock()
        .map_err(|_| "Já existe uma alteração de armazenamento em andamento.".to_string())?;
    let request = json!({
        "action": "operation",
        "id": id,
        "uuid": uuid,
        "operation": operation,
    });
    let value = if matches!(
        operation,
        StorageOperation::Mount | StorageOperation::Remount
    ) {
        run_admin(request)?
    } else {
        run(request)?
    };
    serde_json::from_value(value).map_err(|error| error.to_string())
}

pub struct BusctlUdisks {
    elevated: bool,
}

impl BusctlUdisks {
    pub fn connect() -> Result<Self, String> {
        if !Path::new("/usr/bin/busctl").is_file() {
            return Err("O utilitário busctl não está disponível neste sistema.".into());
        }
        Ok(Self {
            elevated: unsafe { libc::geteuid() } == 0,
        })
    }

    fn call_busctl(&self, args: &[String], interactive_auth: bool) -> Result<Value, String> {
        let mut cmd = Command::new("/usr/bin/busctl");
        host_environment(&mut cmd);
        cmd.arg("--system").arg("--json=short");
        if interactive_auth {
            cmd.arg("--allow-interactive-authorization=yes")
                .arg("--timeout=600");
        } else {
            cmd.arg("--timeout=30");
        }
        cmd.arg("call").args(args);
        let output = cmd.output().map_err(|error| {
            format!("O serviço de discos do sistema (UDisks2) não está disponível: {error}")
        })?;
        if !output.status.success() {
            let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if detail.is_empty() {
                "O UDisks2 recusou ou falhou na operação.".into()
            } else {
                detail
            });
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let trimmed = stdout.trim();
        if trimmed.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(trimmed).map_err(|error| error.to_string())
    }
}

/// Recursively unwraps `busctl --json=short` typed variant wrappers
/// (`{"type": "...", "data": ...}`) into the flat JSON structure expected by
/// `peligames_core::storage::automount`.
pub fn unwrap_busctl_value(value: &Value) -> Value {
    if let Some(obj) = value.as_object() {
        if obj.len() == 2 && obj.get("type").is_some_and(Value::is_string) {
            if let Some(data) = obj.get("data") {
                return unwrap_busctl_value(data);
            }
        }
        return Value::Object(
            obj.iter()
                .map(|(k, v)| (k.clone(), unwrap_busctl_value(v)))
                .collect(),
        );
    }
    if let Some(items) = value.as_array() {
        return Value::Array(items.iter().map(unwrap_busctl_value).collect());
    }
    value.clone()
}

pub fn busctl_entry_args(entry: &Entry) -> Vec<String> {
    let mut args = Vec::with_capacity(2 + entry.1.len() * 4);
    args.push(entry.0.clone());
    args.push(entry.1.len().to_string());
    for (key, value) in &entry.1 {
        args.push(key.clone());
        match value {
            EntryValue::Bytes(bytes) => {
                args.push("ay".into());
                args.push(bytes.len().to_string());
                args.extend(bytes.iter().map(u8::to_string));
            }
            EntryValue::Int(number) => {
                args.push("i".into());
                args.push(number.to_string());
            }
        }
    }
    args
}

impl System for BusctlUdisks {
    fn objects(&mut self) -> Result<Objects, String> {
        let reply = self.call_busctl(
            &[
                U.into(),
                "/org/freedesktop/UDisks2".into(),
                "org.freedesktop.DBus.ObjectManager".into(),
                "GetManagedObjects".into(),
            ],
            false,
        )?;
        let unwrapped = unwrap_busctl_value(&reply);
        let root = unwrapped
            .as_array()
            .and_then(|items| items.first())
            .and_then(Value::as_object)
            .ok_or_else(|| "Resposta inesperada do UDisks2 ao listar discos.".to_string())?;
        Ok(root
            .iter()
            .map(|(path, ifaces)| (path.clone(), ifaces.clone()))
            .collect::<Map<String, Value>>())
    }

    fn call(&mut self, path: &str, call: Call) -> Result<Reply, String> {
        let mut args = vec![U.into(), path.into()];
        match call {
            Call::Unmount => {
                args.extend([F.into(), "Unmount".into(), "a{sv}".into(), "0".into()]);
                self.call_busctl(&args, true)?;
                Ok(Reply::Unit)
            }
            Call::Mount => {
                args.extend([F.into(), "Mount".into(), "a{sv}".into(), "0".into()]);
                let reply = self.call_busctl(&args, true)?;
                let mount_path = unwrap_busctl_value(&reply)
                    .as_array()
                    .and_then(|items| items.first())
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| "Mount: sem resposta do UDisks2.".to_string())?;
                Ok(Reply::Path(mount_path))
            }
            Call::SetLabel(label) => {
                args.extend([
                    F.into(),
                    "SetLabel".into(),
                    "sa{sv}".into(),
                    label,
                    "0".into(),
                ]);
                self.call_busctl(&args, true)?;
                Ok(Reply::Unit)
            }
            Call::SetName(name) => {
                args.extend([P.into(), "SetName".into(), "sa{sv}".into(), name, "0".into()]);
                self.call_busctl(&args, true)?;
                Ok(Reply::Unit)
            }
            Call::AddConfiguration(new) => {
                args.extend([B.into(), "AddConfigurationItem".into(), "(sa{sv})a{sv}".into()]);
                args.extend(busctl_entry_args(&new));
                args.push("0".into());
                self.call_busctl(&args, true)?;
                Ok(Reply::Unit)
            }
            Call::UpdateConfiguration(old, new) => {
                args.extend([
                    B.into(),
                    "UpdateConfigurationItem".into(),
                    "(sa{sv})(sa{sv})a{sv}".into(),
                ]);
                args.extend(busctl_entry_args(&old));
                args.extend(busctl_entry_args(&new));
                args.push("0".into());
                self.call_busctl(&args, true)?;
                Ok(Reply::Unit)
            }
            Call::RemoveConfiguration(old) => {
                args.extend([
                    B.into(),
                    "RemoveConfigurationItem".into(),
                    "(sa{sv})a{sv}".into(),
                ]);
                args.extend(busctl_entry_args(&old));
                args.push("0".into());
                self.call_busctl(&args, true)?;
                Ok(Reply::Unit)
            }
            Call::Format { kind, label } => {
                args.extend([B.into(), "Format".into(), "sa{sv}".into(), kind]);
                if let Some(label) = label {
                    args.extend([
                        "3".into(),
                        "label".into(),
                        "s".into(),
                        label,
                        "take-ownership".into(),
                        "b".into(),
                        "true".into(),
                        "update-partition-type".into(),
                        "b".into(),
                        "true".into(),
                    ]);
                } else {
                    args.push("0".into());
                }
                self.call_busctl(&args, true)?;
                Ok(Reply::Unit)
            }
            Call::CanFormat(kind) => {
                args.extend([MANAGER.into(), "CanFormat".into(), "s".into(), kind]);
                let reply = self.call_busctl(&args, false)?;
                let unwrapped = unwrap_busctl_value(&reply);
                let arr = unwrapped
                    .as_array()
                    .ok_or_else(|| "CanFormat: sem resposta do UDisks2.".to_string())?;
                let pair = if arr.len() == 1 && arr[0].is_array() {
                    arr[0].as_array().ok_or_else(|| "CanFormat: resposta inválida.".to_string())?
                } else {
                    arr
                };
                let available = pair.first().and_then(Value::as_bool).unwrap_or(false);
                let missing = pair
                    .get(1)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                Ok(Reply::CanFormat(available, missing))
            }
            Call::CreatePartition {
                offset,
                size,
                kind,
                name,
                uuid,
            } => {
                args.extend([
                    T.into(),
                    "CreatePartition".into(),
                    "ttssa{sv}".into(),
                    offset.to_string(),
                    size.to_string(),
                    kind,
                    name,
                    "1".into(),
                    "partition-uuid".into(),
                    "s".into(),
                    uuid,
                ]);
                let reply = self.call_busctl(&args, true)?;
                let created = unwrap_busctl_value(&reply)
                    .as_array()
                    .and_then(|items| items.first())
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| "CreatePartition: sem resposta do UDisks2.".to_string())?;
                Ok(Reply::Path(created))
            }
        }
    }

    fn make_mount_dir(&mut self, target: &str) -> Result<(), String> {
        if self.elevated {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
            fs::DirBuilder::new()
                .mode(0o755)
                .create(target)
                .and_then(|()| fs::set_permissions(target, fs::Permissions::from_mode(0o755)))
                .map_err(|error| format!("Não foi possível criar {target}: {error}"))?;
            return Ok(());
        }
        let mut cmd = Command::new("/usr/bin/pkexec");
        host_environment(&mut cmd);
        let status = cmd
            .args(["/usr/bin/mkdir", "-m", "0755", "--", target])
            .status()
            .map_err(|_| "pkexec não está disponível para criar a pasta de montagem.".to_string())?;
        if !status.success() {
            return Err(format!(
                "Não foi possível criar {target} (autorização cancelada ou negada)."
            ));
        }
        Ok(())
    }

    fn reload_systemd(&mut self) -> Result<(), String> {
        let mut cmd = if self.elevated {
            let mut cmd = Command::new("/usr/bin/systemctl");
            cmd.arg("daemon-reload");
            cmd
        } else {
            let mut cmd = Command::new("/usr/bin/pkexec");
            cmd.args(["/usr/bin/systemctl", "daemon-reload"]);
            cmd
        };
        host_environment(&mut cmd);
        let output = cmd.output().map_err(|_| {
            "Falha ao recarregar o systemd (daemon-reload). pkexec indisponível.".to_string()
        })?;
        if !output.status.success() {
            let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!(
                "Falha ao recarregar o systemd (daemon-reload). {}",
                if detail.is_empty() {
                    "Autorização cancelada ou comando indisponível."
                } else {
                    &detail
                }
            ));
        }
        Ok(())
    }

    fn fstab(&mut self) -> Result<String, String> {
        fs::read_to_string("/etc/fstab")
            .map_err(|_| "Não foi possível ler /etc/fstab.".to_string())
    }

    fn sync_fstab_headers(&mut self) -> Result<(), String> {
        fstab::sync_headers()
    }

    fn path(&mut self, path: &str) -> PathState {
        let link = fs::symlink_metadata(path);
        let dir = fs::metadata(path).is_ok_and(|meta| meta.is_dir());
        PathState {
            present: link.is_ok(),
            symlink: link.is_ok_and(|meta| meta.file_type().is_symlink()),
            dir,
            empty: dir && fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none()),
            canonical: fs::canonicalize(path).is_ok_and(|real| real == Path::new(path)),
        }
    }

    fn pause(&mut self) {
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn run(request: Value) -> Result<Value, String> {
    let mut system = BusctlUdisks::connect()?;
    match request["action"].as_str().unwrap_or("") {
        "list" => {
            let objects = system.objects()?;
            let mut listing = automount::storage_listing(&objects);
            for item in &mut listing {
                let shared = item["mounts"]
                    .as_array()
                    .and_then(|mounts| mounts.first())
                    .and_then(Value::as_str)
                    .is_some_and(|mount| is_shared(Path::new(mount)));
                item["shared_between_systems"] = json!(shared);
            }
            Ok(Value::Array(listing))
        }
        "save" => automount::save(&request, &mut system),
        "operation" => automount::storage_operation(&request, &mut system),
        "format_ntfs" => automount::format_ntfs(&request, &mut system),
        "prepare_storage" => automount::prepare_storage(&request, &mut system),
        _ => Err("Operação inválida.".into()),
    }
}

fn run_admin(request: Value) -> Result<Value, String> {
    let installed = std::env::var_os("APPIMAGE").is_none();
    if !installed || !Path::new("/usr/bin/pkexec").is_file() {
        let shared = request["shared_between_systems"] == true;
        let result = run(request)?;
        return if shared {
            share_mounted(result)
        } else {
            Ok(result)
        };
    }
    let helper = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .map_err(|_| "Não foi possível localizar o executável do PeliGames.".to_string())?;
    let mut cmd = Command::new("/usr/bin/pkexec");
    host_environment(&mut cmd);
    let mut child = cmd
        .arg(helper)
        .arg(ROOT_FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Não foi possível solicitar autorização de administrador.".to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(request.to_string().as_bytes())
            .map_err(|_| {
                "Não foi possível enviar o pedido ao assistente de administrador.".to_string()
            })?;
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    let reply: Option<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .last()
        .and_then(|line| serde_json::from_str(line).ok());
    match (output.status.code(), reply) {
        (Some(0), Some(reply)) if reply.get("ok").is_some() => Ok(reply["ok"].clone()),
        (Some(0), Some(reply)) if reply["error"].is_string() => {
            Err(reply["error"].as_str().unwrap_or_default().to_string())
        }
        (Some(126), _) => Err("A autorização foi cancelada. Nada foi alterado.".into()),
        (Some(127), _) => Err("A autorização de administrador falhou. Verifique o Polkit.".into()),
        _ => Err(
            "O assistente de administrador terminou sem resposta. Atualize a lista para conferir o estado do disco."
                .into(),
        ),
    }
}

fn run_root() -> i32 {
    let reply = match serve_root() {
        Ok(result) => json!({ "ok": result }),
        Err(error) => json!({ "error": error }),
    };
    println!("{reply}");
    0
}

fn serve_root() -> Result<Value, String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("É necessário autorizar como administrador.".into());
    }
    let uid: u32 = std::env::var("PKEXEC_UID")
        .ok()
        .and_then(|uid| uid.parse().ok())
        .ok_or("Usuário solicitante desconhecido.")?;
    let mut input = String::new();
    std::io::stdin()
        .take(REQUEST_LIMIT + 1)
        .read_to_string(&mut input)
        .map_err(|_| "Pedido inválido.".to_string())?;
    if input.len() as u64 > REQUEST_LIMIT {
        return Err("Pedido de preparação muito grande.".into());
    }
    let request: Value = serde_json::from_str(&input).map_err(|_| "Pedido inválido.".to_string())?;
    if !ROOT_ACTIONS.contains(&request["action"].as_str().unwrap_or(""))
        || (request["action"] == "operation"
            && !matches!(request["operation"].as_str(), Some("mount" | "remount")))
    {
        return Err("Operação inválida.".into());
    }
    let shared = request["shared_between_systems"] == true;
    let result = run(request)?;
    if result["formatted"] == true {
        if let Some(mount) = result["mount_path"].as_str() {
            give_to(mount, uid).map_err(|error| {
                format!(
                    "Formatado e montado em {mount}, mas a pasta ficou sem permissão para o seu usuário: {error}"
                )
            })?;
        }
    }
    if shared {
        share_mounted(result)
    } else {
        Ok(result)
    }
}

fn share_mounted(mut result: Value) -> Result<Value, String> {
    let Some(mount) = result["mount_path"].as_str().map(str::to_string) else {
        return Ok(result);
    };
    share_tree(Path::new(&mount)).map_err(|error| {
        format!(
            "O armazenamento está montado em {mount}, mas não foi possível liberar a gravação para outros sistemas: {error}"
        )
    })?;
    result["shared_between_systems"] = json!(true);
    Ok(result)
}

fn share_tree(root: &Path) -> Result<(), String> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let device = fs::symlink_metadata(root)
        .map_err(|error| error.to_string())?
        .dev();
    let (mut pending, mut failed, mut first_error) = (vec![root.to_path_buf()], 0usize, None);
    let mut fail = |path: &Path, error: String| {
        failed += 1;
        first_error.get_or_insert_with(|| format!("{}: {error}", path.display()));
    };
    while let Some(folder) = pending.pop() {
        if let Err(error) = share_folder(&folder) {
            fail(&folder, error);
            continue;
        }
        let Ok(entries) = fs::read_dir(&folder) else {
            fail(&folder, "pasta ilegível".into());
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink()
                || meta.dev() != device
                || (folder == root && entry.file_name() == "lost+found")
            {
                continue;
            }
            if meta.is_dir() {
                pending.push(path);
            } else if meta.is_file() {
                let mode = if meta.mode() & 0o111 != 0 {
                    0o777
                } else {
                    0o666
                };
                if meta.mode() & 0o7777 != mode {
                    if let Err(error) = fs::set_permissions(&path, fs::Permissions::from_mode(mode)) {
                        fail(&path, error.to_string());
                    }
                }
            }
        }
    }
    match first_error {
        Some(error) => Err(format!(
            "{failed} itens sem permissão alterada (primeiro: {error})"
        )),
        None => Ok(()),
    }
}

fn is_shared(path: &Path) -> bool {
    use std::os::unix::{ffi::OsStrExt, fs::PermissionsExt};
    if !fs::metadata(path).is_ok_and(|meta| meta.permissions().mode() & 0o777 == 0o777) {
        return false;
    }
    let Ok(target) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    let mut acl = [0u8; 256];
    let size = unsafe {
        libc::getxattr(
            target.as_ptr(),
            c"system.posix_acl_default".as_ptr(),
            acl.as_mut_ptr().cast(),
            acl.len(),
        )
    };
    size > 4 && acl[4..size as usize]
        .chunks_exact(8)
        .any(|entry| entry[..4] == [0x20, 0, 7, 0])
}

fn share_folder(path: &Path) -> Result<(), String> {
    use std::os::unix::{ffi::OsStrExt, fs::PermissionsExt};
    fs::set_permissions(path, fs::Permissions::from_mode(0o777))
        .map_err(|error| error.to_string())?;
    let target = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|_| "caminho inválido".to_string())?;
    let acl = default_acl();
    let status = unsafe {
        libc::setxattr(
            target.as_ptr(),
            c"system.posix_acl_default".as_ptr(),
            acl.as_ptr().cast(),
            acl.len(),
            0,
        )
    };
    if status != 0 {
        return Err(format!(
            "ACL padrão não aceita ({})",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn default_acl() -> Vec<u8> {
    const UNDEFINED: u32 = u32::MAX;
    let mut acl = 2u32.to_le_bytes().to_vec();
    for tag in [0x01u16, 0x04, 0x20] {
        acl.extend(tag.to_le_bytes());
        acl.extend(7u16.to_le_bytes());
        acl.extend(UNDEFINED.to_le_bytes());
    }
    acl
}

fn give_to(mount: &str, uid: u32) -> Result<(), String> {
    let mut buffer = vec![0 as libc::c_char; 16384];
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut found = std::ptr::null_mut();
    let status =
        unsafe { libc::getpwuid_r(uid, &mut entry, buffer.as_mut_ptr(), buffer.len(), &mut found) };
    if status != 0 || found.is_null() {
        return Err("usuário não encontrado".into());
    }
    std::os::unix::fs::lchown(mount, Some(uid), Some(entry.pw_gid))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(1);

    fn temp_path(prefix: &str) -> std::path::PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("{prefix}-{}-{n}", std::process::id()))
    }

    #[test]
    fn unwrap_busctl_json_matches_udisks_object_shapes() {
        let reply = json!({
            "type": "a{oa{sa{sv}}}",
            "data": [{
                "/org/freedesktop/UDisks2/block_devices/sda1": {
                    "org.freedesktop.UDisks2.Block": {
                        "Device": { "type": "ay", "data": [47, 100, 101, 118, 47, 115, 100, 97, 49, 0] },
                        "IdUUID": { "type": "s", "data": "1234-5678" },
                        "Size": { "type": "t", "data": 1000000000u64 },
                        "Configuration": {
                            "type": "a(sa{sv})",
                            "data": [[
                                "fstab",
                                {
                                    "dir": { "type": "ay", "data": [47, 109, 110, 116, 47, 71, 0] },
                                    "passno": { "type": "i", "data": 2 }
                                }
                            ]]
                        }
                    }
                }
            }]
        });
        let unwrapped = unwrap_busctl_value(&reply);
        let obj = &unwrapped[0]["/org/freedesktop/UDisks2/block_devices/sda1"]
            ["org.freedesktop.UDisks2.Block"];
        assert_eq!(automount::text(&obj["Device"]), "/dev/sda1");
        assert_eq!(obj["IdUUID"], json!("1234-5678"));
        assert_eq!(
            automount::text(&obj["Configuration"][0][1]["dir"]),
            "/mnt/G"
        );
        assert_eq!(obj["Configuration"][0][1]["passno"], json!(2));
    }

    #[test]
    fn busctl_entry_args_encodes_fstab_tuple_flat() {
        let entry: Entry = (
            "fstab".into(),
            vec![
                ("dir".into(), EntryValue::Bytes(b"/mnt/A\0".to_vec())),
                ("passno".into(), EntryValue::Int(2)),
            ],
        );
        assert_eq!(
            busctl_entry_args(&entry),
            vec![
                "fstab", "2", "dir", "ay", "7", "47", "109", "110", "116", "47", "65", "0",
                "passno", "i", "2"
            ]
        );
    }

    #[test]
    fn storage_name_input_filters_invalid_and_leading_punctuation() {
        assert_eq!(storage_name_input("..--Games 2!@#"), "Games2");
        assert_eq!(
            storage_name_input("0123456789abcdef_extra"),
            "0123456789abcdef"
        );
        assert!(is_valid_storage_name("Games_SSD-1.0"));
        assert!(!is_valid_storage_name("-Games"));
        assert!(!is_valid_storage_name(""));
    }

    #[test]
    fn default_acl_matches_kernel_layout() {
        let acl = default_acl();
        assert_eq!(acl.len(), 4 + 3 * 8);
        assert_eq!(&acl[..4], &[2, 0, 0, 0]);
        assert_eq!(&acl[4..12], &[1, 0, 7, 0, 255, 255, 255, 255]);
        assert_eq!(&acl[20..24], &[0x20, 0, 7, 0]);
    }

    #[test]
    fn shared_folder_makes_new_files_writable_by_others() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_path("peligames-share");
        fs::create_dir(&dir).unwrap();
        if share_folder(&dir).is_err() {
            fs::remove_dir_all(&dir).unwrap();
            return;
        }
        let old = unsafe { libc::umask(0o077) };
        fs::write(dir.join("save.dat"), b"x").unwrap();
        fs::create_dir(dir.join("Game")).unwrap();
        unsafe { libc::umask(old) };
        assert_eq!(
            fs::metadata(dir.join("save.dat"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o666
        );
        assert_eq!(
            fs::metadata(dir.join("Game")).unwrap().permissions().mode() & 0o777,
            0o777
        );
        assert!(is_shared(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn shared_tree_opens_existing_files() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| {
            fs::symlink_metadata(path)
                .unwrap()
                .permissions()
                .mode()
                & 0o777
        };
        let dir = temp_path("peligames-share-tree");
        let outside = temp_path("peligames-outside");
        fs::create_dir_all(dir.join("Game/bin")).unwrap();
        fs::write(&outside, b"x").unwrap();
        fs::set_permissions(&outside, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(dir.join("Game/save.dat"), b"x").unwrap();
        fs::set_permissions(dir.join("Game/save.dat"), fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(dir.join("Game/bin/game.sh"), b"x").unwrap();
        fs::set_permissions(dir.join("Game/bin/game.sh"), fs::Permissions::from_mode(0o700))
            .unwrap();
        fs::set_permissions(dir.join("Game/bin"), fs::Permissions::from_mode(0o700)).unwrap();
        std::os::unix::fs::symlink(&outside, dir.join("link")).unwrap();
        assert!(!is_shared(&dir));
        if share_tree(&dir).is_ok() {
            assert_eq!(mode(&dir.join("Game/save.dat")), 0o666);
            assert_eq!(mode(&dir.join("Game/bin/game.sh")), 0o777);
            assert_eq!(mode(&dir.join("Game/bin")), 0o777);
            assert!(is_shared(&dir.join("Game/bin")));
        }
        assert_eq!(mode(&outside), 0o600, "symlink targets are never changed");
        fs::remove_dir_all(&dir).unwrap();
        fs::remove_file(&outside).unwrap();
    }
}
