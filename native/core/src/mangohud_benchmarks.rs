//! MangoHUD benchmark file discovery, CSV stats parser, and comparison helpers.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SCAN_ENTRIES: usize = 4096;
const MAX_RESULTS: usize = 80;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchmarkFile {
    pub name: String,
    pub size: u64,
    pub modified: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedBenchmark {
    pub id: String,
    pub name: String,
    pub modified: u64,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkStats {
    pub samples: usize,
    pub average_fps: f64,
    pub low_1: f64,
    pub low_01: f64,
    pub frame_time: f64,
    pub gpu_power: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub cpu_load: Option<f64>,
    pub gpu_load: Option<f64>,
    pub ram_used: Option<f64>,
    pub vram_used: Option<f64>,
    pub duration: Option<f64>,
    pub graph: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsightTone {
    Neutral,
    Positive,
    Negative,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparisonInsight {
    pub text: String,
    pub tone: InsightTone,
}

/// Canonical folder where MangoHUD records per-game benchmark CSVs.
pub fn folder() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::config_dir)
        .ok_or("Diretório de configuração indisponível.")?;
    Ok(base.join("MangoHud"))
}

fn valid_csv_name(name: &str) -> Result<&str, String> {
    if name.is_empty()
        || name.len() > 255
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
        || !name.to_ascii_lowercase().ends_with(".csv")
    {
        return Err("Nome de benchmark inválido.".into());
    }
    Ok(name)
}

fn safe_regular_file(path: &Path) -> Option<(u64, u64)> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return None;
    }
    let euid = unsafe { libc::geteuid() };
    if meta.uid() != euid || meta.len() > MAX_BYTES {
        return None;
    }
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((meta.len(), modified))
}

fn canonical_token(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

fn game_tokens(
    game_name: Option<&str>,
    executable: Option<&str>,
    game_directory: Option<&str>,
) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut push = |raw: &str| {
        let norm = canonical_token(raw);
        if norm.len() >= 2 && !tokens.contains(&norm) {
            tokens.push(norm);
        }
    };
    if let Some(name) = game_name {
        push(name);
        push(&crate::mangohud_config::game_folder(name));
    }
    if let Some(exec) = executable {
        let p = Path::new(exec);
        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            push(stem);
        }
        if let Some(file) = p.file_name().and_then(|s| s.to_str()) {
            push(file);
        }
    }
    if let Some(dir) = game_directory {
        if let Some(name) = Path::new(dir).file_name().and_then(|s| s.to_str()) {
            push(name);
        }
    }
    tokens
}

fn matches_game(file_name: &str, tokens: &[String]) -> bool {
    if tokens.is_empty() {
        return true;
    }
    let stem = file_name
        .strip_suffix(".csv")
        .or_else(|| file_name.strip_suffix(".CSV"))
        .unwrap_or(file_name);
    let hay = canonical_token(stem);
    tokens.iter().any(|t| hay.contains(t))
}

fn scan_dir(dir: &Path, tokens: &[String], out: &mut Vec<BenchmarkFile>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.take(MAX_SCAN_ENTRIES).flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".csv") || lower.ends_with("_summary.csv") {
            continue;
        }
        if !matches_game(name, tokens) {
            continue;
        }
        if let Some((size, modified)) = safe_regular_file(&path) {
            out.push(BenchmarkFile {
                name: name.to_string(),
                size,
                modified,
            });
        }
    }
}

/// Lists matching MangoHUD benchmark CSVs inside `~/.config/MangoHud` and its game subfolder.
pub fn list(
    game_name: Option<&str>,
    executable: Option<&str>,
    game_directory: Option<&str>,
) -> Result<Vec<BenchmarkFile>, String> {
    list_in(&folder()?, game_name, executable, game_directory)
}

/// Explicit-directory variant for isolated unit and UI tests.
pub fn list_in(
    root: &Path,
    game_name: Option<&str>,
    executable: Option<&str>,
    game_directory: Option<&str>,
) -> Result<Vec<BenchmarkFile>, String> {
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let tokens = game_tokens(game_name, executable, game_directory);
    let mut results = Vec::new();
    if let Some(name) = game_name {
        let sub = root.join(crate::mangohud_config::game_folder(name));
        if sub.is_dir() {
            // Inside the dedicated game subfolder, all CSVs belong to that game.
            scan_dir(&sub, &[], &mut results);
        }
    }
    scan_dir(root, &tokens, &mut results);
    results.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    results.dedup_by(|a, b| a.name == b.name);
    results.truncate(MAX_RESULTS);
    Ok(results)
}

