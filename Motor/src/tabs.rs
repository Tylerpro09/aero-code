use crate::{media::Picture, wide};
use std::{
    mem::zeroed,
    sync::{
        mpsc::{channel, Receiver},
        Arc,
    },
};
use url::Url;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
#[derive(Default)]
pub struct Icon {
    title: String,
    rx: Option<Receiver<Option<Arc<Picture>>>>,
    pic: Option<Arc<Picture>>,
}
impl Icon {
    pub fn start(address: &str, source: Option<String>, hwnd: usize) -> Self {
        let mut icon = Self::default();
        let Ok(url) = Url::parse(address) else {
            return icon;
        };
        icon.title = url
            .host_str()
            .unwrap_or("Aero")
            .trim_start_matches("www.")
            .to_string();
        if crate::net::valid(&url) {
            let (tx, rx) = channel();
            icon.rx = Some(rx);
            std::thread::spawn(move || {
                let pic = source
                    .and_then(|s| crate::media::picture(&s, &url))
                    .or_else(|| crate::media::picture("/favicon.ico", &url));
                if tx.send(pic).is_ok() {
                    unsafe {
                        PostMessageW(hwnd as HWND, WM_APP + 4, 0, 0);
                    }
                }
            });
        }
        icon
    }
    pub fn receive(&mut self) {
        if let Some(Ok(pic)) = self.rx.as_ref().map(|r| r.try_recv()) {
            self.pic = pic;
            self.rx = None
        }
    }
}
pub fn bounds(width: i32, active: usize, n: usize) -> (usize, i32) {
    let visible = (width / 105).max(1) as usize;
    (
        (active + 1).saturating_sub(visible),
        (width / (n.min(visible).max(1) as i32)).clamp(1, 214),
    )
}
pub unsafe fn paint(dc: HDC, width: i32, active: usize, icons: &[Icon]) {
    let (start, w) = bounds(width, active, icons.len());
    let save = SaveDC(dc);
    SetBkMode(dc, TRANSPARENT as i32);
    SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
    for (i, icon) in icons.iter().enumerate().skip(start) {
        let x = (i - start) as i32 * w;
        if x + w > width {
            break;
        }
        let mut r = RECT {
            left: x + 3,
            top: 95,
            right: x + w - 2,
            bottom: 130,
        };
        let brush = CreateSolidBrush(if i == active { 0xf5eade } else { 0xf6f4f2 });
        FillRect(dc, &r, brush);
        DeleteObject(brush);
        if i == active {
            let a = CreateSolidBrush(crate::profile::color());
            let mut b = r;
            b.bottom = b.top + 3;
            FillRect(dc, &b, a);
            DeleteObject(a);
        }
        if let Some(p) = &icon.pic {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = p.w;
            info.bmiHeader.biHeight = -p.h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            SetStretchBltMode(dc, HALFTONE as i32);
            StretchDIBits(
                dc,
                x + 12,
                105,
                16,
                16,
                0,
                0,
                p.w,
                p.h,
                p.pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        } else {
            let a = CreateSolidBrush(crate::profile::color());
            let old = SelectObject(dc, a);
            Ellipse(dc, x + 11, 104, x + 30, 123);
            SelectObject(dc, old);
            DeleteObject(a);
            SetTextColor(dc, 0xffffff);
            let mut k = wide(
                &icon
                    .title
                    .chars()
                    .next()
                    .unwrap_or('A')
                    .to_ascii_uppercase()
                    .to_string(),
            );
            let mut t = RECT {
                left: x + 11,
                right: x + 30,
                top: 104,
                bottom: 123,
            };
            DrawTextW(
                dc,
                k.as_mut_ptr(),
                -1,
                &mut t,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
        r.left = x + 37;
        r.right -= 6;
        SetTextColor(dc, 0x403020);
        DrawTextW(
            dc,
            wide(&icon.title).as_mut_ptr(),
            -1,
            &mut r,
            DT_END_ELLIPSIS | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
    }
    RestoreDC(dc, save);
}
#[test]
fn widths() {
    assert_eq!(bounds(420, 6, 8), (3, 105));
    assert_eq!(bounds(900, 0, 1), (0, 214));
}
#[test]
fn rel() {
    assert_eq!(
        crate::engine::document("<link rel='shortcut icon' href='/brand.png'>", "").1,
        vec!["favicon:/brand.png"]
    );
}
