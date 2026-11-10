use crate::input::Bindings;
use serde::{Deserialize, Serialize};
pub use sml2_runtime::persistence::atomic_write;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const SETTINGS_VERSION: u32 = 3;

mod filter;
pub use filter::Filter;
mod view;
pub use sml2_runtime::render::HudStyle;
pub use view::{CameraZoom, Widescreen, view_size};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct VanillaInstall {
    pub revision: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Zoom {
    #[default]
    Auto,
    Integer(u8),
}

/// One achievement this install has unlocked. `id` is the native achievement
/// id (the same number the public set uses); `unlocked_at` is Unix seconds and
/// stays `0` for entries written before timestamps were recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnlockedAchievement {
    pub id: u32,
    #[serde(default)]
    pub unlocked_at: u64,
}

/// Device-local achievement progress. The runtime evaluates game events; this
/// file only records what has already unlocked so a restart restores it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Achievements {
    /// Show the gold banner when a challenge unlocks.
    pub toasts: bool,
    /// Unlock history in first-unlock order. Nothing leaves this device.
    pub unlocked: Vec<UnlockedAchievement>,
}

impl Default for Achievements {
    fn default() -> Self {
        Self {
            toasts: true,
            unlocked: Vec::new(),
        }
    }
}

impl Achievements {
    /// Record a first unlock. Returns `false` when the id was already there.
    pub fn record(&mut self, id: u32, unlocked_at: u64) -> bool {
        if self.unlocked.iter().any(|entry| entry.id == id) {
            return false;
        }
        self.unlocked.push(UnlockedAchievement { id, unlocked_at });
        true
    }

    pub fn is_unlocked(&self, id: u32) -> bool {
        self.unlocked.iter().any(|entry| entry.id == id)
    }

    /// Saved ids, including ones this build no longer knows.
    pub fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.unlocked.iter().map(|entry| entry.id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    /// Window size in logical UI points; game scaling uses physical pixels.
    pub window_size: [f32; 2],
    pub fullscreen: bool,
    pub zoom: Zoom,
    /// Restrict output scaling to whole physical pixels per game pixel.
    pub integer_scaling: bool,
    pub filter: Filter,
    /// Where levels draw the status bar.
    pub hud_style: HudStyle,
    pub volume: f32,
    #[serde(default = "full_volume")]
    pub music_volume: f32,
    #[serde(default = "full_volume")]
    pub effects_volume: f32,
    pub muted: bool,
    pub dead_zone: f32,
    pub preferred_controller: Option<String>,
    pub bindings: Bindings,
    pub dx_installation: Option<sml2_dx::cache::CacheKey>,
    /// Present covered screens with the installed DX graphics and colors.
    pub dx_mode: bool,
    /// Who DX Mode draws; native physics are the same for both.
    pub character: sml2_core::character::Character,
    /// Widen the game view (Mods). Changes object spawning while enlarged.
    pub widescreen: Widescreen,
    pub camera_zoom: CameraZoom,
    /// Draw levels between the last two ticks on fast displays (Mods).
    pub motion_smoothing: bool,
    /// Play levels the port has rebuilt into one map where the original
    /// stitched sections together (Mods). Off restores the ROM layouts.
    pub expanded_levels: bool,
    /// Draw the top toolbar. F10 toggles this while it is hidden.
    #[serde(default = "toolbar_shown")]
    pub show_toolbar: bool,
    #[serde(default)]
    pub vanilla: Option<VanillaInstall>,
    /// Check for a new official release at most once a day.
    #[serde(default = "updates_enabled")]
    pub check_for_updates: bool,
    /// Unix seconds of the last automatic or manual update check.
    #[serde(default)]
    pub last_update_check: Option<u64>,
    /// The release tag the player chose to skip.
    #[serde(default)]
    pub skipped_version: Option<String>,
    /// Local achievement progress and banner preference.
    #[serde(default)]
    pub achievements: Achievements,
}

fn toolbar_shown() -> bool {
    true
}

fn updates_enabled() -> bool {
    true
}

fn full_volume() -> f32 {
    1.0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            window_size: [800.0, 720.0],
            fullscreen: false,
            zoom: Zoom::Auto,
            integer_scaling: true,
            filter: Filter::Gray,
            hud_style: HudStyle::Classic,
            volume: 0.7,
            music_volume: 1.0,
            effects_volume: 1.0,
            muted: false,
            dead_zone: 0.3,
            preferred_controller: None,
            bindings: Bindings::default(),
            dx_installation: None,
            dx_mode: false,
            character: Default::default(),
            widescreen: Widescreen::Off,
            camera_zoom: CameraZoom::Native,
            motion_smoothing: false,
            expanded_levels: true,
            show_toolbar: true,
            vanilla: None,
            check_for_updates: true,
            last_update_check: None,
            skipped_version: None,
            achievements: Achievements::default(),
        }
    }
}

