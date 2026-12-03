//! Natural bot voices with Kyutai's Pocket TTS, running on this Mac's CPU.
//! GhostTeam downloads the standalone `pocket-tts` binary (no Python) once, then runs one local
//! `pocket-tts serve` per language on 127.0.0.1. Its models (≈210 MB per language) are fetched by the
//! binary on first use into GhostTeam's data folder. Nothing is sent anywhere but those downloads.

use std::collections::HashMap;
use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;

const VERSION: &str = "v4.0.1";
const BUILD: &str = "pocket-tts-3.3.0";
/// Kyutai's release for this platform: (target, archive extension, SHA-256 from the release's SHA256SUMS).
const TARGET: Option<(&str, &str, &str)> = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some(("aarch64-apple-darwin", "tar.gz", "ee9ca6c7c000ee72c5846e3a8ba01d08f56636d94a614d2259c3f12b8fd69afa"))
} else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
    Some(("x86_64-apple-darwin", "tar.gz", "f04baa94d4fc47a689cc9f11ca2b0ba869dc002f9e78e15d387c6ecaeb1d654b"))
} else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    Some(("x86_64-unknown-linux-gnu", "tar.gz", "9abff0aa138a804e44052952d8c3bdaae247fb267ca8f4b83fe178897d1a0559"))
} else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
    Some(("aarch64-unknown-linux-gnu", "tar.gz", "2b9a727bffd86ea6d73370d675cbd91a7db118f11b7f5a60343c2d5da12b187a"))
} else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
    Some(("x86_64-pc-windows-msvc", "zip", "98753041f2e65744b989776f87bccb93f1f574a08afe1890c5427ec94cd6309c"))
} else {
    None
};
const EXE: &str = if cfg!(windows) { "pocket-tts.exe" } else { "pocket-tts" };
/// A language model + tokenizer + one voice, for the progress bar.
const MODEL_BYTES: u64 = 216_000_000;
const START_TIMEOUT: Duration = Duration::from_secs(15 * 60);

struct Server {
    child: Child,
    port: u16,
}

#[derive(Default)]
struct Tts {
    servers: Mutex<HashMap<&'static str, Server>>,
    /// one startup at a time per language
    starting: Mutex<HashMap<&'static str, std::sync::Arc<Mutex<()>>>>,
    installing: AtomicBool,
}

fn tts() -> &'static Tts {
    static T: OnceLock<Tts> = OnceLock::new();
    T.get_or_init(Tts::default)
}

fn dir() -> PathBuf {
    crate::state::data_dir().join("tts")
}
fn bin_path() -> PathBuf {
    dir().join(EXE)
}

/// A command that never pops up a console window on Windows (the server and every `curl` call).
fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}
fn hf_home() -> PathBuf {
    dir().join("hf")
}

/// GhostTeam's language codes → Pocket TTS models.
fn model_for(lang: &str) -> Result<&'static str, String> {
    match lang {
        "en" => Ok("english"),
        "fr" => Ok("french"),
        _ => Err(format!("No Pocket TTS voice for language '{lang}'.")),
    }
}

#[derive(Serialize, Clone)]
pub struct Status {
    /// Pocket TTS has a build for this computer
    pub available: bool,
    pub installed: bool,
    pub installing: bool,
    /// languages whose model is on disk
    pub models: Vec<String>,
    /// languages with a server running right now
    pub running: Vec<String>,
    pub disk_bytes: u64,
}

pub fn status() -> Status {
    let t = tts();
    let mut running: Vec<String> = Vec::new();
    {
        let mut s = t.servers.lock();
        s.retain(|_, srv| matches!(srv.child.try_wait(), Ok(None)));
        for k in s.keys() {
            running.push(lang_of(k).into());
        }
    }
    Status {
        available: TARGET.is_some(),
        installed: bin_path().is_file(),
        installing: t.installing.load(Ordering::SeqCst),
        models: ["en", "fr"].iter().filter(|l| model_on_disk(l)).map(|l| l.to_string()).collect(),
        running,
        disk_bytes: dir_size(&dir()),
    }
}

