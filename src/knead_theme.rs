//! Knead's themes, and the values a small sketch of each needs. Knead
//! answers with the themes in its directory and with every value a theme
//! works out to, light or dark. The drawings are only approximations.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{json, Value};

pub const NONE_ID: &str = "";

#[derive(Debug, Clone, PartialEq)]
pub struct Sketch {
    pub caption: String,
    pub wallpaper: String,
    pub backdrop: [u8; 4],
    pub panel: [u8; 4],
    pub text: [u8; 4],
    pub active_border: [u8; 4],
    pub inactive_border: [u8; 4],
    pub raise: [u8; 4],
    pub raise2: [u8; 4],
    pub on_accent: [u8; 4],
    pub line: [u8; 4],
    pub shadow: [u8; 4],
    pub rounding: f32,
    pub panel_radius: f32,
    pub bar_radius: f32,
    pub card_radius: f32,
    pub gaps_in: f32,
    pub gaps_out: f32,
    pub border_size: f32,
    pub shadow_enabled: bool,
    pub bar_position: String,
    pub bar_height: f32,
    pub bar_width: f32,
    pub font: String,
    pub font_size: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeInfo {
    pub id: String,
    pub name: String,
    pub error: Option<String>,
    pub chosen: bool,
    pub sketches: Vec<Sketch>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    pub themes: Vec<ThemeInfo>,
    pub chosen: Option<String>,
    pub error: Option<String>,
}

/// Ask Knead for its themes and the values to sketch each one.
pub fn load() -> Listing {
    let reply = match crate::desktop::ask(&json!({ "request": "themes" })) {
        Ok(reply) => reply,
        Err(error) => {
            return Listing {
                themes: Vec::new(),
                chosen: None,
                error: Some(error),
            };
        }
    };
    let dir = crate::desktop::knead_dir().join("themes");
    build(
        &reply,
        |name, tone| {
            let request = match tone {
                Some(tone) => json!({
                    "request": "theme_values",
                    "theme": name,
                    "tone": tone,
                }),
                None => json!({ "request": "theme_values", "theme": name }),
            };
            crate::desktop::ask(&request)
        },
        |name| theme_sides_in(&dir, name),
        |name| theme_is_compatible(&dir, name),
    )
}

fn build(
    reply: &Value,
    mut values: impl FnMut(&str, Option<&str>) -> Result<Value, String>,
    sides: impl Fn(&str) -> (bool, bool),
    compatible: impl Fn(&str) -> bool,
) -> Listing {
    let Some(themes) = reply.get("themes").and_then(Value::as_array) else {
        return Listing {
            themes: Vec::new(),
            chosen: None,
            error: Some("Knead did not list its themes".into()),
        };
    };
    let chosen = reply
        .get("chosen")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let mut cards = Vec::new();

    let mut none_sketches = Vec::new();
    let mut none_error = None;
    match values(NONE_ID, None) {
        Ok(data) => match sketch_from_values(&data, caption(&data, None)) {
            Ok(sketch) => none_sketches.push(sketch),
            Err(error) => none_error = Some(error),
        },
        Err(error) => none_error = Some(error),
    }
    cards.push(ThemeInfo {
        id: NONE_ID.into(),
        name: "None".into(),
        error: none_error,
        chosen: chosen.is_empty(),
        sketches: none_sketches,
    });

    for entry in themes {
        let Some(name) = entry.get("name").and_then(Value::as_str) else {
            continue;
        };
        if !compatible(name) {
            continue;
        }
        let wrong = entry
            .get("wrong")
            .and_then(Value::as_str)
            .map(str::to_string);
        let mut error = wrong;
        let mut sketches = Vec::new();
        if error.is_none() {
            let (light, dark) = sides(name);
            let tones: Vec<Option<&str>> = match (light, dark) {
                (true, true) => vec![Some("light"), Some("dark")],
                (true, false) => vec![Some("light")],
                (false, true) => vec![Some("dark")],
                (false, false) => vec![None],
            };
            for tone in tones {
                match values(name, tone) {
                    Ok(data) => match sketch_from_values(&data, caption(&data, tone)) {
                        Ok(sketch) => sketches.push(sketch),
                        Err(why) => {
                            sketches.clear();
                            error = Some(why);
                            break;
                        }
                    },
                    Err(why) => {
                        sketches.clear();
                        error = Some(why);
                        break;
                    }
                }
            }
        }
        cards.push(ThemeInfo {
            id: name.into(),
            name: name.into(),
            error,
            chosen: chosen == name,
            sketches,
        });
    }

    Listing {
        themes: cards,
        chosen: Some(chosen),
        error: None,
    }
}

fn caption(data: &Value, tone: Option<&str>) -> String {
    let side = tone.map(str::to_string).or_else(|| {
        data.get("tone")
            .and_then(Value::as_str)
            .map(str::to_lowercase)
    });
    match side.as_deref() {
        Some("light") => "Light".into(),
        Some("dark") => "Dark".into(),
        _ => {
            if data.get("day").and_then(Value::as_bool) == Some(true) {
                "Light".into()
            } else {
                "Dark".into()
            }
        }
    }
}

fn sketch_from_values(data: &Value, caption: String) -> Result<Sketch, String> {
    if !data.is_object() {
        return Err("Knead gave no theme values".into());
    }
    let panel = colour(data, "panel_colour", [30, 30, 46, 255]);
    let text = colour(data, "text_colour", [205, 214, 244, 255]);
    let active_border = colour(data, "active_border", [137, 180, 250, 255]);
    let bar_position = match text_value(data, "bar_position") {
        "top" | "bottom" | "left" | "right" => text_value(data, "bar_position").to_string(),
        _ => "top".into(),
    };
    Ok(Sketch {
        caption,
        wallpaper: string(data, "wallpaper"),
        backdrop: colour(data, "backdrop", [0, 0, 0, 128]),
        panel,
        text,
        active_border,
        inactive_border: colour(data, "inactive_border", [69, 71, 90, 255]),
        raise: colour(data, "raise", [49, 50, 68, 255]),
        raise2: colour(data, "raise2", [69, 71, 90, 255]),
        on_accent: colour(data, "on_accent", [255, 255, 255, 255]),
        line: colour(data, "line_rest", [137, 180, 250, 80]),
        shadow: colour(data, "shadow_colour", [24, 24, 24, 220]),
        rounding: number(data, "rounding", 10.0),
        panel_radius: number(data, "radius_panel", 20.0),
        bar_radius: number(data, "radius_bar", 3.0),
        card_radius: number(data, "radius_card", 14.0),
        gaps_in: number(data, "gaps_in", 5.0),
        gaps_out: number(data, "gaps_out", 10.0),
        border_size: number(data, "border_size", 2.0),
        shadow_enabled: data
            .get("shadow_enabled")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        bar_position,
        bar_height: number(data, "bar_height", 40.0),
        bar_width: number(data, "bar_width", 56.0),
        font: {
            let font = string_value(data, "font");
            if font.is_empty() {
                "sans-serif".into()
            } else {
                font.to_string()
            }
        },
        font_size: number(data, "text_body", 13.5),
    })
}

fn string(data: &Value, key: &str) -> String {
    data.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn string_value<'a>(data: &'a Value, key: &str) -> &'a str {
    data.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn text_value<'a>(data: &'a Value, key: &str) -> &'a str {
    data.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn number(data: &Value, key: &str, fallback: f32) -> f32 {
    data.get(key)
        .and_then(Value::as_f64)
        .map(|value| value as f32)
        .unwrap_or(fallback)
}

