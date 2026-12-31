use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;

enum TtsCommand {
    Speak { text: String, lang: String },
    Stop,
}

fn tts_sender() -> &'static Sender<TtsCommand> {
    static TX: OnceLock<Sender<TtsCommand>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<TtsCommand>();
        std::thread::spawn(move || run_tts_worker(rx));
        tx
    })
}

/// Speaks `text` using the OS native speech synthesizer (non-blocking).
/// Automatically cancels any currently playing utterance first.
pub fn speak(text: &str, lang: &str) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    let _ = tts_sender().send(TtsCommand::Speak {
        text: trimmed.to_string(),
        lang: lang.to_string(),
    });
}

/// Stops any active speech playback immediately.
pub fn stop() {
    let _ = tts_sender().send(TtsCommand::Stop);
}

#[cfg(target_os = "windows")]
fn run_tts_worker(rx: mpsc::Receiver<TtsCommand>) {
    use windows::core::{Interface, HSTRING};
    use windows::Media::Core::MediaSource;
    use windows::Media::Playback::{IMediaPlaybackSource, MediaPlayer};
    use windows::Media::SpeechSynthesis::SpeechSynthesizer;

    let mut active_player: Option<MediaPlayer> = None;

    while let Ok(cmd) = rx.recv() {
        if let Some(player) = active_player.take() {
            let _ = player.Pause();
            let _ = player.Close();
        }

        if let TtsCommand::Speak { text, lang } = cmd {
            let speak_res: anyhow::Result<MediaPlayer> = (|| {
                let synth = SpeechSynthesizer::new()?;
                let lang_prefix = match lang.as_str() {
                    "zh_cn" => "zh-cn",
                    "zh_tw" => "zh-tw",
                    "en" => "en-",
                    "ja" => "ja",
                    "ko" => "ko",
                    "fr" => "fr",
                    "de" => "de",
                    "es" => "es",
                    "ru" => "ru",
                    "it" => "it",
                    "pt_pt" => "pt",
                    _ => "",
                };

                if !lang_prefix.is_empty() {
                    if let Ok(voices) = SpeechSynthesizer::AllVoices() {
                        let count = voices.Size().unwrap_or(0);
                        let mut matched = None;
                        let mut fallback_zh = None;
                        for idx in 0..count {
                            if let Ok(v) = voices.GetAt(idx) {
                                let v_lang = v
                                    .Language()
                                    .map(|s| s.to_string_lossy().to_lowercase())
                                    .unwrap_or_default();
                                if v_lang.starts_with(lang_prefix) {
                                    matched = Some(v);
                                    break;
                                }
                                if lang_prefix.starts_with("zh") && v_lang.starts_with("zh") && fallback_zh.is_none() {
                                    fallback_zh = Some(v);
                                }
                            }
                        }
                        if let Some(v) = matched.or(fallback_zh) {
                            let _ = synth.SetVoice(&v);
                        }
                    }
                }

                let stream = synth.SynthesizeTextToStreamAsync(&HSTRING::from(text))?.get()?;
                let content_type = stream.ContentType()?;
                let source = MediaSource::CreateFromStream(&stream, &content_type)?;
                let playback_source: IMediaPlaybackSource = source.cast()?;

                let player = MediaPlayer::new()?;
                player.SetSource(&playback_source)?;
                player.Play()?;
                Ok(player)
            })();

            match speak_res {
                Ok(player) => active_player = Some(player),
                Err(e) => log::warn!("Windows WinRT TTS failed: {}", e),
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn run_tts_worker(rx: mpsc::Receiver<TtsCommand>) {
    use std::process::{Child, Command};

    let mut active_child: Option<Child> = None;

    while let Ok(cmd) = rx.recv() {
        if let Some(mut child) = active_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }

        if let TtsCommand::Speak { text, .. } = cmd {
            #[cfg(target_os = "macos")]
            let spawned = Command::new("say").arg(&text).spawn().ok();

            #[cfg(target_os = "linux")]
            let spawned = Command::new("espeak-ng")
                .arg(&text)
                .spawn()
                .or_else(|_| Command::new("spd-say").arg(&text).spawn())
                .ok();

            active_child = spawned;
        }
    }
}