fn lang_of(model: &str) -> &'static str {
    if model == "french" { "fr" } else { "en" }
}

fn model_on_disk(lang: &str) -> bool {
    let Ok(model) = model_for(lang) else { return false };
    let want = Path::new("languages").join(model).join("model.safetensors");
    walkdir::WalkDir::new(hf_home().join("hub"))
        .into_iter()
        .flatten()
        .any(|e| e.path().ends_with(&want) && std::fs::metadata(e.path()).map(|m| m.len() > 1_000_000).unwrap_or(false))
}

fn dir_size(p: &Path) -> u64 {
    walkdir::WalkDir::new(p).into_iter().flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
}

fn sha256(path: &Path) -> Result<String, String> {
    use sha2::Digest;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect())
}

/// Downloads the `pocket-tts` binary (≈8 MB) and checks it against its published SHA-256.
pub fn install() -> Result<(), String> {
    let t = tts();
    if bin_path().is_file() {
        return Ok(());
    }
    if t.installing.swap(true, Ordering::SeqCst) {
        return Err("Already downloading".into());
    }
    let result = (|| {
        let d = dir();
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let (target, ext, want) = TARGET.ok_or("Pocket TTS has no build for this computer yet.")?;
        let name = format!("{BUILD}-{target}");
        let url = format!("https://github.com/kyutai-labs/pocket-tts/releases/download/{VERSION}/{name}.{ext}");
        let tgz = d.join(format!("download.{ext}"));
        let _ = std::fs::remove_file(&tgz);
        let st = command("curl")
            .args(["-sSfL", "--retry", "2", "-o"])
            .arg(&tgz)
            .arg(&url)
            .status()
            .map_err(|e| format!("Couldn't start the download: {e}"))?;
        if !st.success() {
            let _ = std::fs::remove_file(&tgz);
            return Err("Download failed. Check your connection and try again.".into());
        }
        let got = sha256(&tgz)?;
        if got != want {
            let _ = std::fs::remove_file(&tgz);
            return Err("The downloaded Pocket TTS didn't match its published checksum, so it wasn't installed.".into());
        }
        let unpack = d.join("unpack");
        let _ = std::fs::remove_dir_all(&unpack);
        std::fs::create_dir_all(&unpack).map_err(|e| e.to_string())?;
        // `tar -xf` reads .tar.gz everywhere, and .zip with Windows 10+'s bsdtar
        let st = command("tar").arg("-xf").arg(&tgz).arg("-C").arg(&unpack).status().map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&tgz);
        if !st.success() {
            return Err("Couldn't unpack Pocket TTS.".into());
        }
        let found = unpack.join(&name).join(EXE);
        if !found.is_file() {
            return Err("Pocket TTS wasn't where expected in the download.".into());
        }
        std::fs::rename(&found, bin_path()).map_err(|e| e.to_string())?;
        let _ = std::fs::rename(unpack.join(&name).join("LICENSE"), d.join("LICENSE"));
        let _ = std::fs::remove_dir_all(&unpack);
        Ok(())
    })();
    t.installing.store(false, Ordering::SeqCst);
    result
}

/// Stops the servers and deletes the binary and models.
pub fn remove() -> Result<(), String> {
    stop_all();
    let d = dir();
    if d.exists() {
        std::fs::remove_dir_all(&d).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn stop_all() {
    for (model, mut s) in tts().servers.lock().drain() {
        let _ = s.child.kill();
        let _ = s.child.wait();
        let _ = std::fs::remove_file(pid_file(model));
    }
}

fn pid_file(model: &str) -> PathBuf {
    dir().join(format!("{model}.pid"))
}

/// Servers left running by a GhostTeam that didn't quit cleanly (a crash, or a dev rebuild) are stopped
/// at launch. Only processes that really are our `pocket-tts serve` are touched.
pub fn stop_leftovers() {
    let Ok(entries) = std::fs::read_dir(dir()) else { return };
    let bin = bin_path().to_string_lossy().to_string();
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "pid") {
            continue;
        }
        if let Some(pid) = std::fs::read_to_string(&p).ok().and_then(|t| t.trim().parse::<u32>().ok()) {
            if is_our_server(pid, &bin) {
                kill(pid);
            }
        }
        let _ = std::fs::remove_file(&p);
    }
}