fn colour(data: &Value, key: &str, fallback: [u8; 4]) -> [u8; 4] {
    data.get(key)
        .and_then(Value::as_str)
        .and_then(parse_colour)
        .unwrap_or(fallback)
}

fn parse_colour(text: &str) -> Option<[u8; 4]> {
    let hex = text.trim().strip_prefix("rgba(")?.strip_suffix(')')?;
    if hex.len() != 8 {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    let [r, g, b, a] = value.to_be_bytes();
    Some([r, g, b, a])
}

/// Whether a theme, including anything it extends, defines a light and a
/// dark side. A file that cannot be read or parsed simply has neither; the
/// theme's own error is what Knead tells separately.
pub fn theme_sides_in(dir: &Path, name: &str) -> (bool, bool) {
    let mut seen = HashSet::new();
    sides_of(dir, name, &mut seen)
}

fn sides_of(dir: &Path, name: &str, seen: &mut HashSet<String>) -> (bool, bool) {
    if name.is_empty() || !seen.insert(name.to_string()) {
        return (false, false);
    }
    let path = dir.join(format!("{name}.json"));
    let Ok(text) = std::fs::read_to_string(path) else {
        return (false, false);
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return (false, false);
    };
    let mut light = value.get("light").is_some_and(Value::is_object);
    let mut dark = value.get("dark").is_some_and(Value::is_object);
    match value.get("extends") {
        Some(Value::String(parent)) => {
            let (l, d) = sides_of(dir, parent, seen);
            light |= l;
            dark |= d;
        }
        Some(Value::Array(parents)) => {
            for parent in parents {
                if let Some(parent) = parent.as_str() {
                    let (l, d) = sides_of(dir, parent, seen);
                    light |= l;
                    dark |= d;
                }
            }
        }
        _ => {}
    }
    (light, dark)
}

/// Roots that only pre-Knead (bread-theme) theme files have. Knead settings
/// use flat names such as `panel_colour`, with `extends`, `parts`, `sounds`,
/// `glyphs`, `light` and `dark` as its own containers.
const PRE_KNEAD_ROOTS: &[&str] = &[
    "compositor",
    "id",
    "launcher",
    "modules",
    "name",
    "notifications",
    "osd",
    "surfaces",
    "tokens",
];

/// Whether a named Knead theme is a Knead theme rather than a pre-Knead one.
/// Old themes are TOML or carry the old schema; a broken Knead JSON theme is
/// still a Knead theme, and its mistake is shown in place of its sketch.
pub fn theme_is_compatible(dir: &Path, name: &str) -> bool {
    let mut seen = HashSet::new();
    compatible_in(dir, name, &mut seen)
}

fn compatible_in(dir: &Path, name: &str, seen: &mut HashSet<String>) -> bool {
    if name.is_empty() || !seen.insert(name.to_string()) {
        return true;
    }
    let Ok(text) = std::fs::read_to_string(dir.join(format!("{name}.json"))) else {
        return true;
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return !legacy_toml(&text);
    };
    let Some(object) = value.as_object() else {
        return true;
    };
    if object
        .keys()
        .any(|key| PRE_KNEAD_ROOTS.contains(&key.as_str()))
    {
        return false;
    }
    match object.get("extends") {
        Some(Value::String(parent)) => compatible_in(dir, parent, seen),
        Some(Value::Array(parents)) => parents
            .iter()
            .filter_map(Value::as_str)
            .all(|parent| compatible_in(dir, parent, seen)),
        _ => true,
    }
}

fn legacy_toml(text: &str) -> bool {
    let Ok(value) = text.parse::<toml::Value>() else {
        return false;
    };
    let Some(table) = value.as_table() else {
        return false;
    };
    table
        .keys()
        .any(|key| PRE_KNEAD_ROOTS.contains(&key.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(_name: &str, tone: Option<&str>) -> Result<Value, String> {
        let light = tone != Some("dark");
        Ok(json!({
            "wallpaper": "/pictures/dawn.png",
            "panel_colour": if light { "rgba(efe8dcff)" } else { "rgba(1e1e2eff)" },
            "text_colour": if light { "rgba(111111ff)" } else { "rgba(cdd6f4ff)" },
            "active_border": if light { "rgba(225118ff)" } else { "rgba(89b4faff)" },
            "inactive_border": "rgba(45475aff)",
            "raise": if light { "rgba(f5f0e8ff)" } else { "rgba(313244ff)" },
            "raise2": if light { "rgba(ffffffff)" } else { "rgba(45475aff)" },
            "backdrop": "rgba(00000080)",
            "on_accent": "rgba(ffffffff)",
            "line_rest": "rgba(89b4fa46)",
            "shadow_colour": "rgba(181818dc)",
            "rounding": 12.0,
            "radius_panel": 18.0,
            "radius_bar": 4.0,
            "radius_card": 14.0,
            "gaps_in": 6.0,
            "gaps_out": 11.0,
            "border_size": 2.0,
            "shadow_enabled": true,
            "bar_position": "left",
            "bar_height": 40.0,
            "bar_width": 52.0,
            "font": "Inter",
            "text_body": 13.5,
            "tone": if light { "light" } else { "dark" },
            "day": light,
        }))
    }

    fn sides(name: &str) -> (bool, bool) {
        match name {
            "day-and-night" => (true, true),
            "midnight" => (false, true),
            "noon" => (true, false),
            _ => (false, false),
        }
    }

    #[test]
    fn reads_the_values_a_sketch_draws_from() {
        let data = values("day-and-night", Some("dark")).unwrap();
        let sketch = sketch_from_values(&data, "Dark".into()).unwrap();
        assert_eq!(sketch.caption, "Dark");
        assert_eq!(sketch.wallpaper, "/pictures/dawn.png");
        assert_eq!(sketch.panel, [0x1e, 0x1e, 0x2e, 0xff]);
        assert_eq!(sketch.text, [0xcd, 0xd6, 0xf4, 0xff]);
        assert_eq!(sketch.active_border, [0x89, 0xb4, 0xfa, 0xff]);
        assert_eq!(sketch.inactive_border, [0x45, 0x47, 0x5a, 0xff]);
        assert_eq!(sketch.raise, [0x31, 0x32, 0x44, 0xff]);
        assert_eq!(sketch.raise2, [0x45, 0x47, 0x5a, 0xff]);
        assert_eq!(sketch.backdrop, [0, 0, 0, 0x80]);
        assert_eq!(sketch.shadow, [0x18, 0x18, 0x18, 0xdc]);
        assert_eq!(sketch.rounding, 12.0);
        assert_eq!(sketch.panel_radius, 18.0);
        assert_eq!(sketch.bar_radius, 4.0);
        assert_eq!(sketch.card_radius, 14.0);
        assert_eq!(sketch.gaps_in, 6.0);
        assert_eq!(sketch.gaps_out, 11.0);
        assert_eq!(sketch.border_size, 2.0);
        assert!(sketch.shadow_enabled);
        assert_eq!(sketch.bar_position, "left");
        assert_eq!(sketch.bar_width, 52.0);
        assert_eq!(sketch.font, "Inter");
        assert_eq!(sketch.font_size, 13.5);
    }

    #[test]
    fn every_theme_is_listed_with_sides_none_and_mistakes() {
        let reply = json!({
            "themes": [
                { "name": "day-and-night", "wrong": null },
                { "name": "midnight", "wrong": null },
                { "name": "broken", "wrong": "theme broken: panel_colour must look like rgba(88c0d0ff)" },
            ],
            "chosen": "midnight",
        });
        let mut asked = Vec::new();
        let listing = build(
            &reply,
            |name, tone| {
                asked.push((name.to_string(), tone.map(str::to_string)));
                values(name, tone)
            },
            sides,
            |_| true,
        );
        assert_eq!(listing.error, None);
        assert_eq!(listing.chosen.as_deref(), Some("midnight"));
        assert_eq!(listing.themes.len(), 4);
        assert_eq!(listing.themes[0].id, NONE_ID);
        assert_eq!(listing.themes[0].name, "None");
        assert_eq!(listing.themes[0].sketches.len(), 1);
        assert!(!listing.themes[0].chosen);
        let both = &listing.themes[1];
        assert_eq!(both.id, "day-and-night");
        assert_eq!(both.sketches.len(), 2);
        assert_eq!(both.sketches[0].caption, "Light");
        assert_eq!(both.sketches[1].caption, "Dark");
        assert_ne!(both.sketches[0].panel, both.sketches[1].panel);
        let midnight = &listing.themes[2];
        assert!(midnight.chosen);
        assert_eq!(midnight.sketches.len(), 1);
        assert_eq!(midnight.sketches[0].caption, "Dark");
        let broken = &listing.themes[3];
        assert!(broken.error.is_some());
        assert!(broken.error.as_deref().unwrap().contains("panel_colour"));
        assert!(broken.sketches.is_empty());
        assert_eq!(
            asked,
            vec![
                ("".to_string(), None),
                ("day-and-night".to_string(), Some("light".to_string())),
                ("day-and-night".to_string(), Some("dark".to_string())),
                ("midnight".to_string(), Some("dark".to_string())),
            ]
        );
    }

    #[test]
    fn a_mistake_in_the_values_goes_in_place_of_the_sketch() {
        let reply = json!({
            "themes": [{ "name": "odd", "wrong": null }],
            "chosen": "",
        });
        let listing = build(
            &reply,
            |name, tone| {
                if name == "odd" && tone == Some("dark") {
                    Err("theme odd: dark is not readable".into())
                } else {
                    values(name, tone)
                }
            },
            |_| (true, true),
            |_| true,
        );
        let card = listing
            .themes
            .iter()
            .find(|theme| theme.id == "odd")
            .unwrap();
        assert_eq!(
            card.error.as_deref(),
            Some("theme odd: dark is not readable")
        );
        assert!(card.sketches.is_empty());
        assert!(listing.themes[0].chosen);
    }

    #[test]
    fn a_failed_listing_is_told_as_an_error() {
        let listing = build(
            &json!({ "nope": true }),
            |_, _| Err("unused".into()),
            |_| (false, false),
            |_| true,
        );
        assert_eq!(
            listing.error.as_deref(),
            Some("Knead did not list its themes")
        );
        assert!(listing.themes.is_empty());
        assert_eq!(listing.chosen, None);
    }

    #[test]
    fn sides_are_found_from_a_theme_and_what_it_extends() {
        let dir = std::env::temp_dir().join(format!("bset-208-sides-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("base.json"),
            r##"{"light":{"panel_colour":"rgba(ffffffff)"},"dark":{"panel_colour":"rgba(000000ff)"}}"##,
        )
        .unwrap();
        std::fs::write(
            dir.join("child.json"),
            r##"{"extends":"base","light":{"text_colour":"rgba(111111ff)"}}"##,
        )
        .unwrap();
        std::fs::write(dir.join("only-dark.json"), r##"{"dark":{}}"##).unwrap();
        std::fs::write(dir.join("broken.json"), r##"{"extends":["nope",3]}"##).unwrap();
        assert_eq!(theme_sides_in(&dir, "base"), (true, true));
        assert_eq!(theme_sides_in(&dir, "child"), (true, true));
        assert_eq!(theme_sides_in(&dir, "only-dark"), (false, true));
        assert_eq!(theme_sides_in(&dir, "broken"), (false, false));
        assert_eq!(theme_sides_in(&dir, ""), (false, false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pre_knead_themes_are_left_out_and_knead_mistakes_are_kept() {
        let dir = std::env::temp_dir().join(format!("bset-208-compat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("current.json"),
            r#"{"panel_colour":"rgba(1e1e2eff)","light":{"panel_colour":"rgba(efe8dcff)"},"dark":{"panel_colour":"rgba(1e1e2eff)"}}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("old-toml.json"),
            "[tokens]\npanel_colour = \"#1e1e2e\"\n[id]\nname = \"old\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("old-schema.json"),
            r#"{"id":"old","name":"Old","tokens":{"radius_card":14}}"#,
        )
        .unwrap();
        std::fs::write(dir.join("child-of-old.json"), r#"{"extends":"old-schema"}"#).unwrap();
        std::fs::write(dir.join("mistake.json"), "{\"panel_colour\": }").unwrap();
        std::fs::write(dir.join("empty.json"), "").unwrap();
        std::fs::write(
            dir.join("bom.json"),
            "\u{feff}{\"panel_colour\":\"rgba(1e1e2eff)\"}",
        )
        .unwrap();
        std::fs::write(
            dir.join("spaced.json"),
            "  \n{\"panel_colour\":\"rgba(1e1e2eff)\"}\n",
        )
        .unwrap();
        std::fs::write(dir.join("cut.json"), "{\"panel_colour\":").unwrap();
        assert!(theme_is_compatible(&dir, "current"));
        assert!(theme_is_compatible(&dir, "mistake"));
        assert!(theme_is_compatible(&dir, "empty"));
        assert!(theme_is_compatible(&dir, "bom"));
        assert!(theme_is_compatible(&dir, "spaced"));
        assert!(theme_is_compatible(&dir, "cut"));
        assert!(!theme_is_compatible(&dir, "old-toml"));
        assert!(!theme_is_compatible(&dir, "old-schema"));
        assert!(!theme_is_compatible(&dir, "child-of-old"));
        let reply = json!({
            "themes": [
                { "name": "current", "wrong": null },
                { "name": "old-toml", "wrong": "themes/old-toml.json: expected value" },
                { "name": "old-schema", "wrong": "themes/old-schema.json: unknown id" },
                { "name": "child-of-old", "wrong": null },
                { "name": "mistake", "wrong": "themes/mistake.json: expected value" },
                { "name": "empty", "wrong": "themes/empty.json: expected value" },
                { "name": "bom", "wrong": "themes/bom.json: expected value" },
                { "name": "spaced", "wrong": "themes/spaced.json: bad colour" },
                { "name": "cut", "wrong": "themes/cut.json: EOF" },
            ],
            "chosen": "current",
        });
        let mut asked = Vec::new();
        let listing = build(
            &reply,
            |name, tone| {
                asked.push(name.to_string());
                values(name, tone)
            },
            |name| theme_sides_in(&dir, name),
            |name| theme_is_compatible(&dir, name),
        );
        let ids: Vec<&str> = listing.themes.iter().map(|card| card.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["", "current", "mistake", "empty", "bom", "spaced", "cut"]
        );
        assert_eq!(asked, vec!["", "current", "current"]);
        assert!(!listing.themes[0].chosen);
        assert!(listing.themes[1].chosen);
        assert_eq!(listing.themes[1].sketches.len(), 2);
        for card in &listing.themes[2..] {
            assert!(
                card.error.is_some(),
                "{} should keep its mistake",
                card.name
            );
            assert!(card.sketches.is_empty());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