fn read_bounded(path: &Path) -> Result<String, String> {
    let (size, _) =
        safe_regular_file(path).ok_or("Arquivo de benchmark inválido ou excede 16 MiB.")?;
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(size as usize);
    (&mut file)
        .take(MAX_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() as u64 > MAX_BYTES {
        return Err("Arquivo de benchmark excede o limite de 16 MiB.".into());
    }
    String::from_utf8(buf).map_err(|_| "Arquivo de benchmark não está em UTF-8 válido.".into())
}

/// Reads a named benchmark CSV from the MangoHUD config directory (or its game subfolder).
pub fn read(name: &str, game_name: Option<&str>) -> Result<String, String> {
    read_in(&folder()?, name, game_name)
}

/// Explicit-directory CSV read helper.
pub fn read_in(root: &Path, name: &str, game_name: Option<&str>) -> Result<String, String> {
    let valid = valid_csv_name(name)?;
    if let Some(game) = game_name {
        let sub = root
            .join(crate::mangohud_config::game_folder(game))
            .join(valid);
        if sub.is_file() {
            return read_bounded(&sub);
        }
    }
    let direct = root.join(valid);
    if !direct.is_file() {
        return Err(format!("Registro '{valid}' não encontrado em MangoHUD."));
    }
    read_bounded(&direct)
}

/// Reads an arbitrary manually chosen CSV path.
pub fn selected(path: &Path) -> Result<SelectedBenchmark, String> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Arquivo CSV inválido.")?
        .to_string();
    let (_, modified) =
        safe_regular_file(path).ok_or("Arquivo CSV inválido, protegido ou maior que 16 MiB.")?;
    let content = read_bounded(path)?;
    Ok(SelectedBenchmark {
        id: format!("manual:{}", path.display()),
        name,
        modified,
        content,
    })
}

fn split_csv_cells(line: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut value = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if quoted && chars.peek() == Some(&'"') {
                value.push('"');
                chars.next();
            } else {
                quoted = !quoted;
            }
        } else if c == ',' && !quoted {
            result.push(value.trim().to_string());
            value.clear();
        } else {
            value.push(c);
        }
    }
    result.push(value.trim().to_string());
    result
}

