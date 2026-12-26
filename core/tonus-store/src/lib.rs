//! Versioned offline persistence (`schema_version = 1`, atomic write, fail-closed `v0 -> v1` migration).

pub mod schema;
pub mod store;

#[cfg(test)]
mod tests {
    use super::schema::{migrate_json_str, StoreError};
    use super::store::{load_state, save_state_atomic};

    #[test]
    fn migrate_v0_lossless_and_idempotent() {
        let v0 = r#"{"tuner_lang_v1":"ja","tuner_theme_v1":"amber","tuner_headstock_v1":"classical","tuner_string_material_v1":"nylon","tuner_metro_bpm":450,"a4Hz":400,"tuner_mic_device_label_v1":"USB Audio"}"#;
        let v1 = migrate_json_str(v0).unwrap();
        assert_eq!(v1.schema_version, 1);
        assert_eq!(v1.language, "ja");
        assert_eq!(v1.theme, "amber");
        assert_eq!(v1.headstock_style, "classical");
        assert_eq!(v1.string_material, "nylon");
        assert_eq!(v1.metronome.bpm, 300.0);
        assert_eq!(v1.tuner.a4_hz, 415.0);
        assert_eq!(v1.input_device_label.as_deref(), Some("USB Audio"));

        let round = migrate_json_str(&serde_json::to_string(&v1).unwrap()).unwrap();
        assert_eq!(round, v1);
    }

    #[test]
    fn refuse_future_schema_and_invalid_json() {
        let future = r#"{"schema_version":2}"#;
        assert_eq!(migrate_json_str(future), Err(StoreError::SchemaUnsupported(2)));
        assert!(matches!(migrate_json_str("{bad json"), Err(StoreError::SchemaInvalid(_))));
    }

    #[test]
    fn atomic_save_and_load_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("tonus_store_test_{}.json", std::process::id()));
        let st = super::schema::TonusStateV1::default();
        assert_eq!(st.language, "en");
        save_state_atomic(&tmp, &st).unwrap();
        let loaded = load_state(&tmp).unwrap();
        assert_eq!(loaded, st);
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn default_and_v0_missing_language_use_schema_default_en() {
        assert_eq!(super::schema::TonusStateV1::default().language, "en");
        let v1 = migrate_json_str(r#"{"theme":"amber"}"#).unwrap();
        assert_eq!(v1.language, "en");
    }

    #[test]
    fn all_22_locales_and_aliases_migrate_cleanly() {
        for &code in super::schema::SUPPORTED_LANGUAGES {
            let v0 = format!(r#"{{"tuner_lang_v1":"{code}"}}"#);
            assert_eq!(migrate_json_str(&v0).unwrap().language, code);
        }
        assert_eq!(migrate_json_str(r#"{"tuner_lang_v1":"zh-Hans"}"#).unwrap().language, "zh");
        assert_eq!(migrate_json_str(r#"{"tuner_lang_v1":"zh_CN"}"#).unwrap().language, "zh");
        assert_eq!(migrate_json_str(r#"{"tuner_lang_v1":"zh-TW"}"#).unwrap().language, "zh-Hant");
        assert_eq!(migrate_json_str(r#"{"tuner_lang_v1":"pt"}"#).unwrap().language, "pt-BR");
        assert_eq!(migrate_json_str(r#"{"tuner_lang_v1":"pt-br"}"#).unwrap().language, "pt-BR");
        assert_eq!(migrate_json_str(r#"{"tuner_lang_v1":"iw"}"#).unwrap().language, "he");
        assert_eq!(migrate_json_str(r#"{"tuner_lang_v1":"in"}"#).unwrap().language, "id");
        assert_eq!(migrate_json_str(r#"{"tuner_lang_v1":"xx-invalid"}"#).unwrap().language, "en");
        // Android flat schema_version=1 legacy `lang` and canonical `language` both preserve selection & tuned_strings.
        let android_legacy = migrate_json_str(r#"{"schema_version":1,"lang":"fr","a4_hz":442.0,"bpm":120.0,"tuned_strings":["E2","A2"]}"#).unwrap();
        assert_eq!(android_legacy.language, "fr");
        assert_eq!(android_legacy.tuned_strings.get("E2"), Some(&true));
        let android_new = migrate_json_str(r#"{"schema_version":1,"language":"ar","a4_hz":442.0,"bpm":120.0,"dynamic_color":true}"#).unwrap();
        assert_eq!(android_new.language, "ar");
        // Malformed canonical v1 documents with nested/collection fields MUST still fail closed!
        assert!(matches!(
            migrate_json_str(r#"{"schema_version":1,"language":"fr","starred_chords":["Cmaj"]}"#),
            Err(StoreError::SchemaInvalid(_))
        ));
    }
}
