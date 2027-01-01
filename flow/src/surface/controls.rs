//! One local preference set for the native Options page, field guide and commands.
//! The game owns the typed widget values. surface.cfg is still a complete portable
//! representation for upgrades from builds with only the field guide.
use super::*;
use crate::soundscape::NAMES;

const OWNER: &str = "flow";
const STYLE_LABELS: [&str; STYLES.len()] = ["Stock water", "Smooth", "Realistic", "Voxel"];
const QUALITY_LABELS: [&str; QUALITIES.len()] =
    ["Auto", "Low", "Balanced", "High", "Potato", "Cinematic"];
const EFFECT_LABELS: [&str; EFFECTS.len()] = [
    "Biome color",
    "Depth color",
    "Transparency",
    "Refraction",
    "Underwater light",
    "Caustics",
    "Sediment",
    "Mud",
    "Algae",
    "Storms",
    "Foam",
    "Ripples",
    "Spray",
    "Bubbles",
    "Mist",
    "Wet edges",
    "Water optics",
    "Camera droplets",
];
const SOUND_LABELS: [&str; NAMES.len()] = ["Falls", "Surf", "Creeks", "Spray", "Bubbles", "Rain"];

fn specs(mut visit: impl FnMut(&str, SettingSpec)) {
    let s = Settings::default();
    visit(
        "Water",
        SettingSpec::choice("style", "Style", STYLE_LABELS, usize::from(s.style)),
    );
    visit(
        "Water",
        SettingSpec::choice("quality", "Quality", QUALITY_LABELS, usize::from(s.quality)),
    );
    visit(
        "Water",
        SettingSpec::range(
            "target",
            "Auto target FPS",
            20.,
            240.,
            1.,
            f64::from(s.target),
        )
        .tooltip(
            "Auto follows this budget and the game frame limit. It never changes server physics.",
        ),
    );
    visit(
        "Water",
        SettingSpec::range("radius", "Detail radius", 0., f64::from(MAX_RADIUS), 1., 0.).tooltip(
            "Local water in blocks. Zero follows quality. The server controls simulation distance.",
        ),
    );
    visit(
        "Appearance",
        SettingSpec::range("drift","Drifting leaves and insects",0.,100.,1.,f64::from(s.drift))
            .tooltip("Local density near trees and sheltered banks. Zero hides debris and insects. Quality sets the maximum."),
    );
    for ((key, label), on) in EFFECTS.into_iter().zip(EFFECT_LABELS).zip(s.effects) {
        visit("Appearance", SettingSpec::toggle(key, label, on));
    }
    for ((name, label), gain) in NAMES.into_iter().zip(SOUND_LABELS).zip(s.volume) {
        visit(
            "Sound",
            SettingSpec::range(
                format!("level.{name}"),
                label,
                0.,
                100.,
                1.,
                f64::from(gain),
            ),
        );
    }
}

pub(super) fn register(r: &mut dyn Registrar) {
    specs(|category, spec| {
        let key = spec.key.clone();
        if r.register_setting(spec).is_ok() {
            let _ = r.categorize_setting(&key, category);
        }
    });
}

impl Settings {
    fn read_native(&mut self, key: &str, value: SettingValue) -> Option<()> {
        match (key, value) {
            ("style", SettingValue::Choice(i)) => self.set("style", STYLES.get(i)?),
            ("quality", SettingValue::Choice(i)) => self.set("quality", QUALITIES.get(i)?),
            (k, SettingValue::Toggle(enabled)) if EFFECTS.contains(&k) => {
                self.set(k, if enabled { "true" } else { "false" })
            }
            (k, SettingValue::Range(n))
                if n.is_finite()
                    && n.fract() == 0.
                    && (matches!(k, "target" | "radius" | "drift") || k.starts_with("level.")) =>
            {
                self.set(k, &n.to_string())
            }
            _ => None,
        }
    }

    /// Use the same on-disk encodings as SettingSpec. Only write values
    /// that changed, including transitions back to the native defaults.
    fn difference(self, old: Self, mut write: impl FnMut(&str, String)) {
        for (name, a, b) in [
            ("style", self.style, old.style),
            ("quality", self.quality, old.quality),
            ("target", self.target, old.target),
            ("radius", self.radius, old.radius),
            ("drift", self.drift, old.drift),
        ] {
            if a != b {
                write(name, a.to_string());
            }
        }
        for ((name, a), b) in EFFECTS.into_iter().zip(self.effects).zip(old.effects) {
            if a != b {
                write(name, a.to_string());
            }
        }
        for ((name, a), b) in NAMES.into_iter().zip(self.volume).zip(old.volume) {
            if a != b {
                write(&format!("level.{name}"), a.to_string());
            }
        }
    }
    pub(super) fn sync(self, h: &dyn ClientHost, old: Self) {
        self.difference(old, |key, raw| h.set_setting(OWNER, key, &raw));
    }
}

