//! Styles from the sponsor pack: a built-in style to start from and a shape laid over it.
//! Only named choices and bounded numbers, so a style can never carry CSS of its own.

use crate::document::Ledger;
use crate::text::{plain, valid_id};
use crate::themes::{Palette, clean_palette};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const STYLES_KEY: &str = "styles";
pub const MAX_STYLES: usize = 50;
pub const STYLE_NAME_MAX: usize = 40;

/// The built-in styles a sponsor style can start from.
pub const BASES: [&str; 3] = ["terminal", "finance", "trading"];
pub const FONTS: [&str; 6] = ["mono", "sans", "humanist", "geometric", "serif", "rounded"];
pub const DENSITIES: [&str; 3] = ["compact", "regular", "roomy"];
pub const HEADING_CASES: [&str; 2] = ["upper", "normal"];
pub const MODES: [&str; 2] = ["light", "dark"];

/// What a style changes; anything left out keeps the base style's own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Text size in pixels; everything sized in rem follows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u8>,
    /// Corner rounding as a percent of the base style's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corners: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<String>,
    /// Border width in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading_case: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading_weight: Option<u16>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    pub id: String,
    pub name: String,
    pub base: String,
    pub shape: Shape,
    /// Worn always in this mode, for a style whose colours suit only one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// The style's own colours, read like a colour theme's; a chosen theme still wins.
    #[serde(default, skip_serializing_if = "Palette::is_empty")]
    pub light: Palette,
    #[serde(default, skip_serializing_if = "Palette::is_empty")]
    pub dark: Palette,
}

fn one_of(raw: Option<&Value>, list: &[&str]) -> Option<String> {
    let value = raw?.as_str()?.trim();
    list.contains(&value).then(|| value.to_string())
}

fn within(raw: Option<&Value>, low: u64, high: u64) -> Option<u64> {
    raw?.as_u64().filter(|n| (low..=high).contains(n))
}

/// Every value outside its list or range is dropped rather than refused.
pub fn clean_shape(raw: Option<&Value>) -> Shape {
    let Some(obj) = raw.and_then(Value::as_object) else {
        return Shape::default();
    };
    Shape {
        font: one_of(obj.get("font"), &FONTS),
        size: within(obj.get("size"), 11, 18).map(|n| n as u8),
        corners: within(obj.get("corners"), 0, 300).map(|n| n as u16),
        density: one_of(obj.get("density"), &DENSITIES),
        lines: within(obj.get("lines"), 1, 2).map(|n| n as u8),
        heading_case: one_of(obj.get("headingCase"), &HEADING_CASES),
        heading_weight: within(obj.get("headingWeight"), 300, 800)
            .filter(|n| n % 100 == 0)
            .map(|n| n as u16),
    }
}

/// One style, or nothing when it has no name. A missing or unknown base is Terminal.
pub fn clean_style(raw: &Value, make_id: impl FnOnce() -> String) -> Option<Style> {
    let obj = raw.as_object()?;
    let name = plain(
        obj.get("name").and_then(Value::as_str).unwrap_or(""),
        STYLE_NAME_MAX,
    );
    if name.is_empty() {
        return None;
    }
    let id = valid_id(obj.get("id").and_then(Value::as_str).unwrap_or(""));
    Some(Style {
        id: if id.is_empty() { make_id() } else { id },
        name,
        base: one_of(obj.get("base"), &BASES).unwrap_or_else(|| BASES[0].to_string()),
        shape: clean_shape(obj.get("shape")),
        mode: one_of(obj.get("mode"), &MODES),
        light: clean_palette(obj.get("light")),
        dark: clean_palette(obj.get("dark")),
    })
}

/// Every stored style that reads, once per id, in the order stored.
pub fn clean_styles(raw: Option<&Value>) -> Vec<Style> {
    let mut out: Vec<Style> = Vec::new();
    for item in raw.and_then(Value::as_array).into_iter().flatten() {
        if out.len() >= MAX_STYLES {
            break;
        }
        if let Some(style) = clean_style(item, String::new)
            && !style.id.is_empty()
            && !out.iter().any(|s| s.id == style.id)
        {
            out.push(style);
        }
    }
    out
}

impl Ledger {
    pub fn styles(&self) -> Vec<Style> {
        clean_styles(self.unknown.get(STYLES_KEY))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn a_shape_keeps_known_choices_and_numbers_in_range() {
        let shape = clean_shape(Some(&json!({
            "font": "serif", "size": 15, "corners": 250, "density": "roomy",
            "lines": 2, "headingCase": "upper", "headingWeight": 700
        })));
        assert_eq!(shape.font.as_deref(), Some("serif"));
        assert_eq!(shape.size, Some(15));
        assert_eq!(shape.corners, Some(250));
        assert_eq!(shape.density.as_deref(), Some("roomy"));
        assert_eq!(shape.lines, Some(2));
        assert_eq!(shape.heading_case.as_deref(), Some("upper"));
        assert_eq!(shape.heading_weight, Some(700));
    }

    #[test]
    fn anything_that_could_reach_css_as_written_is_dropped() {
        let shape = clean_shape(Some(&json!({
            "font": "Comic Sans; } body { display: none", "size": 40, "corners": -5,
            "density": "url(x)", "lines": 9, "headingCase": "UPPER", "headingWeight": 650
        })));
        assert_eq!(shape, Shape::default());
        assert_eq!(clean_shape(Some(&json!("nonsense"))), Shape::default());
    }

    #[test]
    fn a_style_needs_a_name_and_falls_back_to_terminal() {
        assert!(clean_style(&json!({ "name": " " }), || ID.into()).is_none());
        let style =
            clean_style(&json!({ "name": "Ledger", "base": "neon" }), || ID.into()).unwrap();
        assert_eq!((style.id.as_str(), style.base.as_str()), (ID, "terminal"));
        let style =
            clean_style(&json!({ "name": "Ledger", "base": "finance" }), String::new).unwrap();
        assert_eq!(style.base, "finance");
    }

    #[test]
    fn stored_styles_are_read_once_each_and_never_refused() {
        let mut ledger = Ledger::default();
        assert!(ledger.styles().is_empty());
        ledger.unknown.insert(
            STYLES_KEY.into(),
            json!([{ "id": ID, "name": "One" }, { "id": ID, "name": "Again" }, { "name": "No id" }, 7]),
        );
        let styles = ledger.styles();
        assert_eq!(styles.len(), 1);
        assert_eq!(styles[0].name, "One");
    }

    #[test]
    fn a_style_carries_its_own_colours_and_mode() {
        let style = clean_style(
            &json!({ "name": "Study", "mode": "dark", "dark": { "ground": "#141B2D", "accent": "red" },
                     "light": "nonsense" }),
            || ID.into(),
        )
        .unwrap();
        assert_eq!(style.mode.as_deref(), Some("dark"));
        assert_eq!(style.dark.len(), 1);
        assert_eq!(style.dark["ground"], "#141b2d");
        assert!(style.light.is_empty());
        let plain = clean_style(&json!({ "name": "P", "mode": "dusk" }), || ID.into()).unwrap();
        assert_eq!(plain.mode, None);
        assert!(!serde_json::to_string(&plain).unwrap().contains("light"));
    }

    #[test]
    fn a_shape_writes_only_what_it_sets() {
        let shape = Shape {
            corners: Some(0),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_value(&shape).unwrap(),
            json!({ "corners": 0 })
        );
    }
}
