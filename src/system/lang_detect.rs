use lingua::{Language, LanguageDetector, LanguageDetectorBuilder};
use std::sync::OnceLock;

fn detector() -> &'static LanguageDetector {
    static DETECTOR: OnceLock<LanguageDetector> = OnceLock::new();
    DETECTOR.get_or_init(|| {
        LanguageDetectorBuilder::from_languages(&[
            Language::Chinese,
            Language::Japanese,
            Language::English,
            Language::Korean,
            Language::French,
            Language::Spanish,
            Language::German,
            Language::Russian,
            Language::Italian,
            Language::Portuguese,
        ])
        .with_preloaded_language_models()
        .build()
    })
}

pub fn warm_up() {
    let _ = detector().detect_language_of("Hello");
}

pub fn detect_language(text: &str) -> &'static str {
    if text.trim().is_empty() {
        return "en";
    }
    match detector().detect_language_of(text) {
        Some(Language::Chinese) => "zh_cn",
        Some(Language::Japanese) => "ja",
        Some(Language::English) => "en",
        Some(Language::Korean) => "ko",
        Some(Language::French) => "fr",
        Some(Language::Spanish) => "es",
        Some(Language::German) => "de",
        Some(Language::Russian) => "ru",
        Some(Language::Italian) => "it",
        Some(Language::Portuguese) => "pt_pt",
        None => "en",
    }
}
