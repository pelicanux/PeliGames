//! Bounds and URI validation for native add-on views.
use super::{Control, Section, View};
use std::collections::BTreeSet;

fn text(s: &str) -> crate::Result<()> {
    if s.len() > 8192 || s.contains('\0') {
        Err("Invalid native text".into())
    } else {
        Ok(())
    }
}

fn large_text(s: &str) -> crate::Result<()> {
    if s.len() > 65_536 || s.contains('\0') {
        Err("Invalid large native text".into())
    } else {
        Ok(())
    }
}

/// Largest log in one view: half of a whole protocol message.
pub const LOG_TEXT_BYTES: usize = crate::protocol::MAX_MESSAGE_BYTES / 2;

fn log_text(s: &str) -> crate::Result<()> {
    if s.len() > LOG_TEXT_BYTES || s.contains('\0') {
        Err("Invalid native log".into())
    } else {
        Ok(())
    }
}

fn safe_https_url(url: &str) -> crate::Result<()> {
    if !url.starts_with("https://") || url.len() > 2048 || url.chars().any(char::is_control) {
        return Err("Invalid project link".into());
    }
    Ok(())
}

fn safe_media_url(url: &str) -> crate::Result<()> {
    if url.starts_with("https://") {
        // Reject embedded credentials (https://user:pass@host)
        let after = &url["https://".len()..];
        let host_part = after.split('/').next().unwrap_or("");
        if host_part.contains('@') || url.len() > 2048 || url.chars().any(char::is_control) {
            return Err("Invalid media URL".into());
        }
        return Ok(());
    }
    if embedded_image(url).is_some() && url.len() <= 512 * 1024 {
        return Ok(());
    }
    Err("Invalid media image source".into())
}

/// Base64 payload of an image the service embedded in its view.
pub fn embedded_image(url: &str) -> Option<&str> {
    ["data:image/png;base64,", "data:image/jpeg;base64,"]
        .iter()
        .find_map(|prefix| url.strip_prefix(prefix))
}

fn check_id(id: &str, ids: &mut BTreeSet<String>) -> crate::Result<()> {
    if id.is_empty()
        || id.len() > 160
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
        || !ids.insert(id.to_owned())
    {
        return Err(format!("Invalid or duplicate control id: \"{id}\""));
    }
    Ok(())
}

fn validate_tiles(
    tiles: &[super::ActionTile],
    limit: usize,
    limit_err: &str,
    ids: &mut BTreeSet<String>,
) -> crate::Result<()> {
    if tiles.len() > limit {
        return Err(limit_err.into());
    }
    for tile in tiles {
        text(&tile.label)?;
        text(&tile.icon)?;
        if tile.extensions.len() > 32 {
            return Err("Too many tile file extensions".into());
        }
        for ext in &tile.extensions {
            text(ext)?;
        }
        check_id(&tile.id, ids)?;
    }
    Ok(())
}

fn validate_metadata(metadata: &[super::Choice]) -> crate::Result<()> {
    if metadata.len() > 12 {
        return Err("Too many file metadata fields".into());
    }
    for field in metadata {
        text(&field.label)?;
        text(&field.value)?;
    }
    Ok(())
}

fn validate_reorder(item: Option<&super::ReorderItem>) -> crate::Result<()> {
    if let Some(item) = item {
        check_id(&item.action, &mut BTreeSet::new())?;
        crate::manifest::identifier(&item.group)?;
        if item.value.is_empty() || item.value.contains(':') {
            return Err("Invalid sortable item".into());
        }
        text(&item.value)?;
    }
    Ok(())
}