#[cfg(unix)]
fn is_our_server(pid: u32, bin: &str) -> bool {
    let cmd = Command::new("ps").args(["-p", &pid.to_string(), "-o", "command="]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    cmd.starts_with(bin) && cmd.contains(" serve ")
}
#[cfg(windows)]
fn is_our_server(pid: u32, _bin: &str) -> bool {
    // tasklist only shows the image name: good enough together with the pid we recorded
    let out = command("tasklist").args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&format!("\"{EXE}\""))).unwrap_or(false)
}
#[cfg(unix)]
fn kill(pid: u32) {
    let _ = Command::new("kill").arg(pid.to_string()).status();
}
#[cfg(windows)]
fn kill(pid: u32) {
    let _ = command("taskkill").args(["/PID", &pid.to_string(), "/F"]).status();
}

fn free_port() -> Result<u16, String> {
    TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map(|a| a.port()).map_err(|e| e.to_string())
}

fn running_port(model: &'static str) -> Option<u16> {
    let mut s = tts().servers.lock();
    let alive = s.get_mut(model).map(|srv| matches!(srv.child.try_wait(), Ok(None))).unwrap_or(false);
    if !alive {
        s.remove(model);
        return None;
    }
    s.get(model).map(|srv| srv.port)
}

/// Starts the server for a language if needed and waits until it answers. The first time, it downloads
/// the language model, reporting (bytes so far, about how many) to `progress`.
pub fn ensure(lang: &str, progress: &dyn Fn(u64, u64)) -> Result<u16, String> {
    let model = model_for(lang)?;
    if let Some(p) = running_port(model) {
        return Ok(p);
    }
    let gate = tts().starting.lock().entry(model).or_default().clone();
    let _one = gate.lock();
    if let Some(p) = running_port(model) {
        return Ok(p);
    }
    if !bin_path().is_file() {
        return Err("Pocket TTS isn't installed. Set it up in Settings › Voice.".into());
    }
    let port = free_port()?;
    std::fs::create_dir_all(hf_home()).map_err(|e| e.to_string())?;
    let log_path = dir().join(format!("{model}.log"));
    let log = std::fs::File::create(&log_path).map_err(|e| e.to_string())?;
    let mut child = command(bin_path())
        .args(["serve", "--host", "127.0.0.1", "--port", &port.to_string(), "--language", model])
        .env("HF_HOME", hf_home())
        .env("HF_HUB_DISABLE_TELEMETRY", "1")
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .spawn()
        .map_err(|e| format!("Couldn't start Pocket TTS: {e}"))?;

    // it only listens once the model is loaded (downloaded first, the first time)
    let base = dir_size(&hf_home());
    let started = Instant::now();
    let mut last_emit = 0u64;
    loop {
        if TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(200)).is_ok() {
            break;
        }
        if let Ok(Some(_)) = child.try_wait() {
            let mut msg = String::new();
            let _ = std::fs::File::open(&log_path).and_then(|mut f| f.read_to_string(&mut msg));
            let tail: String = msg.lines().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" · ");
            return Err(format!("Pocket TTS stopped while starting. {tail}"));
        }
        if started.elapsed() > START_TIMEOUT {
            let _ = child.kill();
            return Err("Pocket TTS took too long to start (the model download may be stuck).".into());
        }
        let got = dir_size(&hf_home()).saturating_sub(base);
        if got != last_emit {
            last_emit = got;
                    progress(got.min(MODEL_BYTES), MODEL_BYTES);
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    progress(MODEL_BYTES, MODEL_BYTES);
    let _ = std::fs::write(pid_file(model), child.id().to_string());
    tts().servers.lock().insert(model, Server { child, port });
    Ok(port)
}

