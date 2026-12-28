use crate::{profile,wide};
use std::{cell::RefCell,mem::zeroed,ptr::null_mut};
use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*,UI::WindowsAndMessaging::*};

struct Badge { name:String, color:u32, pixels:Vec<u8> }
thread_local!(static BADGE: RefCell<Option<Badge>> = const { RefCell::new(None) });
pub fn display_name()->Option<String>{
    BADGE.with(|b| b.borrow().as_ref().map(|v| v.name.clone()))
}
pub unsafe fn attach(h:HWND){
    if profile::val("MODE")=="normal" {
        let tag=format!("AeroDev.{}.{}",profile::val("CHANNEL"),profile::val("DIR"));
        SetPropW(h,wide(&tag).as_ptr(),1usize as HANDLE);
    }
    reload(h);
}
pub unsafe fn reload(h:HWND){
    if let Some(data)=profile::badge_bytes(){
        let mut fields=data.splitn(3,|b| *b==10);
        let name=String::from_utf8_lossy(fields.next().unwrap_or_default()).trim().to_string();
        let hex=String::from_utf8_lossy(fields.next().unwrap_or_default());
        let v=u32::from_str_radix(hex.trim_start_matches('#'),16).unwrap_or(0x16665c);
        let color=(v>>16)|((v&255)<<16)|(v&65280);
        let raw=fields.next().unwrap_or_default();
        let mut pixels=Vec::new();
        if raw.starts_with(b"\x89PNG\r\n\x1a\n") && raw.get(16..24)==Some(&[0,0,0,64,0,0,0,64]) {
            if let Ok(img)=image::load_from_memory_with_format(raw,image::ImageFormat::Png){
                pixels=img.into_rgba8().into_raw();
                for p in pixels.chunks_exact_mut(4){p.swap(0,2);}
            }
        }
        if !name.is_empty() && name.len()<=256 {
            BADGE.with(|b| *b.borrow_mut()=Some(Badge{name,color,pixels}));
        }
    }
    let btn=GetDlgItem(h,12);
    if !btn.is_null() {
        SetWindowTextW(btn,wide(&profile::name()).as_ptr());
        InvalidateRect(btn,null_mut(),1);
    }
}
pub unsafe fn draw(dc:HDC,r:&RECT)->bool{
    BADGE.with(|b|{
        let data=b.borrow();
        let color=data.as_ref().map_or_else(profile::color,|v|v.color);
        FillRect(dc,r,GetSysColorBrush(COLOR_BTNFACE));
        let save=SaveDC(dc);
        if save==0{return false;}
        let clip=CreateEllipticRgn(2,2,r.right-2,r.bottom-2);
        SelectClipRgn(dc,clip);
        DeleteObject(clip);
        let brush=CreateSolidBrush(color);
        FillRect(dc,r,brush);
        DeleteObject(brush);
        let mut painted=false;
        if let Some(badge)=data.as_ref().filter(|v|v.pixels.len()==64*64*4) {
            let mut bi:BITMAPINFO=zeroed();
            bi.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth=64;bi.bmiHeader.biHeight=-64;
            bi.bmiHeader.biPlanes=1;bi.bmiHeader.biBitCount=32;
            SetStretchBltMode(dc,HALFTONE);
            painted=StretchDIBits(dc,2,2,r.right-4,r.bottom-4,0,0,64,64,badge.pixels.as_ptr().cast(),&bi,DIB_RGB_COLORS,SRCCOPY)>0;
        }
        RestoreDC(dc,save);
        painted
    })
}
