use paneset_win_ui::settings::{
    AppSettings, DragModifier, HotkeyCombo, HotkeySlot, ThemePreference,
};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct SettingsFile(PathBuf);
impl SettingsFile {
    fn new(raw: serde_json::Value) -> Self {
        Self::from_bytes(&serde_json::to_vec(&raw).unwrap())
    }
    fn from_bytes(raw: &[u8]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let base = std::env::temp_dir().join(format!(
            "paneset-bindings-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&base).unwrap();
        let p = base.join("settings.json");
        fs::write(&p, raw).unwrap();
        Self(p)
    }
    fn load(&self) -> AppSettings {
        AppSettings::load_or_default(&self.0).0
    }
}

impl Drop for SettingsFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let _ = fs::remove_file(self.0.with_file_name("settings.json.v1.bak"));
        let _ = fs::remove_file(self.0.with_file_name("settings.json.invalid.bak"));
        let _ = fs::remove_dir(self.0.parent().unwrap());
    }
}

const WPF: &str = concat!(
    "\u{feff}",
    r#"/* 配置 */ {
    "version": 1,
    "note": "https://a/\"/* // ,} ,] */\\",
    "extra": [1, "/*", 2, /* ] */ ],
    "theme": "Dark",
    "dragModifiers": 6, // 拖动
    "shortcuts": {
        "SelectScreen": {"modifiers": 3, /* " */ "key": 50, },
        "ArrangeScreen": null, // 禁用
    }, /* 尾注 */
} // end"#
);

#[test]
fn commented_wpf_preferences_keep_selection_and_drag_bindings() {
    let file = SettingsFile::from_bytes(WPF.as_bytes());
    let settings = file.load();
    assert!(!settings.hotkeys.mru2.enabled);
    assert_eq!(settings.hotkeys.screen_select.display_label(), "Ctrl+Alt+2");
    assert!(!settings.hotkeys.screen_all.enabled);
    assert_eq!(settings.drag_modifier, DragModifier::CtrlShift);
    assert_eq!(settings.theme, ThemePreference::Dark);
    assert_eq!(fs::read(&file.0).unwrap(), WPF.as_bytes());
}

#[test]
fn wpf_bom_encodings_preserve_the_original_bytes() {
    let text = WPF.replace('\n', "\r");
    for raw in [
        text.encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
        text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        text.chars()
            .flat_map(|c| (c as u32).to_le_bytes())
            .collect(),
        text.chars()
            .flat_map(|c| (c as u32).to_be_bytes())
            .collect(),
    ] {
        let file = SettingsFile::from_bytes(&raw);
        let settings = file.load();
        assert_eq!(settings.hotkeys.screen_select.display_label(), "Ctrl+Alt+2");
        assert!(!settings.hotkeys.mru2.enabled);
        settings.save_atomic(&file.0).unwrap();
        assert_eq!(
            fs::read(file.0.with_file_name("settings.json.v1.bak")).unwrap(),
            raw
        );
        assert_eq!(file.load(), settings);
    }
}

#[test]
fn missing_settings_keep_first_run_defaults() {
    let file = SettingsFile::new(json!({}));
    fs::remove_file(&file.0).unwrap();
    let (settings, warning) = AppSettings::load_or_default(&file.0);
    assert!(warning.is_none());
    assert_eq!(settings, AppSettings::default());
    settings.save_atomic(&file.0).unwrap();
    assert_eq!(file.load(), settings);
}

#[test]
fn saving_preserves_original_wpf_bytes_and_refuses_a_different_backup() {
    let file = SettingsFile::from_bytes(WPF.as_bytes());
    let backup = file.0.with_file_name("settings.json.v1.bak");
    let settings = file.load();
    settings.save_atomic(&file.0).unwrap();
    assert_eq!(fs::read(&backup).unwrap(), WPF.as_bytes());
    assert_eq!(file.load(), settings);
    fs::write(&file.0, WPF).unwrap();
    settings.save_atomic(&file.0).unwrap();
    let changed = WPF.replace("Dark", "Light");
    fs::write(&file.0, &changed).unwrap();
    assert!(settings.save_atomic(&file.0).is_err());
    assert_eq!(fs::read(&file.0).unwrap(), changed.as_bytes());
    assert_eq!(fs::read(backup).unwrap(), WPF.as_bytes());
}