pub(super) fn load(h: &dyn ClientHost) -> Settings {
    let mut native = Settings::default();
    specs(|_, spec| {
        if let Some(raw) = h.setting(OWNER, &spec.key) {
            let _ = native.read_native(&spec.key, spec.read(Some(&raw)));
        }
    });
    let Some(local) = h
        .config_files()
        .read(&config_path())
        .ok()
        .and_then(|bytes| Settings::parse(&bytes))
    else {
        return native;
    };
    local.sync(h, native);
    local
}

pub(crate) fn changed(h: &dyn ClientHost, e: &SettingChangedEvent<'_>) {
    if e.mod_id != OWNER {
        return;
    }
    let key = e.key;
    let value = match key {
        "style" | "quality" => h
            .setting_choice(key)
            .map(|v| SettingValue::Choice(v as usize)),
        k if EFFECTS.contains(&k) => h.setting_bool(k).map(SettingValue::Toggle),
        k if matches!(k, "target" | "radius" | "drift") || k.starts_with("level.") => {
            h.setting_f64(k).map(SettingValue::Range)
        }
        _ => None,
    };
    let Some(value) = value else {
        return;
    };
    let Ok(mut client) = CLIENT.lock() else {
        return;
    };
    let mut s = settings(&mut client, h);
    if s.read_native(key, value).is_some() {
        // Horizon already stored the value and invalidated its typed cache.
        apply(&mut client, s);
        let _ = h.config_files().write(&config_path(), s.text().as_bytes());
    }
}

pub(super) fn share(client: &mut Client, h: &dyn ClientHost, save: bool) -> String {
    let path = ConfigPath::new("flow/appearance.cfg").expect("literal Flow path");
    if save {
        let appearance = settings(client, h).text();
        return match h.config_files().write(&path, appearance.as_bytes()) {
            Ok(()) => "Saved config/flow/appearance.cfg".into(),
            Err(_) => "Could not save the water preset".into(),
        };
    }
    let Ok(data) = h.config_files().read(&path) else {
        return "Place a preset in config/flow/appearance.cfg".into();
    };
    let Some(s) = Settings::preset(&data) else {
        return "Invalid water preset. No changes made.".into();
    };
    store_settings(client, h, s, "Applied local appearance and sound".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_settings_and_share_files_cover_the_same_local_controls() {
        let mut all = std::collections::BTreeMap::new();
        specs(|_, spec| {
            spec.check().unwrap();
            let mut s = Settings::default();
            s.read_native(&spec.key, spec.default_value()).unwrap();
            assert_eq!(s, Settings::default());
            assert!(all.insert(spec.key.clone(), spec).is_none());
        });
        let mut a = Settings::default();
        a.style = 3;
        a.quality = 5;
        a.radius = 9;
        a.target = 144;
        a.drift = 0;
        // Include opt-in controls such as droplets as well as the default-on effects.
        a.effects = a.effects.map(|enabled| !enabled);
        a.volume.fill(17);
        let mut b = Settings::default();
        let mut count = 0;
        a.difference(b, |k, v| {
            b.read_native(k, all[k].read(Some(&v))).unwrap();
            count += 1;
        });
        assert_eq!(count, all.len());
        assert_eq!(a, b);
        assert_eq!(Settings::preset(a.text().as_bytes()), Some(a));
        let mut reset = b;
        Settings::default().difference(b, |k, v| {
            reset.read_native(k, all[k].read(Some(&v))).unwrap();
        });
        assert_eq!(reset, Settings::default());
    }

    #[test]
    fn invalid_or_world_changing_presets_are_atomic() {
        for bad in [
            "",
            "# no controls",
            "style=smooth\nstyle=off",
            "quality=high\ndischarge=200",
            "level.fall=101",
            "level.other=55",
            "radius=17",
            "drift=101",
            "drift=-1",
            "target=18",
            "target=243",
            "foam=false\nmode=creative",
            "quality=auto\n/flow open",
        ] {
            assert!(Settings::preset(bad.as_bytes()).is_none(), "{bad}");
        }
        assert!(Settings::preset(&[0; 2049]).is_none());
        assert!(Settings::preset(b"style=smooth\nquality=auto").is_some());
        let mut prefs = Settings::default();
        for n in [-1., f64::INFINITY, f64::NAN, 0.5, 101.] {
            assert!(
                prefs
                    .read_native("level.surf", SettingValue::Range(n))
                    .is_none()
            );
        }
        assert_eq!(prefs, Settings::default());
    }
}