/// Parses a complete MangoHUD CSV log matching the frontend `parseBenchmark` computation.
pub fn parse_benchmark(csv: &str) -> Result<BenchmarkStats, String> {
    let stripped = csv.strip_prefix('\u{feff}').unwrap_or(csv);
    let lines: Vec<&str> = stripped.lines().collect();
    let Some(header_idx) = lines.iter().position(|line| {
        let keys: Vec<String> = split_csv_cells(line)
            .into_iter()
            .map(|k| k.to_ascii_lowercase())
            .collect();
        keys.iter().any(|k| k == "fps") && keys.iter().any(|k| k == "frametime")
    }) else {
        return Err(
            "CSV sem as colunas FPS e frametime do MangoHUD. Escolha o registro completo, não o arquivo summary."
                .into(),
        );
    };
    let keys: Vec<String> = split_csv_cells(lines[header_idx])
        .into_iter()
        .map(|k| k.to_ascii_lowercase())
        .collect();
    let idx = |name: &str| keys.iter().position(|k| k == name);
    let fps_i = idx("fps");
    let ft_i = idx("frametime");
    let elapsed_i = idx("elapsed");
    let power_i = idx("gpu_power");
    let temp_i = idx("gpu_temp");
    let cpu_i = idx("cpu_load");
    let gpu_i = idx("gpu_load");
    let ram_i = idx("ram_used");
    let vram_i = idx("gpu_vram_used");

    let mut timings = Vec::new();
    let mut power = Vec::new();
    let mut temperatures = Vec::new();
    let mut cpu_loads = Vec::new();
    let mut gpu_loads = Vec::new();
    let mut ram = Vec::new();
    let mut vram = Vec::new();
    let mut last_elapsed: Option<f64> = None;

    for line in &lines[header_idx + 1..] {
        if line.trim().is_empty() {
            continue;
        }
        let row = split_csv_cells(line);
        let num = |col: Option<usize>| -> Option<f64> {
            let cell = col.and_then(|i| row.get(i))?.trim();
            if cell.is_empty() {
                return None;
            }
            cell.parse::<f64>().ok().filter(|v| v.is_finite())
        };
        let (Some(fps), Some(frametime)) = (num(fps_i), num(ft_i)) else {
            continue;
        };
        if fps <= 0.0 || frametime <= 0.0 {
            continue;
        }
        timings.push(frametime);
        if let Some(el) = num(elapsed_i) {
            last_elapsed = Some(el);
        }
        if let Some(v) = num(gpu_i).filter(|v| (0.0..=100.0).contains(v)) {
            gpu_loads.push(v);
        }
        if let Some(v) = num(ram_i).filter(|v| *v >= 0.0) {
            ram.push(v);
        }
        if let Some(v) = num(vram_i).filter(|v| *v >= 0.0) {
            vram.push(v);
        }
        if let Some(v) = num(cpu_i).filter(|v| (0.0..=100.0).contains(v)) {
            cpu_loads.push(v);
        }
        if let Some(v) = num(power_i).filter(|v| *v > 0.0) {
            power.push(v);
        }
        if let Some(v) = num(temp_i).filter(|v| *v > 0.0) {
            temperatures.push(v);
        }
    }
    if timings.is_empty() {
        return Err(
            "Esse registro ainda não contém amostras válidas. Encerre a gravação e atualize a lista."
                .into(),
        );
    }

    let avg = |values: &[f64]| -> f64 { values.iter().sum::<f64>() / values.len() as f64 };
    let frame_time = avg(&timings);
    let mut sorted = timings.clone();
    sorted.sort_by(|a, b| b.total_cmp(a));
    let low = |fraction: f64| -> f64 {
        let count = ((sorted.len() as f64 * fraction).ceil() as usize).max(1);
        1000.0 / avg(&sorted[..count.min(sorted.len())])
    };
    let buckets = timings.len().min(120);
    let graph = (0..buckets)
        .map(|i| {
            let start = i * timings.len() / buckets;
            let end = ((i + 1) * timings.len() / buckets).max(start + 1);
            avg(&timings[start..end.min(timings.len())])
        })
        .collect();
    Ok(BenchmarkStats {
        samples: timings.len(),
        average_fps: 1000.0 / frame_time,
        low_1: low(0.01),
        low_01: low(0.001),
        frame_time,
        gpu_power: (!power.is_empty()).then(|| avg(&power)),
        gpu_temp: (!temperatures.is_empty()).then(|| avg(&temperatures)),
        cpu_load: (!cpu_loads.is_empty()).then(|| avg(&cpu_loads)),
        gpu_load: (!gpu_loads.is_empty()).then(|| avg(&gpu_loads)),
        ram_used: (!ram.is_empty()).then(|| avg(&ram)),
        vram_used: (!vram.is_empty()).then(|| avg(&vram)),
        duration: last_elapsed.filter(|v| *v > 0.0).map(|v| v / 1e9),
        graph,
    })
}

pub fn test_label(value: &str, index: usize) -> String {
    let trimmed = value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let truncated: String = trimmed.chars().take(48).collect();
    if truncated.is_empty() {
        format!("Teste {}", if index == 0 { "A" } else { "B" })
    } else {
        truncated
    }
}

pub fn format_pt_decimal(value: f64, decimals: usize) -> String {
    let factor = 10_f64.powi(decimals as i32);
    let rounded = (value * factor).round() / factor;
    let formatted = format!("{rounded:.decimals$}");
    let trimmed = if decimals > 0 {
        formatted
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    } else {
        formatted
    };
    trimmed.replace('.', ",")
}

