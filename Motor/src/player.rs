use crate::{net, wide};
use std::{io::Write, path::PathBuf};
use url::Url;
#[link(name = "winmm")]
extern "system" {
    fn mciSendStringW(command: *const u16, result: *mut u16, size: u32, callback: isize) -> u32;
}
fn command(s: &str) -> Result<String, String> {
    let mut out = [0u16; 256];
    let code = unsafe { mciSendStringW(wide(s).as_ptr(), out.as_mut_ptr(), 256, 0) };
    if code != 0 {
        return Err(format!("Formato o códec no disponible ({code})"));
    }
    Ok(String::from_utf16_lossy(&out)
        .trim_end_matches('\0')
        .to_owned())
}
#[link(name = "kernel32")]
extern "system" {
    fn GetShortPathNameW(path: *const u16, out: *mut u16, len: u32) -> u32;
}
pub struct Clip(pub PathBuf);
impl Drop for Clip {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
pub struct Player {
    _clip: Clip,
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = command("close aeroclip");
    }
}
pub fn download(base: &str, src: &str) -> Result<Clip, String> {
    let u = Url::parse(base).map_err(|_| "URL inválida")?;
    let target = u.join(src).map_err(|_| "URL inválida")?;
    let raw = net::resource(&u, src).ok_or("Recurso externo, inaccesible o mayor de 4 MiB")?;
    let ext = target
        .path()
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    file(&ext, &raw)
}
fn file(ext: &str, raw: &[u8]) -> Result<Clip, String> {
    let ok = match ext {
        "wav" => raw.starts_with(b"RIFF") && raw.get(8..12) == Some(b"WAVE"),
        "mp3" => raw.starts_with(b"ID3") || raw.first() == Some(&255),
        "avi" => raw.starts_with(b"RIFF") && raw.get(8..12) == Some(b"AVI "),
        "mp4" => raw.get(4..8) == Some(b"ftyp"),
        _ => false,
    };
    if !ok {
        return Err("Usa WAV, MP3, AVI o MP4 con códec compatible".into());
    }
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("aero-{}-{id}.{ext}", std::process::id()));
    let mut f = std::fs::File::create_new(&path).map_err(|e| e.to_string())?;
    let clip = Clip(path);
    f.write_all(raw).map_err(|e| e.to_string())?;
    Ok(clip)
}
impl Player {
    pub fn play(clip: Clip) -> Result<Self, String> {
        let long = clip.0.to_string_lossy();
        let mut buf = [0; 1024];
        let n = unsafe { GetShortPathNameW(wide(&long).as_ptr(), buf.as_mut_ptr(), 1024) } as usize;
        let path = if n > 0 && n < 1024 {
            String::from_utf16_lossy(&buf[..n])
        } else {
            long.into_owned()
        };
        let kind = if path.to_ascii_lowercase().ends_with(".wav") {
            "waveaudio"
        } else {
            "mpegvideo"
        };
        command(&format!("open \"{path}\" type {kind} alias aeroclip"))?;
        let p = Self { _clip: clip };
        command("play aeroclip")?;
        Ok(p)
    }
    pub fn toggle(&self) -> Result<String, String> {
        match command("status aeroclip mode")?.as_str() {
            "playing" => {
                command("pause aeroclip")?;
                Ok("Pausa".into())
            }
            "paused" => {
                command("resume aeroclip")?;
                Ok("Reproducción".into())
            }
            _ => {
                command("play aeroclip from 0")?;
                Ok("Reproducción".into())
            }
        }
    }
}
#[test]
fn invalid() {
    assert!(file("exe", b"invalid").is_err());
    assert!(file("wav", b"invalid").is_err())
}
#[test]
fn playback() {
    if let Ok(path) = std::env::var("AERO_TEST_CLIP") {
        let raw = std::fs::read(&path).unwrap();
        let clip = file(path.rsplit('.').next().unwrap(), &raw).unwrap();
        let p = Player::play(clip).unwrap();
        assert_eq!(command("status aeroclip mode").unwrap(), "playing");
        p.toggle().unwrap();
    }
}