#[test]
fn commented_backup_recovers_only_a_missing_nonconflicting_selection() {
    let mut native = serde_json::to_value(AppSettings::default()).unwrap();
    native["hotkeys"]
        .as_object_mut()
        .unwrap()
        .remove("screen_select");
    for enabled in [false, true] {
        native["hotkeys"]["mru2"]["enabled"] = json!(enabled);
        let file = SettingsFile::new(native.clone());
        fs::write(file.0.with_file_name("settings.json.v1.bak"), WPF).unwrap();
        let (mut settings, warning) = AppSettings::load_or_default(&file.0);
        assert_eq!(settings.hotkeys.mru2.enabled, enabled);
        assert_eq!(settings.hotkeys.screen_select.enabled, !enabled);
        assert_eq!(
            settings.hotkeys.screen_select.combo,
            HotkeyCombo::ctrl_alt(50)
        );
        assert_eq!(warning.is_some(), enabled);
        assert!(settings.hotkeys.screen_all.enabled);
        settings.hotkeys.screen_select.enabled = false;
        settings.save_atomic(&file.0).unwrap();
        assert_eq!(file.load(), settings);
    }
}

#[test]
fn invalid_files_do_not_activate_default_layout_actions() {
    for raw in [
        &b"{broken"[..],
        b"{} /*/",
        b"{\"version\":1/*gap*/2}",
        b"{\"version\":1,\"shortcuts\":{,}}",
        b"{\"x\":[1,,]}",
        b"{\"hotkeys\":null}",
        b"{\"version\":1,\"dragModifiers\":0}",
        b"[]",
        b"// \xff\n{}",
        b"\xff\xfe{\0}\0\0",
        b"{\"version\":1,\"theme\":false,\"shortcuts\":{}}",
    ] {
        let file = SettingsFile::from_bytes(raw);
        let (settings, warning) = AppSettings::load_or_default(&file.0);
        assert!(warning.is_some(), "{raw:?}");
        assert!(!settings.hotkeys.mru2.enabled, "{raw:?}");
        assert!(!settings.hotkeys.screen_all.enabled);
        assert!(!settings.hotkeys.undo.enabled);
        assert!(!settings.drag_enabled);
    }
}

#[test]
fn invalid_original_is_preserved_on_save() {
    for raw in [
        "{} /* unfinished",
        r#"{"hotkeys":null}"#,
        r#"{"version":1,"dragModifiers":0}"#,
    ] {
        let file = SettingsFile::from_bytes(raw.as_bytes());
        let backup = file.0.with_file_name("settings.json.invalid.bak");
        let mut repaired = file.load();
        repaired.gap_px = 21;
        repaired.save_atomic(&file.0).unwrap();
        assert_eq!(fs::read(&backup).unwrap(), raw.as_bytes());
        assert_eq!(file.load(), repaired);
        fs::write(&file.0, b"{broken again").unwrap();
        assert!(repaired.save_atomic(&file.0).is_err());
        assert_eq!(fs::read(&file.0).unwrap(), b"{broken again");
        assert_eq!(fs::read(&backup).unwrap(), raw.as_bytes());
    }
}

#[test]
fn legacy_screen_selection_keeps_its_own_action_and_never_moves_the_recent_pair() {
    let old = json!({"version":1,"theme":"System","dragModifiers":6,"shortcuts":{
        "SelectScreen":{"modifiers":6,"key":50,"valid":true},
        "ArrangeScreen":{"modifiers":6,"key":49,"valid":true}
    }});
    let cfg = SettingsFile::new(old.clone());
    let loaded = cfg.load();
    assert_eq!(loaded.drag_modifier, DragModifier::CtrlShift);
    assert!(!loaded.hotkeys.mru2.enabled);
    assert_eq!(loaded.hotkeys.screen_all.display_label(), "Ctrl+Shift+1");
    let slot = HotkeySlot::from_id(5).expect("本屏选窗入口");
    assert_eq!(loaded.hotkeys.binding(slot).display_label(), "Ctrl+Shift+2");
    loaded.save_atomic(&cfg.0).unwrap();
    assert_eq!(cfg.load(), loaded);
    let backup = fs::read(cfg.0.with_file_name("settings.json.v1.bak")).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&backup).unwrap(),
        old
    );
    assert!(
        loaded
            .hotkeys
            .duplicate_conflict(HotkeySlot::Undo, HotkeyCombo::ctrl_shift(b'2' as u32))
            .is_some()
    );
}

