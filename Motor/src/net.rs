use crate::wide;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use url::Url;
use windows_sys::Win32::Networking::WinHttp::*;
struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}
fn check(ok: bool) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error().to_string())
    }
}
pub fn valid(u: &Url) -> bool {
    matches!(u.scheme(), "http" | "https")
        && u.has_host()
        && u.username().is_empty()
        && u.password().is_none()
}
pub fn fetch(u: &Url) -> Result<(String, String), String> {
    let (url, data) = download(u, false)?;
    if data.contains(&0) {
        return Err("Formato no compatible".into());
    }
    Ok((url, String::from_utf8_lossy(&data).into_owned()))
}
pub fn resource(base: &Url, src: &str) -> Option<Vec<u8>> {
    let u = base.join(src).ok()?;
    if !valid(&u) || u.origin() != base.origin() {
        return None;
    }
    download(&u, true).ok().map(|v| v.1)
}
fn download(u: &Url, sub: bool) -> Result<(String, Vec<u8>), String> {
    unsafe {
        if !valid(u) {
            return Err("Solo HTTP y HTTPS".into());
        }
        static SESSION: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let session = *SESSION.get_or_init(|| {
            WinHttpOpen(
                wide("AeroMotor/0.3").as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ) as usize
        }) as *mut c_void;
        check(!session.is_null())?;
        WinHttpSetTimeouts(session, 6000, 6000, 9000, 12000);
        let host = wide(u.host_str().unwrap());
        let con = Handle(WinHttpConnect(
            session,
            host.as_ptr(),
            u.port_or_known_default().unwrap(),
            0,
        ));
        check(!con.0.is_null())?;
        let path = wide(&u[url::Position::BeforePath..url::Position::AfterQuery]);
        let req = Handle(WinHttpOpenRequest(
            con.0,
            wide("GET").as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            if u.scheme() == "https" {
                WINHTTP_FLAG_SECURE
            } else {
                0
            },
        ));
        check(!req.0.is_null())?;
        let disable =
            WINHTTP_DISABLE_AUTHENTICATION | if sub { WINHTTP_DISABLE_REDIRECTS } else { 0 };
        check(
            WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                &disable as *const _ as _,
                4,
            ) != 0,
        )?;
        check(
            WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) != 0
                && WinHttpReceiveResponse(req.0, null_mut()) != 0,
        )?;
        let mut final_url = vec![0u16; 8192];
        let mut size = 16384;
        check(
            WinHttpQueryOption(
                req.0,
                WINHTTP_OPTION_URL,
                final_url.as_mut_ptr().cast(),
                &mut size,
            ) != 0,
        )?;
        let final_url = String::from_utf16_lossy(&final_url[..size as usize / 2])
            .trim_end_matches(char::from(0))
            .to_string();
        let mut body = vec![];
        let mut buf = [0u8; 32768];
        let mut count = 0;
        loop {
            check(WinHttpReadData(req.0, buf.as_mut_ptr().cast(), 32768, &mut count) != 0)?;
            if count == 0 {
                break;
            }
            if body.len() + count as usize > 4_194_304 {
                return Err("Documento mayor de 4 MiB".into());
            }
            body.extend_from_slice(&buf[..count as usize]);
        }
        Ok((final_url, body))
    }
}
#[test]
fn protocols() {
    assert!(!valid(&Url::parse("file:///test").unwrap()));
    assert!(!valid(&Url::parse("javascript:void(0)").unwrap()));
    assert!(valid(&Url::parse("https://example.org").unwrap()))
}