/// Output levels in `0.0..=1.0`. Music and effects weight the APU channels the
/// driver gives each this frame; the master level scales the finished mix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volume {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
}

impl From<f32> for Volume {
    fn from(master: f32) -> Self {
        Self {
            master,
            music: 1.0,
            effects: 1.0,
        }
    }
}

impl Settings {
    pub fn view(&self) -> (usize, usize) {
        self.view_for_window(self.window_size.map(|size| size as u32))
    }

    /// Resolve the game view against the live drawable area, in physical pixels.
    /// Fixed aspect ratios do not depend on the window dimensions.
    pub fn view_for_window(&self, window: [u32; 2]) -> (usize, usize) {
        view::view_size(self.widescreen, self.camera_zoom, window)
    }

    /// The levels the game mixes audio at; silent while muted.
    pub fn audio_volume(&self) -> Volume {
        Volume {
            master: if self.muted { 0.0 } else { self.volume },
            music: self.music_volume,
            effects: self.effects_volume,
        }
    }

    pub fn validate(&mut self) -> Result<(), String> {
        if self.version != SETTINGS_VERSION {
            return Err(format!("Settings version {} is unsupported", self.version));
        }
        if matches!(self.filter, Filter::Sgb(index) if index >= 32) {
            return Err("SGB preset must be in 1-A through 4-H".into());
        }
        for (value, minimum) in self.window_size.iter_mut().zip([480.0, 400.0]) {
            if !value.is_finite() {
                return Err("Invalid window size".into());
            }
            *value = value.clamp(minimum, 7680.0);
        }
        if let Zoom::Integer(scale) = &mut self.zoom {
            *scale = (*scale).clamp(1, 8);
        }
        let levels = [self.volume, self.music_volume, self.effects_volume];
        if !levels.iter().all(|v| v.is_finite()) || !self.dead_zone.is_finite() {
            return Err("Invalid audio or controller setting".into());
        }
        for level in [
            &mut self.volume,
            &mut self.music_volume,
            &mut self.effects_volume,
        ] {
            *level = level.clamp(0.0, 1.0);
        }
        self.dead_zone = self.dead_zone.clamp(0.1, 0.8);
        self.bindings.validate()?;
        // A hand-edited file must not double-count an achievement. Keep the
        // first (earliest) entry for each id.
        let mut seen = std::collections::BTreeSet::new();
        self.achievements
            .unlocked
            .retain(|entry| seen.insert(entry.id));
        Ok(())
    }

    /// Invalid settings are reported to the UI, never silently overwritten.
    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut value: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let version = value.get("version");
        if value.is_object()
            && (version.is_none()
                || version.and_then(serde_json::Value::as_u64) == Some(1)
                || version.and_then(serde_json::Value::as_u64) == Some(2))
        {
            value["version"] = SETTINGS_VERSION.into();
            if value.get("filter").and_then(serde_json::Value::as_str) == Some("Sgb") {
                value["filter"] = serde_json::json!({"Sgb": 0});
            }
        }
        // Files written before an action existed gain its default binding.
        if let Some(rows) = value
            .get_mut("bindings")
            .and_then(serde_json::Value::as_array_mut)
        {
            let defaults = Bindings::default().0;
            while rows.len() < defaults.len() {
                let used: Vec<_> = rows
                    .iter()
                    .flat_map(|r| r.as_array().cloned())
                    .flatten()
                    .collect();
                let mut row = Vec::new();
                for button in &defaults[rows.len()] {
                    let button = serde_json::to_value(button).map_err(|e| e.to_string())?;
                    if !used.contains(&button) {
                        row.push(button);
                    }
                }
                rows.push(row.into());
            }
        }
        let mut settings: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        settings.validate()?;
        Ok(settings)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut settings = self.clone();
        settings.validate()?;
        let bytes = serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?;
        atomic_write(path, &bytes).map_err(|e| e.to_string())
    }
}

pub struct AppPaths {
    pub settings: PathBuf,
    pub save: PathBuf,
}

