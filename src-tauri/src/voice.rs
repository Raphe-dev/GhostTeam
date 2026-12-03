//! Voice input: records the microphone and turns speech into text locally with whisper.cpp.
//! Nothing leaves the machine; the speech model is downloaded once into GhostTeam's data folder.
//! (Bots answer out loud with Pocket TTS: see tts.rs.)

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// Whisper "small", multilingual (good with French and English), 5-bit quantized.
const MODEL_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin";
const MODEL_FILE: &str = "ggml-small-q5_1.bin";
const MODEL_BYTES: u64 = 190_085_487;
const MAX_SECONDS: u64 = 120;
const WHISPER_RATE: u32 = 16_000;

struct Recording {
    stop: mpsc::Sender<()>,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: u32,
    thread: std::thread::JoinHandle<()>,
}

#[derive(Default)]
struct Voice {
    rec: Mutex<Option<Recording>>,
    ctx: Mutex<Option<Arc<whisper_rs::WhisperContext>>>,
    downloading: AtomicBool,
    downloaded: AtomicU64,
}

fn voice() -> &'static Voice {
    static V: OnceLock<Voice> = OnceLock::new();
    V.get_or_init(Voice::default)
}

fn model_path() -> std::path::PathBuf {
    crate::state::data_dir().join("models").join(MODEL_FILE)
}

#[derive(Serialize, Clone)]
pub struct Status {
    pub model_ready: bool,
    pub downloading: bool,
    pub downloaded: u64,
    pub total: u64,
    pub recording: bool,
}

pub fn status() -> Status {
    let v = voice();
    Status {
        model_ready: model_ready(),
        downloading: v.downloading.load(Ordering::SeqCst),
        downloaded: v.downloaded.load(Ordering::SeqCst),
        total: MODEL_BYTES,
        recording: v.rec.lock().is_some(),
    }
}

fn model_ready() -> bool {
    std::fs::metadata(model_path()).map(|m| m.len() == MODEL_BYTES).unwrap_or(false)
}

