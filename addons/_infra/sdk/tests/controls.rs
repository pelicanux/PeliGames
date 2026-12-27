//! `docs/controls.md` has every control and type, with the right fields and examples that work.
mod common;

use common::{entries, error, expected, fields, kinds, Entry};
use peligames_addon_kit::native_ui::*;
use serde::de::DeserializeOwned;
use serde_json::json;
use std::collections::BTreeSet;

const DOCUMENT: &str = include_str!("../../docs/controls.md");

fn check<T: DeserializeOwned>(name: &str, entry: &Entry) {
    let example = entry.example.as_ref().unwrap_or_else(|| panic!("{name} has no example"));
    if let Err(error) = serde_json::from_value::<T>(example.clone()) {
        panic!("The example of {name}: {error}");
    }
    let (required, optional) = fields::<T>(example);
    assert_eq!(entry.required, required, "Fields of {name}");
    assert_eq!(entry.optional, optional, "Optional fields of {name}");
}

fn check_values<T: DeserializeOwned>(name: &str, entry: &Entry) {
    assert_eq!(entry.values, expected(&error::<T>(json!("?"))), "Values of {name}");
}

#[test]
fn every_control_is_documented_with_its_fields_and_an_example_that_passes() {
    let entries = entries(DOCUMENT);
    for kind in kinds() {
        let entry = entries
            .get(kind.as_str())
            .unwrap_or_else(|| panic!("docs/controls.md does not have the control `{kind}`"));
        check::<Control>(&kind, entry);
        let example = entry.example.clone().unwrap();
        assert_eq!(example["kind"], kind.as_str());

        let mut view = View::default();
        let section = Section {
            controls: vec![serde_json::from_value(example).unwrap()],
            ..Default::default()
        };
        if kind == "page-footer" {
            view.subpage = Some(Subpage {
                back_id: "back".into(),
                fullscreen: true,
                sections: vec![section],
                ..Default::default()
            });
        } else {
            view.categories = vec![Category {
                id: "main".into(),
                label: String::new(),
                icon: String::new(),
                hint: String::new(),
                enabled: true,
                hide_header: false,
                sections: vec![section],
            }];
        }
        validate(&view).unwrap_or_else(|error| panic!("The example of {kind}: {error}"));
    }
}

#[test]
fn every_type_used_by_the_controls_is_documented() {
    let entries = entries(DOCUMENT);
    let mut checked = kinds();
    macro_rules! types {
        ($check:ident: $($name:ident),* $(,)?) => {
            $(
                let entry = entries.get(stringify!($name));
                $check::<$name>(
                    stringify!($name),
                    entry.unwrap_or_else(|| panic!("docs/controls.md lacks {}", stringify!($name))),
                );
                checked.insert(stringify!($name).into());
            )*
        };
    }
    types!(check: View, Category, Section, Subpage, Choice, RadioChoice, ChoiceFile, ActionTile,
        CalloutItem, StatusItem, DisclosureCard, MediaCard, ReorderItem, Comparison,
        ComparisonMetric, PreviewFrame, PreviewLine, PreviewStyle, PaletteChoice);
    types!(check_values: StatusTone, SwitchStyle, RangeUnit, RangePreview);

    // A type added to the controls must enter the lists above, and nothing else is documented.
    for line in include_str!("../src/native_ui/controls.rs").lines() {
        let Some(name) = ["pub struct ", "pub enum "].iter().find_map(|word| line.strip_prefix(word))
        else {
            continue;
        };
        let name = name.split(' ').next().unwrap();
        assert!(name == "Control" || checked.contains(name), "{name} is not checked here");
    }
    let documented: BTreeSet<String> = entries.keys().map(|name| (*name).into()).collect();
    assert_eq!(documented, checked);
}

#[test]
fn the_links_inside_the_page_lead_somewhere() {
    let headings: BTreeSet<String> = DOCUMENT
        .lines()
        .filter(|line| line.starts_with('#'))
        .map(|line| {
            let title = line.trim_start_matches('#').trim().to_lowercase();
            title.replace(' ', "-").replace('`', "")
        })
        .collect();
    for link in DOCUMENT.split("](#").skip(1) {
        let target = link.split(')').next().unwrap();
        assert!(headings.contains(target), "#{target}");
    }
}
