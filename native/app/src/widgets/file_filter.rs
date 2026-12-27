//! Filters for the system file picker.
use gpui::SharedString;

/// Files with one of these Windows extensions, in any letter case.
pub fn windows(language: &str, extensions: &[&str]) -> (SharedString, Vec<String>) {
    let label = if language.starts_with("pt") {
        "Arquivos Windows"
    } else {
        "Windows files"
    };
    (
        label.into(),
        extensions.iter().map(|extension| pattern(extension)).collect(),
    )
}

/// Portals may use case-sensitive globs, while Windows suffixes ignore case.
fn pattern(extension: &str) -> String {
    let suffix: String = extension
        .chars()
        .map(|ch| format!("[{ch}{}]", ch.to_ascii_uppercase()))
        .collect();
    format!("*.{suffix}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_suffixes_match_in_any_case() {
        assert_eq!(super::pattern("msi"), "*.[mM][sS][iI]");
    }
}