/// The one data folder RecompLauncher gives a game it starts
/// (`RECOMPLAUNCHER_DATA`). When set, settings, saves and caches all live
/// under it instead of the usual per-user folders.
pub fn launcher_data() -> Option<PathBuf> {
    std::env::var_os("RECOMPLAUNCHER_DATA")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

impl AppPaths {
    pub fn discover() -> Result<Self, String> {
        if let Some(data) = launcher_data() {
            return Ok(Self {
                settings: data.join("settings.json"),
                save: data.join("saves/default.sav"),
            });
        }
        let dirs = directories::ProjectDirs::from("", "", "sml2-rs")
            .ok_or("Cannot find the user configuration directory")?;
        Ok(Self {
            settings: dirs.config_dir().join("settings.json"),
            save: dirs.data_local_dir().join("saves/default.sav"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widescreen_modes_round_trip_without_changing_existing_settings() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        for widescreen in [
            Widescreen::Off,
            Widescreen::Wide16x9,
            Widescreen::Wide21x9,
            Widescreen::WindowSize,
        ] {
            let settings = Settings {
                widescreen,
                camera_zoom: CameraZoom::Zoom150,
                window_size: [1280.0, 1024.0],
                ..Default::default()
            };
            settings.save(&path).unwrap();
            assert_eq!(Settings::load(&path).unwrap(), settings);
        }
    }

    #[test]
    fn settings_round_trip_and_reject_future_versions_without_replacing_them() {
        let path = std::env::temp_dir().join(format!("sml2_settings_{}.json", std::process::id()));
        let mut settings = Settings {
            zoom: Zoom::Integer(3),
            integer_scaling: false,
            filter: Filter::Sgb(0),
            hud_style: HudStyle::Modern,
            ..Default::default()
        };
        settings.bindings.0[4] = vec![crate::input::Button::key("K")];
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), settings);
        let future = br#"{"version":999,"filter":"Sgb"}"#;
        fs::write(&path, future).unwrap();
        assert!(Settings::load(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), future);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn nine_action_bindings_gain_an_unbound_toolbar_action() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value["bindings"].as_array_mut().unwrap().truncate(9);
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        let settings = Settings::load(&path).unwrap();
        assert!(settings.bindings.0[crate::input::Action::ToggleToolbar as usize].is_empty());
    }

    #[test]
    fn eight_action_bindings_gain_spin_without_duplicating_buttons() {
        let path =
            std::env::temp_dir().join(format!("sml2_settings_spin_{}.json", std::process::id()));
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        let rows = value["bindings"].as_array_mut().unwrap();
        rows.truncate(8);
        rows[5] = serde_json::json!([{"Key": "X"}, {"Pad": "RightTrigger"}]);
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        let settings = Settings::load(&path).unwrap();
        use crate::input::{Action, Button, PadButton};
        assert_eq!(
            settings.bindings.0[Action::Spin as usize],
            [Button::key("C"), Button::Pad(PadButton::LeftTrigger)]
        );
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn version_one_sgb_migrates_without_losing_other_settings() {
        let path =
            std::env::temp_dir().join(format!("sml2_settings_v1_{}.json", std::process::id()));
        let original = Settings {
            filter: Filter::Sgb(0),
            zoom: Zoom::Integer(4),
            volume: 0.25,
            muted: true,
            preferred_controller: Some("controller".into()),
            ..Default::default()
        };
        let mut value = serde_json::to_value(&original).unwrap();
        value["version"] = 1.into();
        value["filter"] = "Sgb".into();
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), original);
        value.as_object_mut().unwrap().remove("version");
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(
            Settings::load(&path).unwrap(),
            original,
            "versionless SGB settings also migrate"
        );
        fs::write(&path, br#"{"filter":"Gray"}"#).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
        original.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), original);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn settings_saved_before_expanded_levels_load_with_them_on() {
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value.as_object_mut().unwrap().remove("expanded_levels");
        let settings: Settings = serde_json::from_value(value).unwrap();
        assert!(settings.expanded_levels);
        let off = Settings {
            expanded_levels: false,
            ..Default::default()
        };
        let restored: Settings =
            serde_json::from_slice(&serde_json::to_vec(&off).unwrap()).unwrap();
        assert_eq!(restored, off);
    }

    #[test]
    fn version_two_settings_restore_optional_dx_selection() {
        let mut settings = Settings::default();
        let mut value = serde_json::to_value(&settings).unwrap();
        for field in [
            "dx_installation",
            "dx_mode",
            "character",
            "widescreen",
            "camera_zoom",
            "motion_smoothing",
            "hud_style",
        ] {
            value.as_object_mut().unwrap().remove(field);
        }
        assert_eq!(serde_json::from_value::<Settings>(value).unwrap(), settings);
        settings.dx_installation = Some(sml2_dx::cache::CacheKey::new("1".repeat(64)));
        settings.dx_mode = true;
        settings.character = sml2_core::character::Character::Luigi;
        let restored: Settings =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(restored, settings);
    }

    #[test]
    fn version_two_without_show_toolbar_loads_as_version_three_with_the_bar() {
        let path = std::env::temp_dir().join(format!(
            "sml2_settings_v2_toolbar_{}.json",
            std::process::id()
        ));
        fs::write(&path, br#"{"version":2}"#).unwrap();
        let settings = Settings::load(&path).unwrap();
        assert_eq!(settings.version, 3);
        assert!(settings.show_toolbar);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn the_hud_style_saved_as_corner_loads_as_modern() {
        let settings: Settings = serde_json::from_str(r#"{"hud_style":"Corner"}"#).unwrap();
        assert_eq!(settings.hud_style, HudStyle::Modern);
    }

    #[test]
    fn update_checks_default_on_and_round_trip() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        let settings = Settings::default();
        assert!(settings.check_for_updates);
        assert_eq!(settings.last_update_check, None);
        assert_eq!(settings.skipped_version, None);
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), settings);

        let mut old: serde_json::Value = serde_json::to_value(Settings::default()).unwrap();
        for field in ["check_for_updates", "last_update_check", "skipped_version"] {
            old.as_object_mut().unwrap().remove(field);
        }
        let loaded: Settings = serde_json::from_value(old).unwrap();
        assert!(loaded.check_for_updates);

        let skipped = Settings {
            check_for_updates: false,
            last_update_check: Some(1_700_000_000),
            skipped_version: Some("v0.2.2".into()),
            ..Default::default()
        };
        skipped.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), skipped);
    }

    #[test]
    fn rejects_invalid_sgb_presets() {
        let mut settings = Settings {
            filter: Filter::Sgb(32),
            ..Default::default()
        };
        assert!(settings.validate().is_err());
    }

    #[test]
    fn achievement_progress_round_trips_and_deduplicates_on_load() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        let mut settings = Settings::default();
        assert!(settings.achievements.toasts);
        assert!(settings.achievements.record(20_117, 1_700_000_000));
        assert!(!settings.achievements.record(20_117, 1_700_000_001));
        assert!(settings.achievements.is_unlocked(20_117));
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), settings);

        // A hand-edited file that repeats an id counts it once.
        let mut duplicate: serde_json::Value = serde_json::to_value(&settings).unwrap();
        duplicate["achievements"]["unlocked"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"id": 20_117, "unlocked_at": 1_800_000_000}));
        fs::write(&path, serde_json::to_vec(&duplicate).unwrap()).unwrap();
        let loaded = Settings::load(&path).unwrap();
        assert_eq!(loaded.achievements.unlocked.len(), 1);
        assert_eq!(loaded.achievements.unlocked[0].unlocked_at, 1_700_000_000);
    }

    #[test]
    fn settings_saved_before_achievements_load_with_banners_and_no_history() {
        let mut value = serde_json::to_value(Settings::default()).unwrap();
        value.as_object_mut().unwrap().remove("achievements");
        let settings: Settings = serde_json::from_value(value).unwrap();
        assert!(settings.achievements.toasts);
        assert!(settings.achievements.unlocked.is_empty());
        assert_eq!(settings.achievements.ids().count(), 0);
        assert_eq!(settings.version, SETTINGS_VERSION);
    }

    #[test]
    fn a_version_three_file_without_vanilla_still_loads() {
        let path =
            std::env::temp_dir().join(format!("sml2_vanilla_settings_{}.json", std::process::id()));
        let settings = Settings::default();
        settings.save(&path).unwrap();
        let mut value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        value.as_object_mut().unwrap().remove("vanilla");
        value.as_object_mut().unwrap().remove("integer_scaling");
        std::fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
        let loaded = Settings::load(&path).unwrap();
        assert!(loaded.vanilla.is_none());
        assert!(loaded.integer_scaling);
        assert_eq!(loaded.version, 3);
        std::fs::remove_file(path).unwrap();
    }
}
