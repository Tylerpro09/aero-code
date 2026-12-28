use crate::{net, wide};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::LocalFree, Security::Cryptography::*, Storage::FileSystem::*,
};
static FOLDER: OnceLock<PathBuf> = OnceLock::new();
pub fn badge_bytes() -> Option<Vec<u8>> {
    let path = FOLDER.get()?.join("profile.badge");
    check(&path).ok()?;
    if fs::metadata(&path).ok()?.len() > 65536 { return None; }
    fs::read(path).ok()
}
pub fn val(k: &str) -> String {
    env::var(format!("AERO_DEV_{k}")).unwrap_or_default()
}
pub fn temporary() -> bool {
    matches!(val("MODE").as_str(), "guest" | "incognito")
}
pub fn name() -> String {
    match val("MODE").as_str() {
        "guest" => "Invitado".into(),
        "incognito" => format!("Incógnito · {}", val("NAME")),
        "normal" => crate::badge::display_name().unwrap_or_else(|| val("NAME")),
        _ => "Temporal".into(),
    }
}
pub fn dark() -> bool {
    static DARK: OnceLock<bool> = OnceLock::new();
    *DARK.get_or_init(|| match val("THEME").as_str() {
        "Oscuro" => true,
        "Sistema" => unsafe {
            use windows_sys::Win32::System::Registry::*;
            let mut light = 1u32;
            let mut size = 4;
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
                wide("AppsUseLightTheme").as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut light as *mut u32).cast(),
                &mut size,
            );
            light == 0
        },
        _ => false,
    })
}
pub fn color() -> u32 {
    let s = val("COLOR");
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0x16665c);
    (v >> 16) | ((v & 255) << 16) | (v & 65280)
}
fn normal_dir(s: &str) -> bool {
    s == "Default"
        || s.strip_prefix("Profile ").is_some_and(|i| {
            i.len() <= 8
                && !i.starts_with('0')
                && !i.is_empty()
                && i.chars().all(|c| c.is_ascii_digit())
        })
}
fn check(p: &Path) -> io::Result<()> {
    match fs::symlink_metadata(p) {
        Ok(m) if m.file_attributes() & 0x400 != 0 => Err(io::ErrorKind::PermissionDenied.into()),
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
pub fn init() -> io::Result<Option<File>> {
    if val("MODE") != "normal" {
        return Ok(None);
    }
    let channel = val("CHANNEL");
    let id = val("DIR");
    if !normal_dir(&id) || !matches!(channel.as_str(), "Dev" | "Stable" | "Beta" | "Canary") {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut root = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?);
    for part in ["Aero", "User Data", &channel, &id] {
        root.push(part);
        check(&root)?;
    }
    let file = root.join("active.lock");
    check(&file)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(file)?;
    FOLDER.set(root).map_err(|_| io::ErrorKind::AlreadyExists)?;
    Ok(Some(lock))
}
pub fn manager(route: &str) {
    if temporary() {
        return;
    }
    if let Ok(dir) = env::current_exe() {
        let _ = std::process::Command::new(dir.with_file_name("Aero.exe"))
            .arg("--profile-picker")
            .arg(format!(
                "--channel={}",
                if val("CHANNEL").is_empty() {
                    "Dev".into()
                } else {
                    val("CHANNEL")
                }
            ))
            .arg(format!("--route={route}"))
            .arg(format!("--current={}", val("DIR")))
            .spawn();
    }
}
fn crypt(data: &[u8], seal: bool) -> io::Result<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as _,
        };
        let mut out: CRYPT_INTEGER_BLOB = std::mem::zeroed();
        let z = std::ptr::null();
        let ok = if seal {
            CryptProtectData(&input, z, z.cast(), z.cast(), z.cast(), 1, &mut out)
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                z.cast(),
                z.cast(),
                z.cast(),
                1,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(result)
    }
}
fn read(file: &Path) -> io::Result<Vec<String>> {
    check(file)?;
    if !file.exists() {
        return Ok(Vec::new());
    }
    if fs::metadata(file)?.len() > 12_000_000 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let data = crypt(&fs::read(file)?, false)?;
    Ok(String::from_utf8_lossy(&data)
        .lines()
        .filter(|l| url::Url::parse(l).is_ok_and(|u| net::valid(&u)))
        .map(String::from)
        .collect())
}
pub fn record(kind: &str, address: &str) -> io::Result<()> {
    let Some(root) = FOLDER.get() else {
        return Ok(());
    };
    if address.len() > 4096 || !url::Url::parse(address).is_ok_and(|u| net::valid(&u)) {
        return Ok(());
    }
    let _lock = if kind == "favorites.bin" {
        let file = root.join("favorites.lock");
        check(&file)?;
        Some(
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .share_mode(0)
                .open(file)?,
        )
    } else {
        None
    };
    let path = root.join(kind);
    let mut entries = read(&path)?;
    entries.retain(|x| x != address);
    entries.insert(0, address.to_owned());
    entries.truncate(2000);
    let temp = root.join(format!("{kind}.{}.tmp", std::process::id()));
    let backup = root.join(format!("{kind}.bak"));
    check(&backup)?;
    let mut f = File::create_new(&temp)?;
    f.write_all(&crypt(entries.join("\n").as_bytes(), true)?)?;
    f.sync_all()?;
    drop(f);
    if path.exists() {
        fs::copy(&path, backup)?;
    }
    unsafe {
        if MoveFileExW(
            wide(&temp.to_string_lossy()).as_ptr(),
            wide(&path.to_string_lossy()).as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
pub fn page(fav: bool) -> String {
    let mut s = if fav {
        "<h1>Favoritos</h1>"
    } else {
        "<h1>Historial</h1>"
    }
    .to_owned();
    if let Some(root) = FOLDER.get() {
        match read(&root.join(if fav { "favorites.bin" } else { "history.bin" })) {
            Ok(list) => {
                for a in list {
                    let v = a
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('"', "&quot;");
                    s.push_str(&format!("<p><a href=\"{v}\">{v}</a></p>"))
                }
            }
            Err(_) => s.push_str("No se pudo abrir el archivo cifrado."),
        }
    }
    s
}
#[test]
fn scope() {
    assert!(normal_dir("Default") && normal_dir("Profile 1"));
    for p in ["Profile ../", "Profile 01", "..", "Profile 2/a", "C:\\"] {
        assert!(!normal_dir(p))
    }
}
#[test]
fn dpapi() {
    let x = crypt(b"aero", true).unwrap();
    assert_ne!(x, b"aero");
    assert_eq!(crypt(&x, false).unwrap(), b"aero")
}
