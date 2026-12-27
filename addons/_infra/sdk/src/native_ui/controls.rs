//! Generic declarative control primitives rendered by the PeliGames GPUI add-on host.
use super::{Choice, StatusItem, SwitchStyle};
use serde::{Deserialize, Serialize};

/// Sortable element. `action` receives, as its value, `source:target` when a
/// setting row or pill is dropped on another. An `Item` is more precise: it sends
/// `source:target:before` or `source:target:after` when dropped, and `source:up`
/// or `source:down` for Alt+arrow. `value` identifies the element (no `:`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReorderItem {
    pub action: String,
    pub group: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComparisonMetric {
    pub label: String,
    pub group: String,
    pub description: String,
    pub unit: String,
    pub values: [Option<f64>; 2],
    pub summary: bool,
    pub difference: String,
    pub tone: StatusTone,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub title: String,
    pub mode: Box<Control>,
    pub hint: String,
    pub notice: String,
    pub actions: Vec<Control>,
    pub pickers: [Vec<Control>; 2],
    pub labels: [String; 2],
    pub recordings: [String; 2],
    pub metrics: Vec<ComparisonMetric>,
    pub samples: [Vec<f64>; 2],
    pub detailed: bool,
    pub export: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewLine {
    pub label: String,
    pub value: String,
    pub color: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewFrame {
    pub position: String,
    pub horizontal: bool,
    pub font_scale: f32,
    pub background_color: u32,
    pub background_opacity: f32,
    pub opacity: f32,
    pub radius: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub lines: Vec<PreviewLine>,
    pub graph_color: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaletteChoice {
    pub name: String,
    pub colors: Vec<u32>,
    pub selected: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewStyle {
    pub value: String,
    pub label: String,
    pub description: String,
    pub selected: bool,
    pub frame: PreviewFrame,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionTile {
    pub id: String,
    pub label: String,
    pub icon: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub highlight: bool,
    #[serde(default)]
    pub extensions: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalloutItem {
    #[serde(default)]
    pub icon: String,
    pub title: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaCard {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub meta: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub badge: Option<String>,
    #[serde(default)]
    pub loading: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadioChoice {
    pub value: String,
    pub label: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceFile {
    pub id: String,
    pub extensions: Vec<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisclosureCard {
    pub title: String,
    pub metadata: String,
    pub detail: String,
    #[serde(default)]
    pub description: String,
    pub action_id: String,
    pub action_icon: String,
    pub action_label: String,
    pub action_enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Control {
    Inventory {
        label: String,
        hint: String,
        items: Vec<StatusItem>,
    },
    Row {
        label: String,
        text: String,
        controls: Vec<Control>,
    },
    Dialog {
        title: String,
        icon: String,
        close_id: String,
        close_label: String,
        #[serde(default)]
        wide: bool,
        controls: Vec<Control>,
        #[serde(default)]
        footer: Vec<Control>,
    },
    IconHeading {
        icon: String,
        title: String,
        #[serde(default)]
        subtitle: String,
        #[serde(default)]
        actions: Vec<Control>,
    },
    AccentNote { icon: String, text: String },
    StatusStrip {
        badge: String,
        detail: String,
        success: bool,
        actions: Vec<Control>,
    },
    Heading {
        text: String,
    },
    SettingsHeading {
        title: String,
        hint: String,
        #[serde(default)]
        badge: String,
        #[serde(default)]
        accent: bool,
    },
    PageFooter {
        actions: Vec<Control>,
    },
    FormCard {
        heading: Box<Control>,
        badge: String,
        body: Vec<Control>,
    },
    CheckRow {
        id: String,
        label: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        metadata: Vec<Choice>,
        detail: String,
        description: String,
        checked: bool,
        enabled: bool,
    },
    FileRow {
        id: String,
        #[serde(default)]
        selected: bool,
        title: String,
        metadata: Vec<Choice>,
        description: String,
        actions: Vec<Control>,
    },
    DisclosureGrid {
        id: String,
        label: String,
        cards: Vec<DisclosureCard>,
    },
    StatusCard {
        icon: String,
        #[serde(default)]
        tone: StatusTone,
        title: String,
        subtitle: String,
        #[serde(default)]
        body: Vec<Control>,
        #[serde(default)]
        actions: Vec<Control>,
    },
    Inline {
        controls: Vec<Control>,
    },
    Split {
        left: Vec<Control>,
        right: Vec<Control>,
        #[serde(default = "default_weight")]
        left_percent: u8,
    },
    Link {
        label: String,
        url: String,
    },
    Text {
        label: String,
        text: String,
    },
    FolderButton { label: String, path: std::path::PathBuf },
    Path {
        label: String,
        path: std::path::PathBuf,
    },
    Select {
        id: String,
        label: String,
        value: String,
        choices: Vec<Choice>,
        enabled: bool,
    },
    Switch {
        #[serde(default)]
        appearance: SwitchStyle,
        id: String,
        label: String,
        hint: String,
        enabled: bool,
        checked: bool,
        on: String,
        off: String,
    },
    Shortcut {
        id: String,
        label: String,
        value: String,
        enabled: bool,
    },
    LabeledButton {
        id: String,
        label: String,
        icon: String,
        enabled: bool,
        #[serde(default)]
        danger: bool,
        #[serde(default)]
        quiet: bool,
        #[serde(default)]
        stretch: bool,
        #[serde(default)]
        confirmation: Option<String>,
    },
    Button {
        id: String,
        label: String,
        enabled: bool,
        danger: bool,
        confirmation: Option<String>,
    },
    Host {
        id: String,
        label: String,
        enabled: bool,
    },
    Input {
        id: String,
        label: String,
        placeholder: String,
        value: String,
        submit_label: String,
        enabled: bool,
    },
    Check {
        id: String,
        label: String,
        hint: String,
        checked: bool,
        enabled: bool,
    },
    Comparison(Comparison),
    BarSeries {
        label: String,
        samples: Vec<f64>,
        maximum: f64,
    },
    Progress {
        label: String,
        detail: String,
        current: u64,
        total: u64,
    },
    FilePicker {
        id: String,
        label: String,
        hint: String,
        extensions: Vec<String>,
        directory: bool,
        enabled: bool,
    },
    SettingRow {
        label: String,
        hint: String,
        #[serde(default)]
        reorder: Option<ReorderItem>,
        #[serde(default)]
        marker: Option<u32>,
        #[serde(default)]
        icon: String,
        controls: Vec<Control>,
    },
    PositionPreview {
        id: String,
        hint: String,
        positions: Vec<Choice>,
        frame: PreviewFrame,
        #[serde(default)]
        actions: Vec<Control>,
        #[serde(default)]
        footer: Vec<Control>,
        #[serde(default)]
        status: String,
    },
    PaletteChoices {
        id: String,
        choices: Vec<PaletteChoice>,
    },
    PreviewGrid {
        id: String,
        styles: Vec<PreviewStyle>,
    },
    TogglePill {
        id: String,
        label: String,
        selected: bool,
        #[serde(default)]
        reorder: Option<ReorderItem>,
    },
    Range {
        id: String,
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        unit: RangeUnit,
        #[serde(default)]
        preview: Option<RangePreview>,
    },
    NumberField {
        id: String,
        value: f64,
        min: f64,
        max: f64,
        step: f64,
    },
    OptionalNumberField {
        id: String,
        value: Option<u32>,
        min: u32,
        max: u32,
        /// How much each arrow of the field changes the value.
        #[serde(default = "default_step", skip_serializing_if = "is_default_step")]
        step: u32,
        placeholder: String,
    },
    PlainField {
        id: String,
        value: String,
        placeholder: String,
    },
    ColorField {
        id: String,
        value: String,
        enabled: bool,
    },
    KeyBinding {
        id: String,
        label: String,
        value: String,
        default: String,
        enabled: bool,
    },
    Segmented {
        id: String,
        value: String,
        choices: Vec<Choice>,
    },
    SegmentedOptions {
        id: String,
        value: String,
        choices: Vec<RadioChoice>,
        enabled: bool,
    },
    PillTabs {
        id: String,
        value: String,
        choices: Vec<Choice>,
        enabled: bool,
    },
    TileGrid {
        #[serde(default)]
        stack: bool,
        tiles: Vec<ActionTile>,
    },
    EmptyState {
        title: String,
        #[serde(default)]
        subtitle: String,
        #[serde(default)]
        actions: Vec<ActionTile>,
    },
    Callout {
        #[serde(default)]
        icon: String,
        title: String,
        #[serde(default)]
        subtitle: String,
        #[serde(default)]
        items: Vec<CalloutItem>,
        #[serde(default)]
        actions: Vec<Control>,
    },
    Info {
        id: String,
        text: String,
    },
    IconButton {
        id: String,
        icon: String,
        #[serde(default)]
        label: String,
        enabled: bool,
        #[serde(default)]
        danger: bool,
        #[serde(default)]
        confirmation: Option<String>,
    },
    ToolButton {
        id: String,
        icon: String,
        label: String,
        #[serde(default)]
        active: bool,
        enabled: bool,
    },
    ExpandableItem {
        id: String,
        header: Box<Control>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        body: Option<Vec<Control>>,
    },
    Item {
        #[serde(default)]
        badge: Option<String>,
        #[serde(default)]
        leading: Vec<Control>,
        title: String,
        #[serde(default)]
        subtitle: String,
        #[serde(default)]
        accent: Option<bool>,
        #[serde(default)]
        actions: Vec<Control>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reorder: Option<ReorderItem>,
    },
    Toolbar {
        #[serde(default)]
        text: String,
        controls: Vec<Control>,
    },
    ScrollList {
        id: String,
        max_height: u16,
        items: Vec<Control>,
    },
    MediaGrid {
        items: Vec<MediaCard>,
    },
    MediaHero {
        title: String,
        #[serde(default)]
        subtitle: String,
        #[serde(default)]
        hint: String,
        #[serde(default)]
        image_url: Option<String>,
        #[serde(default)]
        actions: Vec<Control>,
    },
    ChoiceCards {
        id: String, value: String, choices: Vec<RadioChoice>, enabled: bool,
        #[serde(default)]
        icons: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pickers: Vec<ChoiceFile>,
    },
    RadioGroup {
        id: String,
        label: String,
        value: String,
        choices: Vec<RadioChoice>,
        enabled: bool,
    },
    /// Follows the end of `text` while the view refreshes, unless the reader scrolled
    /// up. `text` holds at most `LOG_TEXT_BYTES`: a longer log sends its end.
    LogViewer {
        text: String,
        copy_label: String,
        #[serde(default)]
        more_id: Option<String>,
        #[serde(default)]
        more_label: Option<String>,
        #[serde(default)]
        empty_text: String,
        /// Extra buttons beside the copy button.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        actions: Vec<Control>,
    },
    Pagination {
        page: u32,
        total_pages: u32,
        prev_id: String,
        next_id: String,
        #[serde(default)]
        page_size_id: Option<String>,
        #[serde(default)]
        page_size: Option<String>,
        #[serde(default)]
        page_sizes: Vec<Choice>,
        enabled: bool,
    },
}

fn default_step() -> u32 {
    1
}

fn is_default_step(step: &u32) -> bool {
    *step == default_step()
}

fn default_weight() -> u8 {
    55
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RangeUnit { Number, Pixels, Percent }

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RangePreview { Font, BackgroundOpacity, Corners }

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StatusTone {
    #[default]
    Accent,
    Success,
    Danger,
    Muted,
}
