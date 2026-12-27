//! Validates a screen and, when something is wrong, says where.
use peligames_addon_kit::{
    native_ui::{validate, Category, Control, Section, Subpage, View},
    Result,
};
use serde_json::Value;

pub fn view(answer: Value) -> Result<()> {
    let view: View = match serde_json::from_value(answer.clone()) {
        Ok(view) => view,
        Err(error) => {
            return Err(unreadable(&answer, "").unwrap_or_else(|| format!("invalid view: {error}")))
        }
    };
    validate(&view).map_err(|error| match refused(&view, &error) {
        Some(place) => format!("{place}: {error}"),
        None => error,
    })
}

/// The innermost control that the launcher cannot read.
fn unreadable(value: &Value, path: &str) -> Option<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .enumerate()
            .find_map(|(index, item)| unreadable(item, &format!("{path}[{index}]"))),
        Value::Object(fields) => fields
            .iter()
            .find_map(|(name, field)| {
                let separator = if path.is_empty() { "" } else { "." };
                unreadable(field, &format!("{path}{separator}{name}"))
            })
            .or_else(|| {
                fields.get("kind")?;
                let error = serde_json::from_value::<Control>(value.clone()).err()?;
                Some(format!("{}: {error}", name(value, path)))
            }),
        _ => None,
    }
}

/// Adds one control at a time until the view is refused for the same reason.
fn refused(view: &View, reason: &str) -> Option<String> {
    let same = |view: &View| validate(view).is_err_and(|error| error == reason);
    let empty = |category: &Category| Category {
        sections: Vec::new(),
        ..category.clone()
    };
    let mut partial = View {
        categories: view.categories.iter().map(empty).collect(),
        subpage: view.subpage.as_ref().map(|subpage| Subpage {
            sections: Vec::new(),
            ..subpage.clone()
        }),
        ..view.clone()
    };
    if same(&partial) {
        return None;
    }
    if let Some(subpage) = &view.subpage {
        let place = fill(&subpage.sections, "subpage", |section| {
            let sections = &mut partial.subpage.as_mut()?.sections;
            sections.pop();
            sections.push(section);
            Some(same(&partial))
        });
        if place.is_some() {
            return place;
        }
        partial.subpage = None;
    }
    for (index, category) in view.categories.iter().enumerate() {
        let place = fill(
            &category.sections,
            &format!("categories[{index}]"),
            |section| {
                let sections = &mut partial.categories[index].sections;
                sections.pop();
                sections.push(section);
                Some(same(&partial))
            },
        );
        if place.is_some() {
            return place;
        }
        partial.categories[index].sections.clear();
    }
    None
}

/// Joins the controls of all sections in one, because identifiers are unique across them.
fn fill(
    sections: &[Section],
    owner: &str,
    mut refuses: impl FnMut(Section) -> Option<bool>,
) -> Option<String> {
    let mut joined = Section::default();
    for (s, section) in sections.iter().enumerate() {
        joined.title.clone_from(&section.title);
        if refuses(joined.clone())? {
            return Some(format!("{owner}.sections[{s}]"));
        }
        for (c, control) in section.controls.iter().enumerate() {
            joined.controls.push(control.clone());
            if refuses(joined.clone())? {
                let control = serde_json::to_value(control).ok()?;
                return Some(name(
                    &control,
                    &format!("{owner}.sections[{s}].controls[{c}]"),
                ));
            }
        }
    }
    None
}

fn name(control: &Value, path: &str) -> String {
    let kind = control["kind"].as_str().unwrap_or("control without a kind");
    match control["id"].as_str() {
        Some(id) => format!("{path} ({kind} \"{id}\")"),
        None => format!("{path} ({kind})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn check(controls: Value) -> String {
        view(json!({
            "title": "Test",
            "notice": null,
            "categories": [{
                "id": "main", "label": "", "icon": "", "hint": "", "enabled": true,
                "sections": [
                    {"title": "", "controls": [{"kind": "text", "label": "", "text": "First"}]},
                    {"title": "", "controls": controls},
                ],
            }],
        }))
        .unwrap_err()
    }
    fn switch(id: &str) -> Value {
        json!({"kind": "switch", "id": id, "label": "", "hint": "", "enabled": true, "checked": true, "on": "", "off": ""})
    }

    #[test]
    fn an_unreadable_control_is_named_even_inside_another() {
        let mut broken = switch("on");
        broken["colour"] = json!("red");
        let row = json!({"kind": "row", "label": "", "text": "", "controls": [broken]});
        let error = check(json!([row]));
        assert!(
            error.starts_with(
                "categories[0].sections[1].controls[0].controls[0] (switch \"on\"): unknown field `colour`"
            ),
            "{error}"
        );
        let error = check(json!([{"kind": "swich"}]));
        assert!(
            error.contains("controls[0] (swich): unknown variant `swich`"),
            "{error}"
        );
    }

    #[test]
    fn a_refused_control_is_named_with_the_reason() {
        let error = check(json!([switch("on"), switch("on")]));
        assert_eq!(
            error,
            "categories[0].sections[1].controls[1] (switch \"on\"): Invalid or duplicate control id: \"on\""
        );
        let link = json!({"kind": "link", "label": "Site", "url": "http://example.com"});
        assert_eq!(
            check(json!([link])),
            "categories[0].sections[1].controls[0] (link): Invalid project link"
        );
    }
}