pub fn comparison_insight(
    key: &str,
    unit: &str,
    lower_is_better: bool,
    a: Option<f64>,
    b: Option<f64>,
) -> ComparisonInsight {
    let (Some(av), Some(bv)) = (a.filter(|v| v.is_finite()), b.filter(|v| v.is_finite())) else {
        return ComparisonInsight {
            text: "Sem dados para comparar".into(),
            tone: InsightTone::Neutral,
        };
    };
    let difference = bv - av;
    if difference.abs() < 1e-9 {
        return ComparisonInsight {
            text: "Sem diferença".into(),
            tone: InsightTone::Neutral,
        };
    }
    let direction = if difference > 0.0 { "mais" } else { "menos" };
    let abs_text = if difference.abs() < 0.1 {
        "<0,1".to_string()
    } else {
        format_pt_decimal(difference.abs(), 1)
    };
    let percent = (av > 0.0).then(|| {
        let delta = (difference / av * 100.0).abs();
        if delta < 0.1 {
            "<0,1".to_string()
        } else {
            format_pt_decimal(delta, 1)
        }
    });
    let text = if matches!(key, "average_fps" | "low_1" | "low_01") {
        match percent {
            Some(pct) => format!("{pct}% {direction} FPS em B"),
            None => format!("{abs_text} FPS a {direction} em B"),
        }
    } else if key == "frame_time" {
        match percent {
            Some(pct) => format!("{pct}% {direction} tempo por quadro em B"),
            None => format!("{abs_text} ms a {direction} em B"),
        }
    } else if unit == "%" {
        format!("{abs_text} p.p. a {direction} em B")
    } else {
        format!(
            "{abs_text} {} a {direction} em B",
            if unit.is_empty() { "amostras" } else { unit }
        )
    };
    let scored = matches!(key, "average_fps" | "low_1" | "low_01" | "frame_time");
    let improved = if lower_is_better {
        difference < 0.0
    } else {
        difference > 0.0
    };
    let tone = if !scored {
        InsightTone::Neutral
    } else if improved {
        InsightTone::Positive
    } else {
        InsightTone::Negative
    };
    ComparisonInsight { text, tone }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{tag}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_mangohud_csv_and_computes_percentiles_and_insight() {
        let csv = "\u{feff}os,Linux\nfps,frametime,cpu_load,gpu_load,ram_used,gpu_vram_used,gpu_power,gpu_temp,elapsed\n\
100,10.0,30,95,12.0,6.5,200,65,1000000000\n\
50,20.0,40,99,12.2,6.7,210,67,2500000000\n\
invalid,row\n";
        let stats = parse_benchmark(csv).unwrap();
        assert_eq!(stats.samples, 2);
        assert!((stats.frame_time - 15.0).abs() < 1e-6);
        assert!((stats.average_fps - (1000.0 / 15.0)).abs() < 1e-6);
        assert!((stats.low_1 - 50.0).abs() < 1e-6);
        assert!((stats.duration.unwrap() - 2.5).abs() < 1e-6);
        assert_eq!(stats.graph.len(), 2);

        let insight = comparison_insight("average_fps", "FPS", false, Some(60.0), Some(75.0));
        assert_eq!(insight.tone, InsightTone::Positive);
        assert_eq!(insight.text, "25% mais FPS em B");
    }

    #[test]
    fn lists_game_benchmarks_ignoring_summary_and_symlinks() {
        let root = temp_dir("peligames-bench-list");
        let game_sub = root.join(crate::mangohud_config::game_folder("Hollow Knight"));
        fs::create_dir_all(&game_sub).unwrap();
        fs::write(game_sub.join("run1.csv"), "fps,frametime\n60,16.6\n").unwrap();
        fs::write(game_sub.join("run1_summary.csv"), "avg\n60\n").unwrap();
        fs::write(root.join("Hollow_Knight_2026.csv"), "fps,frametime\n120,8.3\n").unwrap();
        fs::write(root.join("Other_Game.csv"), "fps,frametime\n30,33.3\n").unwrap();

        let listed = list_in(&root, Some("Hollow Knight"), None, None).unwrap();
        let names: Vec<_> = listed.iter().map(|f| f.name.as_str()).collect();
        assert!(names.contains(&"run1.csv"));
        assert!(names.contains(&"Hollow_Knight_2026.csv"));
        assert!(!names.contains(&"run1_summary.csv"));
        assert!(!names.contains(&"Other_Game.csv"));

        let content = read_in(&root, "run1.csv", Some("Hollow Knight")).unwrap();
        assert!(content.contains("60,16.6"));
        fs::remove_dir_all(&root).unwrap();
    }
}