/// The built-in voice names Pocket TTS knows (each works with every language model).
pub const VOICES: &[&str] = &[
    "alba", "anna", "azelma", "bill_boerst", "caro_davy", "charles", "cosette", "eponine", "estelle", "eve", "fantine", "george",
    "jane", "jean", "javert", "marius", "mary", "michael", "paul", "peter_yearsley", "stuart_bell", "vera",
];

/// Speaks `text` and returns a WAV (24 kHz mono).
pub fn speak(text: &str, lang: &str, voice: Option<&str>, progress: &dyn Fn(u64, u64)) -> Result<Vec<u8>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Nothing to say.".into());
    }
    let port = ensure(lang, progress)?;
    let mut cmd = command("curl");
    cmd.args(["-sS", "--fail-with-body", "--max-time", "120"])
        .arg("--form-string")
        .arg(format!("text={text}"));
    if let Some(v) = voice.filter(|v| VOICES.contains(v)) {
        cmd.arg("--form-string").arg(format!("voice_url={v}"));
    }
    let out = cmd.arg(format!("http://127.0.0.1:{port}/tts")).output().map_err(|e| e.to_string())?;
    if !out.status.success() || !out.stdout.starts_with(b"RIFF") {
        let body = String::from_utf8_lossy(&out.stdout);
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Pocket TTS couldn't speak that. {} {}", body.chars().take(200).collect::<String>(), err.trim()).trim().to_string());
    }
    Ok(fix_wav_sizes(out.stdout))
}

/// The server streams its WAV, so the RIFF/data sizes in the header are placeholders. Fill them in so
/// every player knows the real length.
fn fix_wav_sizes(mut wav: Vec<u8>) -> Vec<u8> {
    if wav.len() < 12 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return wav;
    }
    let total = wav.len();
    wav[4..8].copy_from_slice(&((total - 8) as u32).to_le_bytes());
    let mut i = 12;
    while i + 8 <= total {
        let id = &wav[i..i + 4];
        let size = u32::from_le_bytes(wav[i + 4..i + 8].try_into().unwrap()) as usize;
        if id == b"data" {
            let real = (total - i - 8) as u32;
            wav[i + 4..i + 8].copy_from_slice(&real.to_le_bytes());
            break;
        }
        i += 8 + size + (size & 1);
    }
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(data_size_field: u32, data: &[u8]) -> Vec<u8> {
        let mut w = b"RIFF".to_vec();
        w.extend(0xFFFF_FFFFu32.to_le_bytes());
        w.extend(b"WAVEfmt ");
        w.extend(16u32.to_le_bytes());
        w.extend([0u8; 16]);
        w.extend(b"data");
        w.extend(data_size_field.to_le_bytes());
        w.extend(data);
        w
    }

    #[test]
    fn streamed_wav_gets_real_sizes() {
        let fixed = fix_wav_sizes(wav(0xFFFF_FFFF, &[1, 2, 3, 4, 5, 6]));
        assert_eq!(u32::from_le_bytes(fixed[4..8].try_into().unwrap()) as usize, fixed.len() - 8);
        assert_eq!(u32::from_le_bytes(fixed[40..44].try_into().unwrap()), 6);
    }

    #[test]
    fn only_known_languages() {
        assert_eq!(model_for("fr").unwrap(), "french");
        assert!(model_for("de").is_err());
    }

    /// Downloads Pocket TTS for real and speaks both languages: `cargo test tts -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn speaks_english_and_french() {
        install().unwrap();
        for (lang, text) in [("en", "Got it, working on it."), ("fr", "D'accord, je m'en occupe.")] {
            let t = Instant::now();
            let wav = speak(text, lang, Some("marius"), &|got, total| eprintln!("{lang} {got}/{total}")).unwrap();
            let secs = (wav.len() - 44) as f32 / 48_000.0;
            eprintln!("{lang}: {secs:.2}s of audio in {:?}", t.elapsed());
            assert!(secs > 0.5 && secs < 10.0);
        }
        assert!(speak("x", "en", Some("../../etc"), &|_, _| {}).is_ok(), "unknown voices fall back to the default");
        stop_all();
    }
}
