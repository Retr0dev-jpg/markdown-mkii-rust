//! Preferences. They live in the archive, so a backup carries them along.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Every field has a default, so an older or a newer archive always opens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    #[ts(type = "'auto' | 'light' | 'dark'")]
    pub theme: String,
    #[ts(type = "'petrolio' | 'blu' | 'prugna' | 'corallo' | 'grafite'")]
    pub accent: String,
    #[ts(type = "'comoda' | 'compatta'")]
    pub density: String,
    #[ts(type = "'auto' | 'it' | 'en'")]
    pub lang: String,
    /// Menus, screens and lists move when they change.
    pub animations: bool,
    pub remember_window: bool,

    pub font_size: u32,
    pub line_numbers: bool,
    pub current_line: bool,
    pub wrap: bool,
    pub stacked: bool,
    pub minimap: bool,
    pub close_brackets: bool,
    pub spellcheck: bool,
    pub typewriter: bool,
    #[ts(type = "'blank' | 'starter' | 'zettel'")]
    pub template: String,

    pub live: bool,
    pub sync_scroll: bool,
    pub remote_images: bool,
    pub html_dark: bool,
    pub html_toc: bool,

    /// Minutes without activity before protected notes lock again.
    pub idle_minutes: u32,
    /// Shortcuts changed by the user, by command.
    pub shortcuts: BTreeMap<String, String>,
    #[ts(type = "'write' | 'split' | 'read'")]
    pub view: String,

    /// Looks for a new version when the app starts.
    pub auto_update: bool,
    /// `auto` follows the installed version: a beta looks for betas.
    #[ts(type = "'auto' | 'stable' | 'beta'")]
    pub update_channel: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "auto".into(),
            accent: "petrolio".into(),
            density: "comoda".into(),
            lang: "auto".into(),
            animations: true,
            remember_window: true,
            font_size: 14,
            line_numbers: true,
            current_line: true,
            wrap: true,
            stacked: false,
            minimap: false,
            close_brackets: true,
            spellcheck: true,
            typewriter: false,
            template: "starter".into(),
            live: true,
            sync_scroll: true,
            remote_images: false,
            html_dark: false,
            html_toc: true,
            idle_minutes: 5,
            shortcuts: BTreeMap::new(),
            view: "split".into(),
            auto_update: true,
            update_channel: "auto".into(),
        }
    }
}

impl Settings {
    /// Damaged preferences are not a reason to keep the notes closed.
    pub fn read(json: Option<&str>) -> Self {
        json.and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_unknown_fields_are_fine() {
        let s = Settings::read(Some("{\"theme\":\"dark\",\"future\":1}"));
        assert_eq!(s, Settings { theme: "dark".into(), ..Default::default() });
        assert_eq!(Settings::read(Some("non è json")), Settings::default());
    }
}