fn validate_preview(frame: &super::PreviewFrame) -> crate::Result<()> {
    text(&frame.position)?;
    if frame.lines.len() > 48
        || ![frame.background_opacity, frame.opacity].into_iter().all(|v| (0. ..=1.).contains(&v))
        || !(0.25..=4.).contains(&frame.font_scale)
        || !(0. ..=32.).contains(&frame.radius)
        || ![frame.offset_x, frame.offset_y].into_iter().all(|v| (-200. ..=200.).contains(&v))
        || frame.background_color > 0xffffff
        || frame.graph_color.is_some_and(|color| color > 0xffffff)
    {
        return Err("Invalid preview frame".into());
    }
    for line in &frame.lines {
        text(&line.label)?;
        text(&line.value)?;
        if line.color > 0xffffff {
            return Err("Invalid preview color".into());
        }
    }
    Ok(())
}

fn validate_controls(
    items: &[Control],
    depth: usize,
    count: &mut usize,
    ids: &mut BTreeSet<String>,
) -> crate::Result<()> {
    if depth > 5 {
        return Err("Native controls are nested too deeply".into());
    }
    for c in items {
        *count += 1;
        if *count > 4096 {
            return Err("Too many native controls".into());
        }
        match c {
            Control::Info { id, text: hint } => {
                check_id(id, ids)?;
                text(hint)?;
            }
            Control::Inventory { label, hint, items } => {
                text(label)?;
                text(hint)?;
                if items.len() > 64 {
                    return Err("Too many status items".into());
                }
                for item in items {
                    text(&item.label)?;
                    text(&item.value)?;
                }
            }
            Control::Row {
                label,
                text: hint,
                controls: children,
            } => {
                text(label)?;
                text(hint)?;
                validate_controls(children, depth + 1, count, ids)?;
            }
            Control::Dialog { title, icon, close_id, close_label, controls, footer, .. } => {
                if depth > 0 {
                    return Err("A native dialog must be a top-level control".into());
                }
                text(title)?;
                text(icon)?;
                text(close_label)?;
                check_id(close_id, ids)?;
                validate_controls(controls, depth + 1, count, ids)?;
                validate_controls(footer, depth + 1, count, ids)?;
            }
            Control::IconHeading { icon, title, subtitle, actions } => {
                text(icon)?;
                text(title)?;
                text(subtitle)?;
                validate_controls(actions, depth + 1, count, ids)?;
            }
            Control::AccentNote { icon, text: body } => {
                text(icon)?;
                text(body)?;
            }
            Control::StatusStrip { badge, detail, actions, .. } => {
                text(badge)?;
                text(detail)?;
                validate_controls(actions, depth + 1, count, ids)?;
            }
            Control::Heading { text: title } => text(title)?,
            Control::SettingsHeading { title, hint, badge, .. } => {
                text(title)?;
                text(hint)?;
                text(badge)?;
            }
            Control::PageFooter { actions } => {
                if depth != 0 || actions.is_empty() {
                    return Err("A native page footer must have top-level actions".into());
                }
                validate_controls(actions, depth + 1, count, ids)?;
            }
            Control::FormCard { heading, badge, body } => {
                text(badge)?;
                validate_controls(std::slice::from_ref(heading.as_ref()), depth + 1, count, ids)?;
                validate_controls(body, depth + 1, count, ids)?;
            }
            Control::CheckRow { id, label, detail, description, metadata, .. } => {
                check_id(id, ids)?;
                text(label)?;
                text(detail)?;
                text(description)?;
                validate_metadata(metadata)?;
            }
            Control::FileRow { id, title, metadata, description, actions, .. } => {
                check_id(id, ids)?;
                text(title)?;
                text(description)?;
                validate_metadata(metadata)?;
                validate_controls(actions, depth + 1, count, ids)?;
            }
            Control::DisclosureGrid { id, label, cards } => {
                check_id(id, ids)?;
                text(label)?;
                *count += cards.len();
                if *count > 4096 {
                    return Err("Too many native controls".into());
                }
                for card in cards {
                    text(&card.title)?;
                    text(&card.metadata)?;
                    text(&card.detail)?;
                    text(&card.description)?;
                    check_id(&card.action_id, ids)?;
                    text(&card.action_icon)?;
                    text(&card.action_label)?;
                }
            }
            Control::StatusCard { icon, title, subtitle, body, actions, .. } => {
                text(icon)?;
                text(title)?;
                text(subtitle)?;
                validate_controls(body, depth + 1, count, ids)?;
                validate_controls(actions, depth + 1, count, ids)?;
            }
            Control::Inline { controls: children } => {
                validate_controls(children, depth + 1, count, ids)?;
            }
            Control::Split {
                left,
                right,
                left_percent,
            } => {
                if *left_percent < 15 || *left_percent > 85 {
                    return Err("Invalid split ratio".into());
                }
                validate_controls(left, depth + 1, count, ids)?;
                validate_controls(right, depth + 1, count, ids)?;
            }
            Control::Link { label, url } => {
                text(label)?;
                safe_https_url(url)?;
            }
            Control::Text { label, text: body } => {
                text(label)?;
                large_text(body)?;
            }
            Control::Path { label, path } | Control::FolderButton { label, path } => {
                text(label)?;
                if !path.is_absolute() || path.to_string_lossy().len() > 4096 {
                    return Err("Invalid native path".into());
                }
            }
            Control::Select {
                id,
                label,
                value,
                choices,
                ..
            } => {
                text(label)?;
                text(value)?;
                if choices.len() > 512 {
                    return Err("Too many native choices".into());
                }
                let mut keys = BTreeSet::new();
                for choice in choices {
                    text(&choice.label)?;
                    text(&choice.value)?;
                    if !keys.insert(&choice.value) {
                        return Err("Duplicate native choice".into());
                    }
                }
                check_id(id, ids)?;
            }
            Control::Switch {
                id,
                label,
                hint,
                on,
                off,
                ..
            } => {
                text(label)?;
                text(hint)?;
                text(on)?;
                text(off)?;
                check_id(id, ids)?;
            }
            Control::Shortcut {
                id, label, value, ..
            } => {
                text(label)?;
                text(value)?;
                check_id(id, ids)?;
            }
            Control::LabeledButton { id, label, icon, confirmation, .. } => {
                check_id(id, ids)?;
                text(label)?;
                text(icon)?;
                if let Some(confirmation) = confirmation { text(confirmation)?; }
            }
            Control::Button {
                id,
                label,
                confirmation,
                ..
            } => {
                text(label)?;
                if let Some(v) = confirmation {
                    text(v)?;
                }
                check_id(id, ids)?;
            }
            Control::Host { id, label, .. } => {
                text(label)?;
                check_id(id, ids)?;
            }
            Control::Input {
                id,
                label,
                placeholder,
                value,
                submit_label,
                ..
            } => {
                text(label)?;
                text(placeholder)?;
                text(value)?;
                text(submit_label)?;
                check_id(id, ids)?;
            }
            Control::Check {
                id, label, hint, ..
            } => {
                text(label)?;
                text(hint)?;
                check_id(id, ids)?;
            }
            Control::Comparison(comparison) => {
                text(&comparison.title)?;
                text(&comparison.hint)?;
                text(&comparison.notice)?;
                validate_controls(std::slice::from_ref(comparison.mode.as_ref()), depth + 1, count, ids)?;
                validate_controls(&comparison.actions, depth + 1, count, ids)?;
                for picker in &comparison.pickers {
                    validate_controls(picker, depth + 1, count, ids)?;
                }
                for value in comparison.labels.iter().chain(&comparison.recordings) {
                    text(value)?;
                }
                if comparison.metrics.len() > 24 {
                    return Err("Too many comparison metrics".into());
                }
                for metric in &comparison.metrics {
                    for value in [&metric.label, &metric.group, &metric.description, &metric.unit, &metric.difference] {
                        text(value)?;
                    }
                    if metric.values.iter().flatten().any(|value| !value.is_finite() || *value < 0.) {
                        return Err("Invalid comparison value".into());
                    }
                }
                for series in &comparison.samples {
                    if series.len() > 120 || series.iter().any(|value| !value.is_finite() || *value < 0.) {
                        return Err("Invalid comparison chart data".into());
                    }
                }
            }
            Control::BarSeries { label, samples, maximum } => {
                text(label)?;
                if !maximum.is_finite() || *maximum <= 0.
                    || samples.len() > 120
                    || samples.iter().any(|v| !v.is_finite() || *v < 0. || v > maximum)
                {
                    return Err("Invalid native chart data".into());
                }
            }
            Control::Progress { label, detail, .. } => {
                text(label)?;
                text(detail)?;
            }
            Control::FilePicker {
                id,
                label,
                hint,
                extensions,
                ..
            } => {
                text(label)?;
                text(hint)?;
                validate_extensions(extensions)?;
                check_id(id, ids)?;
            }
            Control::SettingRow { label, hint, reorder, icon, controls, .. } => {
                text(icon)?;
                validate_reorder(reorder.as_ref())?;
                text(label)?;
                text(hint)?;
                validate_controls(controls, depth + 1, count, ids)?;
            }
            Control::PositionPreview { id, hint, positions, frame, actions, footer, status } => {
                text(status)?;
                validate_controls(footer, depth + 1, count, ids)?;
                check_id(id, ids)?;
                text(hint)?;
                if positions.len() != 9 {
                    return Err("Invalid preview positions".into());
                }
                validate_metadata(positions)?;
                validate_preview(frame)?;
                validate_controls(actions, depth + 1, count, ids)?;
            }
            Control::PaletteChoices { id, choices } => {
                check_id(id, ids)?;
                if choices.len() > 16 {
                    return Err("Too many color palettes".into());
                }
                for choice in choices {
                    text(&choice.name)?;
                    if choice.colors.len() > 8 || choice.colors.iter().any(|color| *color > 0xffffff) {
                        return Err("Invalid color palette".into());
                    }
                }
            }
            Control::PreviewGrid { id, styles } => {
                check_id(id, ids)?;
                if styles.len() > 12 {
                    return Err("Too many preview styles".into());
                }
                for style in styles {
                    text(&style.value)?;
                    text(&style.label)?;
                    text(&style.description)?;
                    validate_preview(&style.frame)?;
                }
            }
            Control::TogglePill { id, label, reorder, .. } => {
                validate_reorder(reorder.as_ref())?;
                check_id(id, ids)?;
                text(label)?;
            }
            Control::Range { id, value, min, max, step, .. }
            | Control::NumberField { id, value, min, max, step } => {
                check_id(id, ids)?;
                if ![value, min, max, step].into_iter().all(|number| number.is_finite())
                    || !(min..=max).contains(&value)
                    || min >= max || *step <= 0. || step > &(max - min)
                {
                    return Err("Invalid numeric range".into());
                }
            }
            Control::OptionalNumberField { id, value, min, max, step, placeholder } => {
                check_id(id, ids)?;
                text(placeholder)?;
                if min >= max || *step == 0 || *step > max - min || value.is_some_and(|value| value < *min || value > *max) {
                    return Err("Invalid optional numeric range".into());
                }
            }
            Control::PlainField { id, value, placeholder } => {
                check_id(id, ids)?;
                text(value)?;
                text(placeholder)?;
            }
            Control::ColorField { id, value, .. } => {
                check_id(id, ids)?;
                if value.len() != 6 || !value.bytes().all(|digit| digit.is_ascii_hexdigit()) {
                    return Err("Invalid color field".into());
                }
            }
            Control::KeyBinding { id, label, value, default, .. } => {
                check_id(id, ids)?;
                text(label)?;
                text(value)?;
                text(default)?;
            }
            Control::Segmented { id, value, choices }
            | Control::PillTabs { id, value, choices, .. } => {
                text(value)?;
                if choices.len() > 32 {
                    return Err("Too many pill tabs".into());
                }
                for c in choices {
                    text(&c.value)?;
                    text(&c.label)?;
                }
                check_id(id, ids)?;
            }
            Control::SegmentedOptions { id, value, choices, .. } => {
                text(value)?;
                if choices.len() > 32 || !choices.iter().any(|choice| choice.value == *value) {
                    return Err("Invalid segmented options".into());
                }
                for choice in choices {
                    text(&choice.value)?;
                    text(&choice.label)?;
                    text(&choice.detail)?;
                }
                check_id(id, ids)?;
            }
            Control::TileGrid { tiles, .. } => {
                validate_tiles(tiles, 24, "Too many action tiles", ids)?;
            }
            Control::EmptyState {
                title,
                subtitle,
                actions,
            } => {
                text(title)?;
                text(subtitle)?;
                validate_tiles(actions, 8, "Too many empty-state actions", ids)?;
            }
            Control::Callout {
                icon,
                title,
                subtitle,
                items,
                actions,
            } => {
                text(icon)?;
                text(title)?;
                text(subtitle)?;
                if items.len() > 8 {
                    return Err("Too many callout items".into());
                }
                for item in items {
                    text(&item.icon)?;
                    text(&item.title)?;
                    text(&item.text)?;
                }
                validate_controls(actions, depth + 1, count, ids)?;
            }
            Control::IconButton {
                id,
                icon,
                label,
                confirmation,
                ..
            } => {
                text(icon)?;
                text(label)?;
                if let Some(v) = confirmation {
                    text(v)?;
                }
                check_id(id, ids)?;
            }
            Control::ToolButton {
                id, icon, label, ..
            } => {
                text(icon)?;
                text(label)?;
                check_id(id, ids)?;
            }
            Control::ExpandableItem { id, header, body } => {
                check_id(id, ids)?;
                if !matches!(header.as_ref(), Control::Item { .. }) {
                    return Err("An expandable item requires an item header".into());
                }
                validate_controls(std::slice::from_ref(header.as_ref()), depth + 1, count, ids)?;
                if let Some(body) = body {
                    validate_controls(body, depth + 1, count, ids)?;
                }
            }
            Control::Item {
                badge,
                leading,
                title,
                subtitle,
                actions,
                reorder,
                ..
            } => {
                validate_reorder(reorder.as_ref())?;
                if let Some(b) = badge {
                    text(b)?;
                }
                text(title)?;
                text(subtitle)?;
                validate_controls(leading, depth + 1, count, ids)?;
                validate_controls(actions, depth + 1, count, ids)?;
            }
            Control::Toolbar { text: body, controls } => {
                text(body)?;
                validate_controls(controls, depth + 1, count, ids)?;
            }
            Control::ScrollList {
                id,
                max_height,
                items,
            } => {
                if !(120..=900).contains(max_height) {
                    return Err("Invalid scroll list height".into());
                }
                check_id(id, ids)?;
                validate_controls(items, depth + 1, count, ids)?;
            }
            Control::MediaGrid { items } => {
                if items.len() > 120 {
                    return Err("Too many media cards".into());
                }
                for item in items {
                    text(&item.title)?;
                    text(&item.subtitle)?;
                    text(&item.meta)?;
                    text(&item.summary)?;
                    if let Some(badge) = &item.badge {
                        text(badge)?;
                    }
                    if let Some(url) = &item.image_url {
                        safe_media_url(url)?;
                    }
                    check_id(&item.id, ids)?;
                }
            }
            Control::MediaHero {
                title,
                subtitle,
                hint,
                image_url,
                actions,
            } => {
                text(title)?;
                text(subtitle)?;
                text(hint)?;
                if let Some(url) = image_url {
                    safe_media_url(url)?;
                }
                validate_controls(actions, depth + 1, count, ids)?;
            }
            Control::RadioGroup { id, value, choices, .. } | Control::ChoiceCards { id, value, choices, .. } => {
                if let Control::RadioGroup { label, .. } = c {
                    text(label)?;
                }
                if let Control::ChoiceCards { icons, pickers, .. } = c {
                    if !pickers.is_empty() && pickers.len() != choices.len() {
                        return Err("Invalid choice card file pickers".into());
                    }
                    for picker in pickers {
                        check_id(&picker.id, ids)?;
                        validate_extensions(&picker.extensions)?;
                    }
                    if !icons.is_empty() && icons.len() != choices.len() {
                        return Err("Invalid choice card icons".into());
                    }
                    for icon in icons { text(icon)?; }
                }
                text(value)?;
                if choices.len() > 128 {
                    return Err("Too many radio choices".into());
                }
                for choice in choices {
                    text(&choice.value)?;
                    text(&choice.label)?;
                    text(&choice.detail)?;
                }
                check_id(id, ids)?;
            }
            Control::LogViewer {
                text: body,
                copy_label,
                more_id,
                more_label,
                empty_text,
                actions,
            } => {
                log_text(body)?;
                validate_controls(actions, depth + 1, count, ids)?;
                text(copy_label)?;
                text(empty_text)?;
                if let Some(ml) = more_label {
                    text(ml)?;
                }
                if let Some(mid) = more_id {
                    check_id(mid, ids)?;
                }
            }
            Control::Pagination {
                prev_id,
                next_id,
                page_size_id,
                page_size,
                page_sizes,
                ..
            } => {
                check_id(prev_id, ids)?;
                check_id(next_id, ids)?;
                if let Some(pid) = page_size_id {
                    check_id(pid, ids)?;
                }
                if let Some(ps) = page_size {
                    text(ps)?;
                }
                for c in page_sizes {
                    text(&c.value)?;
                    text(&c.label)?;
                }
            }
        }
    }
    Ok(())
}