#[test]
fn unbound_native_disabled_legacy_and_implicit_legacy_are_distinct() {
    let slot = HotkeySlot::from_id(5).unwrap();
    let defaults = AppSettings::default();
    if cfg!(feature = "panels-preview") {
        assert_eq!(
            defaults.hotkeys.binding(slot).display_label(),
            "Ctrl+Shift+2"
        );
        assert_eq!(defaults.hotkeys.screen_all.display_label(), "Ctrl+Shift+1");
        assert_eq!(defaults.drag_modifier.label(), "Ctrl+Shift");
    } else {
        assert!(!defaults.hotkeys.binding(slot).enabled);
    }
    assert_eq!(defaults.hotkeys.mru2.display_label(), "Ctrl+Alt+2");
    let implicit = SettingsFile::new(json!({"version":1,"shortcuts":{}})).load();
    assert_eq!(implicit.hotkeys.binding(slot).display_label(), "Ctrl+Alt+2");
    assert!(!implicit.hotkeys.mru2.enabled);
    let disabled = SettingsFile::new(json!({"version":1,"shortcuts":{"SelectScreen":null}})).load();
    assert!(!disabled.hotkeys.binding(slot).enabled);
    assert!(!disabled.hotkeys.mru2.enabled);
    let mut native = serde_json::to_value(&defaults).unwrap();
    native["hotkeys"]
        .as_object_mut()
        .unwrap()
        .remove("screen_select");
    native["hotkeys"]["undo"]["combo"]["vk"] = json!(86);
    let old_native = SettingsFile::new(native).load();
    assert_eq!(old_native.hotkeys.undo.display_label(), "Ctrl+Alt+V");
    assert!(!old_native.hotkeys.binding(slot).enabled);
}

#[test]
fn migration_recovers_a_binding_omitted_by_earlier_imports_only_once() {
    let mut native = serde_json::to_value(AppSettings::default()).unwrap();
    native["hotkeys"]
        .as_object_mut()
        .unwrap()
        .remove("screen_select");
    native["hotkeys"]["mru2"]["enabled"] = json!(false);
    let file = SettingsFile::new(native);
    fs::write(
        file.0.with_file_name("settings.json.v1.bak"),
        br#"{"version":1,"shortcuts":{"SelectScreen":{"modifiers":6,"key":50}}}"#,
    )
    .unwrap();
    let mut restored = file.load();
    let slot = HotkeySlot::from_id(5).unwrap();
    assert_eq!(
        restored.hotkeys.binding(slot).display_label(),
        "Ctrl+Shift+2"
    );
    restored.hotkeys.binding_mut(slot).enabled = false;
    restored.save_atomic(&file.0).unwrap();
    assert!(!file.load().hotkeys.binding(slot).enabled);
}

#[test]
fn invalid_shortcuts_stay_inactive_after_import_and_save() {
    for (mods, key) in [
        (6, 123),
        (6, 27),
        (6, 256),
        (16, 50),
        (0, 50),
        (6, 16),
        (6, 91),
    ] {
        let wpf = SettingsFile::new(
            json!({"version":1,"shortcuts":{"SelectScreen":{"modifiers":mods,"key":key}}}),
        );
        let imported = wpf.load();
        assert!(!imported.hotkeys.screen_select.enabled);
        assert!(!imported.hotkeys.mru2.enabled);
        let mut native = serde_json::to_value(AppSettings::default()).unwrap();
        native["hotkeys"]["screen_all"] =
            json!({"combo":{"modifiers":mods,"vk":key},"enabled":true});
        let f = SettingsFile::new(native);
        let (loaded, warning) = AppSettings::load_or_default(&f.0);
        assert!(!loaded.hotkeys.screen_all.enabled, "{mods} {key}");
        assert!(warning.is_some());
        loaded.save_atomic(&f.0).unwrap();
        assert_eq!(loaded, f.load());
    }
}

#[test]
fn overlapping_actions_require_an_explicit_rebind() {
    let mut raw = serde_json::to_value(AppSettings::default()).unwrap();
    raw["hotkeys"]["screen_select"] = raw["hotkeys"]["mru2"].clone();
    let f = SettingsFile::new(raw);
    let (loaded, warning) = AppSettings::load_or_default(&f.0);
    assert!(warning.is_some());
    assert!(!loaded.hotkeys.screen_select.enabled);
    assert!(!loaded.hotkeys.mru2.enabled);
    assert!(loaded.hotkeys.undo.enabled);
    let wpf = SettingsFile::new(json!({"version":1,"shortcuts":{
        "SelectScreen":{"modifiers":6,"key":50},
        "ArrangeScreen":{"modifiers":6,"key":50}
    }}));
    let loaded = wpf.load();
    assert!(!loaded.hotkeys.screen_select.enabled && !loaded.hotkeys.screen_all.enabled);
}

#[test]
fn backup_import_preserves_an_existing_shortcut() {
    let mut raw = serde_json::to_value(AppSettings::default()).unwrap();
    raw["hotkeys"]
        .as_object_mut()
        .unwrap()
        .remove("screen_select");
    let f = SettingsFile::new(raw);
    fs::write(
        f.0.with_file_name("settings.json.v1.bak"),
        br#"{"version":1,"shortcuts":{"SelectScreen":{"modifiers":3,"key":50}}}"#,
    )
    .unwrap();
    let (loaded, warning) = AppSettings::load_or_default(&f.0);
    assert!(warning.is_some());
    assert!(!loaded.hotkeys.screen_select.enabled);
    assert!(loaded.hotkeys.mru2.enabled);
    assert_eq!(loaded.hotkeys.mru2.display_label(), "Ctrl+Alt+2");
}
