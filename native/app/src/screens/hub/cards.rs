pub(crate) fn addon_description(
    m: &peligames_addon_kit::manifest::Manifest,
    language: &str,
) -> String {
    m.contributions
        .iter()
        .find_map(|c| {
            c.descriptions.get(language).or_else(|| {
                c.descriptions
                    .get(language.split('-').next().unwrap_or("en"))
            })
        })
        .unwrap_or(&m.summary)
        .clone()
}

pub(crate) fn addon_project_url(m: &peligames_addon_kit::manifest::Manifest) -> String {
    match m.id.as_str() {
        "anr" => "https://github.com/apex-compute/ANR".into(),
        "optiscaler" => "https://github.com/optiscaler/OptiScaler".into(),
        _ => m.repository.clone(),
    }
}