fn validate_sections(
    sections: &[Section],
    count: &mut usize,
    ids: &mut BTreeSet<String>,
) -> crate::Result<()> {
    if sections.len() > 48 {
        return Err("Too many native sections".into());
    }
    for section in sections {
        text(&section.title)?;
        validate_controls(&section.controls, 0, count, ids)?;
    }
    Ok(())
}

pub fn validate(view: &View) -> crate::Result<()> {
    if view.categories.len() > 16 || view.title.len() > 120 {
        return Err("Oversized native add-on view".into());
    }
    let (mut count, mut cats) = (0, BTreeSet::new());
    if view.refresh_ms.is_some_and(|ms| !(250..=60_000).contains(&ms)) {
        return Err("Invalid native refresh interval".into());
    }
    if let Some(cat) = &view.select_category {
        crate::manifest::identifier(cat)?;
    }
    if let Some(notice) = &view.notice {
        text(notice)?;
    }
    if view.categories.iter().any(|category| {
        category.sections.iter().flat_map(|section| &section.controls)
            .any(|control| matches!(control, Control::PageFooter { .. }))
    }) {
        return Err("A native page footer requires a fullscreen subpage".into());
    }
    if let Some(sub) = &view.subpage {
        let mut footers = sub.sections.iter().flat_map(|section| &section.controls)
            .filter(|control| matches!(control, Control::PageFooter { .. }));
        if footers.next().is_some() && (!sub.fullscreen || footers.next().is_some()) {
            return Err("Only one footer is allowed on a fullscreen subpage".into());
        }
        text(&sub.title)?;
        text(&sub.subtitle)?;
        text(&sub.back_label)?;
        for crumb in &sub.breadcrumbs {
            text(&crumb.label)?;
            text(&crumb.value)?;
        }
        let mut sub_ids = BTreeSet::new();
        check_id(&sub.back_id, &mut sub_ids)?;
        validate_sections(&sub.sections, &mut count, &mut sub_ids)?;
    }
    for category in &view.categories {
        crate::manifest::identifier(&category.id)?;
        text(&category.label)?;
        text(&category.hint)?;
        text(&category.icon)?;
        if !cats.insert(&category.id) {
            return Err("Invalid native categories".into());
        }
        let mut ids = BTreeSet::new();
        validate_sections(&category.sections, &mut count, &mut ids)?;
    }
    Ok(())
}

fn validate_extensions(extensions: &[String]) -> Result<(), String> {
    if extensions.len() > 32 {
        return Err("Too many file extensions".into());
    }
    for extension in extensions {
        text(extension)?;
    }
    Ok(())
}
