use std::fs;
use std::path::PathBuf;

use nyvox_core::types::{LanguagePreference, RecognitionOptions};
use nyvox_engine_openai::{OpenAiCompatibleConfig, OpenAiCompatibleEngine};
use serde_json::Value;

fn main() {
    let config_dir = std::env::var_os("NYVOX_DEV_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(default_config_dir);
    let settings_path = config_dir.join("settings.json");
    let key_path = config_dir.join("dev-api-key");
    let settings = fs::read_to_string(&settings_path).expect("read settings.json");
    let key = fs::read_to_string(&key_path).expect("read dev-api-key");
    let settings: Value = serde_json::from_str(&settings).expect("parse settings.json");
    let endpoint = settings
        .get("endpoint_base_url")
        .and_then(Value::as_str)
        .unwrap_or("https://api.openai.com/v1");
    let saved_model = settings
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("gpt-4o-mini-transcribe");
    let model = std::env::args()
        .nth(1)
        .unwrap_or_else(|| saved_model.to_owned());

    eprintln!("endpoint_host={}", host_only(endpoint));
    eprintln!("saved_model={saved_model}");
    eprintln!("model={model}");

    let config = OpenAiCompatibleConfig {
        base_url: endpoint.to_owned(),
        api_key: Some(key.trim().to_owned()),
        model,
        language: LanguagePreference::MixedTraditionalChineseEnglish,
        ..OpenAiCompatibleConfig::default()
    };
    let engine = OpenAiCompatibleEngine::new(config).expect("engine");

    // Print whether the chosen model is a catalog model resolved with zero probe.
    match nyvox_engine_openai::catalog_lookup(&engine.config().model) {
        Some(entry) => eprintln!(
            "catalog_hit=true recommended_default={} speed_hint={} streaming_hint={}",
            entry.recommended_default, entry.speed_hint, entry.streaming_hint
        ),
        None => eprintln!("catalog_hit=false (unknown id → behavioral probe)"),
    }

    // Two-layer resolution: catalog identity first, behavioral probe for unknowns.
    let report = engine.resolve_capabilities(&RecognitionOptions {
        language_preference: LanguagePreference::MixedTraditionalChineseEnglish,
        model: None,
        prompt: None,
        context_title_prompt: None,
        partial_transcripts: true,
    });

    eprintln!("resolved={}", report.resolved);
    eprintln!("from_catalog={}", report.from_catalog);
    eprintln!("capability={}", report.capability_label());
    eprintln!("batch_supported={}", report.batch_supported);
    eprintln!("sse_supported={}", report.sse_supported);
    eprintln!("realtime_supported={}", report.realtime_supported);
    eprintln!("realtime_shape={}", report.realtime_shape.as_str());
    eprintln!("has_batch_fallback={}", report.has_batch_fallback);
    eprintln!("error={:?}", report.error);
    for warning in report.warnings {
        eprintln!("warning={warning}");
    }
}

fn default_config_dir() -> PathBuf {
    dirs_home().join("Library/Application Support/dev.nyvox.app")
}

fn dirs_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/Users/mics"))
}

fn host_only(endpoint: &str) -> String {
    endpoint
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("wss://")
        .trim_start_matches("ws://")
        .split('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}