/// Downloads the speech model (once). Progress goes out as `voice-download` events.
pub fn download(app: AppHandle) -> Result<(), String> {
    let v = voice();
    if model_ready() {
        return Ok(());
    }
    if v.downloading.swap(true, Ordering::SeqCst) {
        return Err("Already downloading".into());
    }
    let result = (|| {
        let dest = model_path();
        std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
        let part = dest.with_extension("part");
        let _ = std::fs::remove_file(&part);
        let mut child = std::process::Command::new("curl")
            .args(["-sSfL", "--retry", "2", "-o"])
            .arg(&part)
            .arg(MODEL_URL)
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("Couldn't start the download: {e}"))?;
        loop {
            let got = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
            v.downloaded.store(got, Ordering::SeqCst);
            let _ = app.emit("voice-download", (got, MODEL_BYTES));
            if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
                if !st.success() {
                    let mut msg = String::new();
                    if let Some(mut e) = child.stderr.take() {
                        use std::io::Read;
                        let _ = e.read_to_string(&mut msg);
                    }
                    let _ = std::fs::remove_file(&part);
                    return Err(format!("Download failed. Check your connection and try again. {}", msg.trim()));
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let got = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if got != MODEL_BYTES {
            let _ = std::fs::remove_file(&part);
            return Err(format!("The download was incomplete ({got} of {MODEL_BYTES} bytes). Try again."));
        }
        std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
        let _ = app.emit("voice-download", (MODEL_BYTES, MODEL_BYTES));
        Ok(())
    })();
    v.downloading.store(false, Ordering::SeqCst);
    result
}

/// Starts recording from the default microphone. Input levels go out as `voice-level` events (0..1).
pub fn start(app: AppHandle) -> Result<(), String> {
    let v = voice();
    let mut rec = v.rec.lock();
    if rec.is_some() {
        return Ok(());
    }
    if !model_ready() {
        return Err("The speech model isn't downloaded yet.".into());
    }
    let samples = Arc::new(Mutex::new(Vec::<f32>::new()));
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
    let buf = samples.clone();
    // cpal streams can't move between threads: the stream lives (and dies) on this one
    let thread = std::thread::spawn(move || {
        let setup = || -> Result<(cpal::Stream, u32), String> {
            let device = cpal::default_host().default_input_device().ok_or("No microphone found.")?;
            let config = device.default_input_config().map_err(|e| format!("Microphone unavailable: {e}"))?;
            let channels = config.channels().max(1) as usize;
            let rate = config.sample_rate();
            let level = Arc::new(Mutex::new((0f32, 0usize, Instant::now())));
            let push = move |mono: &mut dyn Iterator<Item = f32>| {
                let mut b = buf.lock();
                let mut l = level.lock();
                for s in mono {
                    b.push(s);
                    l.0 += s * s;
                    l.1 += 1;
                }
                if l.2.elapsed() >= Duration::from_millis(70) && l.1 > 0 {
                    let rms = (l.0 / l.1 as f32).sqrt();
                    let _ = app.emit("voice-level", (rms * 6.0).min(1.0));
                    *l = (0.0, 0, Instant::now());
                }
            };
            let err_fn = |e: cpal::Error| eprintln!("ghostteam: microphone: {e}");
            let cfg: cpal::StreamConfig = config.clone().into();
            let stream = match config.sample_format() {
                cpal::SampleFormat::F32 => device.build_input_stream(
                    cfg,
                    move |d: &[f32], _: &_| push(&mut d.chunks(channels).map(|f| f.iter().sum::<f32>() / channels as f32)),
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::I16 => device.build_input_stream(
                    cfg,
                    move |d: &[i16], _: &_| push(&mut d.chunks(channels).map(|f| f.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / channels as f32)),
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::I32 => device.build_input_stream(
                    cfg,
                    move |d: &[i32], _: &_| push(&mut d.chunks(channels).map(|f| f.iter().map(|&s| s as f32 / 2147483648.0).sum::<f32>() / channels as f32)),
                    err_fn,
                    None,
                ),
                f => return Err(format!("Unsupported microphone format {f}")),
            }
            .map_err(|e| format!("Couldn't open the microphone: {e}. Check System Settings › Privacy & Security › Microphone."))?;
            stream.play().map_err(|e| format!("Couldn't start the microphone: {e}"))?;
            Ok((stream, rate))
        };
        match setup() {
            Ok((stream, rate)) => {
                let _ = ready_tx.send(Ok(rate));
                let _ = stop_rx.recv_timeout(Duration::from_secs(MAX_SECONDS));
                drop(stream);
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
            }
        }
    });
    let rate = ready_rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "The microphone didn't respond.".to_string())??;
    // load the model while you talk: the first load (and GPU warm-up) takes a few seconds
    std::thread::spawn(|| {
        let _ = context();
    });
    *rec = Some(Recording { stop: stop_tx, samples, rate, thread });
    Ok(())
}

#[derive(Serialize)]
pub struct Heard {
    pub text: String,
    /// language code Whisper detected ("en", "fr", …)
    pub lang: Option<String>,
    /// the mic delivered pure digital silence: the OS is blocking it (privacy settings)
    pub blocked: bool,
}

/// Stops recording. Unless `cancel`, transcribes what was said. `hints` (names, jargon) help spelling.
pub fn stop(cancel: bool, hints: &str) -> Result<Heard, String> {
    let rec = voice().rec.lock().take().ok_or("Not recording")?;
    let _ = rec.stop.send(());
    let _ = rec.thread.join();
    let raw = std::mem::take(&mut *rec.samples.lock());
    if cancel {
        return Ok(Heard { text: String::new(), lang: None, blocked: false });
    }
    if looks_blocked(&raw, rec.rate) {
        return Ok(Heard { text: String::new(), lang: None, blocked: true });
    }
    let audio = resample(&raw, rec.rate, WHISPER_RATE);
    if audio.len() < (WHISPER_RATE as usize) / 3 || rms(&audio) < 0.004 {
        return Ok(Heard { text: String::new(), lang: None, blocked: false }); // too short or silent: Whisper would make something up
    }
    transcribe(&audio, hints)
}

/// A real mic always picks up a little noise; when macOS (or Windows) denies access, apps get exact zeros.
fn looks_blocked(raw: &[f32], rate: u32) -> bool {
    raw.len() >= rate as usize / 2 && raw.iter().all(|s| *s == 0.0)
}

/// Opens the system's microphone privacy settings, where the user can allow GhostTeam.
pub fn open_mic_settings() -> Result<(), String> {
    let status = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone").status()
    } else if cfg!(windows) {
        std::process::Command::new("explorer").arg("ms-settings:privacy-microphone").status()
    } else {
        return Err("Open your system's sound or privacy settings to allow the microphone.".into());
    };
    status.map(|_| ()).map_err(|e| e.to_string())
}

fn context() -> Result<Arc<whisper_rs::WhisperContext>, String> {
    let mut slot = voice().ctx.lock();
    if let Some(c) = slot.as_ref() {
        return Ok(c.clone());
    }
    let path = model_path();
    let mut params = whisper_rs::WhisperContextParameters::default();
    params.use_gpu(true);
    let ctx = whisper_rs::WhisperContext::new_with_params(&path, params).map_err(|e| format!("Couldn't load the speech model: {e}"))?;
    let ctx = Arc::new(ctx);
    *slot = Some(ctx.clone());
    Ok(ctx)
}

fn transcribe(audio: &[f32], hints: &str) -> Result<Heard, String> {
    let ctx = context()?;
    let mut state = ctx.create_state().map_err(|e| e.to_string())?;
    let mut p = whisper_rs::FullParams::new(whisper_rs::SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(Some("auto"));
    p.set_n_threads(std::thread::available_parallelism().map(|n| n.get().min(8) as i32).unwrap_or(4));
    p.set_no_context(true);
    p.set_suppress_blank(true);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    if !hints.trim().is_empty() {
        p.set_initial_prompt(hints);
    }
    state.full(p, audio).map_err(|e| format!("Transcription failed: {e}"))?;
    let mut text = String::new();
    for seg in state.as_iter() {
        if let Ok(s) = seg.to_str_lossy() {
            text.push_str(&s);
        }
    }
    let lang = whisper_rs::get_lang_str(state.full_lang_id_from_state()).map(|s| s.to_string());
    Ok(Heard { text: clean(&text), lang, blocked: false })
}

/// Whisper's habits on near-silence: bracketed sound tags and stock subtitle credits.
fn clean(text: &str) -> String {
    let mut t = text.trim().to_string();
    for (open, close) in [('[', ']'), ('(', ')')] {
        while let (Some(a), Some(b)) = (t.find(open), t.find(close)) {
            if b <= a {
                break;
            }
            t.replace_range(a..=b, "");
        }
    }
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = t.to_lowercase();
    let junk = ["sous-titres réalisés", "sous-titrage", "merci d'avoir regardé", "thanks for watching", "thank you for watching", "subtitles by"];
    if junk.iter().any(|j| lower.contains(j)) && t.len() < 80 {
        return String::new();
    }
    t
}

fn rms(a: &[f32]) -> f32 {
    if a.is_empty() {
        return 0.0;
    }
    (a.iter().map(|s| s * s).sum::<f32>() / a.len() as f32).sqrt()
}

/// Linear resampling (good enough for speech recognition).
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let n = ((input.len() as f64) / ratio).floor() as usize;
    (0..n)
        .map(|i| {
            let x = i as f64 * ratio;
            let j = x.floor() as usize;
            let f = (x - j as f64) as f32;
            let a = input[j];
            let b = *input.get(j + 1).unwrap_or(&a);
            a + (b - a) * f
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_to_whisper_rate() {
        let one_sec_48k: Vec<f32> = (0..48_000).map(|i| (i as f32 / 48.0).sin()).collect();
        assert_eq!(resample(&one_sec_48k, 48_000, 16_000).len(), 16_000);
        assert_eq!(resample(&[0.0, 1.0], 16_000, 16_000), vec![0.0, 1.0]);
    }

    #[test]
    fn blocked_mic_is_exact_silence() {
        assert!(looks_blocked(&vec![0.0; 48_000], 48_000));
        let mut quiet = vec![0.0; 48_000];
        quiet[100] = 0.0001; // a real, quiet room
        assert!(!looks_blocked(&quiet, 48_000));
        assert!(!looks_blocked(&vec![0.0; 1_000], 48_000), "too short to tell");
    }

    #[test]
    fn cleans_whisper_noise() {
        assert_eq!(clean(" [Music] Create a team for my landing page "), "Create a team for my landing page");
        assert_eq!(clean("Sous-titres réalisés par la communauté d'Amara.org"), "");
        assert_eq!(clean("(applause)"), "");
        assert_eq!(clean("Crée une équipe pour Tamtam des Bois"), "Crée une équipe pour Tamtam des Bois");
    }
}

#[cfg(test)]
mod model_tests {
    /// Real transcription with the downloaded model: `VOICE_SAMPLE=<f32le mono 44.1 kHz file> cargo test transcribes_a_sample -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn transcribes_a_sample() {
        let path = std::env::var("VOICE_SAMPLE").expect("VOICE_SAMPLE");
        let bytes = std::fs::read(path).unwrap();
        let raw: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let audio = super::resample(&raw, 44_100, super::WHISPER_RATE);
        let t = std::time::Instant::now();
        let heard = super::transcribe(&audio, "GhostTeam, Orchestrator, Tamtam des Bois").unwrap();
        println!("HEARD [{}] in {:?}: {}", heard.lang.unwrap_or_default(), t.elapsed(), heard.text);
        assert!(!heard.text.is_empty());
    }
}
