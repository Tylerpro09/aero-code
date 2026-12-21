#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn, unused_must_use)]
mod telemetry;
mod pages;
use raw_window_handle::*;
use std::{fs, mem::zeroed, path::PathBuf, ptr::null_mut as nil, time::Instant};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows_core::Interface;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::*, SystemInformation::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use wry::{Rect, WebContext, WebView, WebViewBuilder, WebViewExtWindows, dpi::*};
struct Host(HWND);
impl HasWindowHandle for Host {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        Ok(unsafe {
            WindowHandle::borrow_raw(
                Win32WindowHandle::new((self.0 as isize).try_into().unwrap()).into(),
            )
        })
    }
}
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn web(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| {
        matches!(u.scheme(), "https" | "http")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
fn resolve(s: &str, engine: usize) -> String {
    let s = s.trim();
    if web(s) {
        return s.into();
    }
    let u = format!("https://{s}");
    if !s.contains(char::is_whitespace)
        && !s.contains("://")
        && (s.contains('.') || s.starts_with("localhost"))
        && web(&u)
    {
        return u;
    }
    format!(
        "{}{}",
        [
            "https://www.google.com/search?q=",
            "https://duckduckgo.com/?q=",
            "https://www.bing.com/search?q="
        ][engine],
        url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>()
    )
}
const EVENT: u32 = WM_APP + 10;
unsafe fn send(h: HWND, id: usize) {
    PostMessageW(h, EVENT, id, 0);
}
unsafe extern "system" fn procwin(h: HWND, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_CLOSE => send(h, 99),
        WM_DESTROY => PostQuitMessage(0),
        WM_SIZE => send(h, 1),
        WM_PAINT => {
            ValidateRect(h, nil());
            send(h, 2)
        }
        WM_LBUTTONDOWN => {
            PostMessageW(h, EVENT, 3, b);
        }
        WM_TIMER => send(h, 4),
        _ => return DefWindowProcW(h, m, a, b),
    }
    0
}
unsafe fn shortcut(k: u32) -> usize {
    match k {
        122 => 20,
        116 => 12,
        27 if GetKeyState(16) < 0 => 30,
        _ if GetKeyState(17) < 0 => match k {
            76 => 5,
            84 => 6,
            87 => 7,
            82 => 12,
            68 => 14,
            72 => 16,
            74 => 17,
            9 => 8,
            78 if GetKeyState(16) < 0 => 18,
            187 => 21,
            189 => 22,
            48 => 23,
            _ => 0,
        },
        _ => 0,
    }
}
struct Tab {
    back: Vec<String>,
    forward: Vec<String>,
    page_id: usize,
    url: String,
    title: String,
    view: Option<WebView>,
    last: Instant,
    sleep: bool,
    zoom: f64,
}
impl Tab {
    fn new(url: String) -> Self {
        Self {
            back: vec![], forward: vec![],
            page_id: 0,
            title: if url.is_empty() {
                "Nueva pestaña".into()
            } else {
                url.clone()
            },
            url,
            view: None,
            last: Instant::now(),
            sleep: false,
            zoom: 1.,
        }
    }
}
fn read(p: PathBuf) -> Vec<String> {
    let session = p.ends_with("session.json");
    fs::read(p)
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|s| web(s) || (session && pages::route(s).is_some()))
        .collect()
}
fn save(p: PathBuf, data: &[String]) {
    if let Ok(b) = serde_json::to_vec(data) {
        if fs::read(&p).ok().as_ref() != Some(&b) {
            fs::write(p, b);
        }
    }
}
unsafe fn memory() -> u32 {
    let mut m: MEMORYSTATUSEX = zeroed();
    m.dwLength = size_of::<MEMORYSTATUSEX>() as _;
    GlobalMemoryStatusEx(&mut m);
    m.dwMemoryLoad
}
struct App {
    h: HWND,
    e: HWND,
    ctx: WebContext,
    t: Vec<Tab>,
    i: usize,
    dir: PathBuf,
    private: bool,
    fav: Vec<String>,
    hist: Vec<String>,
    dark: bool,
    engine: usize,
    mode: usize,
    full: bool,
    old: RECT,
    hits: Vec<(RECT, usize)>,
    font: HFONT,
    icon: HFONT,
    start: Instant,
}
impl App {
    unsafe fn size(&self) -> (i32, i32) {
        let mut r = zeroed();
        GetClientRect(self.h, &mut r);
        (r.right, r.bottom)
    }
    unsafe fn layout(&mut self) {
        let (x, y) = self.size();
        let top = if self.full { 0 } else { 88 };
        MoveWindow(self.e, 207, 53, (x - 354).max(40), 24, 1);
        ShowWindow(self.e, if self.full { SW_HIDE } else { SW_SHOWNA });
        if let Some(v) = &self.t[self.i].view {
            v.set_bounds(Rect {
                position: PhysicalPosition::new(0, top).into(),
                size: PhysicalSize::new(x.max(1) as u32, (y - top).max(1) as u32).into(),
            });
        }
        self.draw()
    }
    unsafe fn draw(&mut self) {
        let (x, y) = self.size();
        self.render(x, y, false);
    }
    unsafe fn render(&mut self, x: i32, y: i32, capture: bool) {
        self.hits.clear();
        if self.full {
            return;
        }
        if x < 1 || y < 1 {
            return;
        }
        let height = if self.t[self.i].view.is_some() { 88 } else { y };
        let dc = GetDC(self.h);
        let d = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, x, height);
        let prev = SelectObject(d, bmp);
        let (base, bar, ink, accent) = if self.dark {
            (0x241c18, 0x382f29, 0xfff6ef, 0xffdb79)
        } else {
            (0xf9eee4, 0xffffff, 0x473121, 0xbb6610)
        };
        SetBkMode(d, TRANSPARENT as _);
        SelectObject(d, GetStockObject(NULL_PEN));
        let mut item = |l: i32,
                        t: i32,
                        r: i32,
                        b: i32,
                        s: &str,
                        bg: u32,
                        fg: u32,
                        id: usize,
                        sym: bool,
                        rad: i32| {
            let brush = CreateSolidBrush(bg);
            let old = SelectObject(d, brush);
            RoundRect(d, l, t, r + 1, b + 1, rad, rad);
            SelectObject(d, old);
            DeleteObject(brush);
            let mut rect = RECT {
                left: l,
                top: t,
                right: r,
                bottom: b,
            };
            if id > 0 {
                self.hits.push((rect, id))
            }
            SetTextColor(d, fg);
            SelectObject(d, if sym { self.icon } else { self.font });
            DrawTextW(
                d,
                w(s).as_ptr(),
                -1,
                &mut rect,
                DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        };
        item(0, 0, x, height, "", base, ink, 0, false, 0);
        item(0, 41, x, 88, "", bar, ink, 0, false, 0);
        let n = ((x - 105) / 118).max(1) as usize;
        let width = ((x - 105) / (self.t.len().min(n) as i32)).min(225);
        let mut l = 8;
        for (j, a) in self.t.iter().enumerate().skip((self.i / n) * n).take(n) {
            let bg = if j == self.i { bar } else { base };
            item(l, 5, l + width - 3, 43, "", bg, ink, 1000 + j, false, 19);
            item(
                l + 7,
                11,
                l + width - 34,
                36,
                &a.title,
                bg,
                if a.sleep { accent } else { ink },
                1000 + j,
                false,
                0,
            );
            item(
                l + width - 32,
                11,
                l + width - 8,
                36,
                "×",
                bg,
                ink,
                100000 + j,
                false,
                0,
            );
            l += width;
        }
        item(l, 6, l + 38, 39, "+", base, ink, 6, false, 17);
        item(l + 40, 6, l + 80, 39, "⌄", base, ink, 9, false, 17);
        for (j, g) in ["\u{e72b}", "\u{e72a}", "\u{e72c}", "\u{e80f}"]
            .iter()
            .enumerate()
        {
            let p = 7 + j as i32 * 39;
            item(p, 46, p + 36, 82, g, bar, ink, 10 + j, true, 12)
        }
        let u = &self.t[self.i].url;
        item(166, 46, x - 133, 82, "", 0xffffff, ink, 5, false, 36);
        item(
            169,
            50,
            203,
            78,
            if u.starts_with("https:") {
                "\u{e72e}"
            } else {
                "\u{e721}"
            },
            0xffffff,
            0x594630,
            5,
            true,
            14,
        );
        for (j, g) in [
            if self.fav.contains(u) {
                "\u{e735}"
            } else {
                "\u{e734}"
            },
            "\u{e896}",
            "\u{e712}",
        ]
        .iter()
        .enumerate()
        {
            let p = x - 127 + j as i32 * 41;
            item(p, 46, p + 38, 82, g, bar, ink, [14, 17, 15][j], true, 14)
        }
        if height > 88 {
            let c = x / 2;
            let z = (y / 3).max(115);
            item(
                c - 135,
                z,
                c + 135,
                z + 42,
                if self.private {
                    "◈   A E R O    /    PRIVADO"
                } else {
                    "◈    A E R O"
                },
                base,
                accent,
                0,
                false,
                16,
            );
            item(
                c - 260,
                z + 60,
                c + 260,
                z + 112,
                "Buscar o escribir una dirección web      Ctrl + L",
                bar,
                ink,
                5,
                false,
                48,
            );
            for (j, s) in ["Favoritos", "Historial", "Rendimiento"].iter().enumerate() {
                let p = c - 221 + j as i32 * 150;
                item(
                    p,
                    z + 143,
                    p + 142,
                    z + 183,
                    s,
                    bar,
                    ink,
                    [19, 16, 30][j],
                    false,
                    19,
                )
            }
        }
        BitBlt(dc, 0, 0, x, height, d, 0, 0, SRCCOPY);
        SelectObject(d, prev);
        if capture {
            let mut bi: BITMAPINFO = zeroed();
            bi.bmiHeader.biSize = 40;
            bi.bmiHeader.biWidth = x;
            bi.bmiHeader.biHeight = height;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let mut buf = vec![0u8; 54 + (x * height * 4) as usize];
            let len = buf.len() as u32;
            buf[..2].copy_from_slice(b"BM");
            buf[2..6].copy_from_slice(&len.to_le_bytes());
            buf[10] = 54;
            GetDIBits(
                dc,
                bmp,
                0,
                height as u32,
                buf[54..].as_mut_ptr().cast(),
                &mut bi,
                DIB_RGB_COLORS,
            );
            buf[14..54].copy_from_slice(std::slice::from_raw_parts(
                (&bi as *const BITMAPINFO).cast(),
                40,
            ));
            fs::write(format!("home{x}.bmp"), buf);
        }
        DeleteObject(bmp);
        DeleteDC(d);
        ReleaseDC(self.h, dc);
    }

    unsafe fn address(&self) {
        SetWindowTextW(self.e, w(&self.t[self.i].url).as_ptr());
    }
    unsafe fn activate(&mut self, j: usize) {
        if let Some(t) = self.t.get_mut(self.i) {
            t.last = Instant::now();
            if self.i != j {
                if let Some(v) = &t.view {
                    v.set_visible(false);
                    if t.page_id != 0 {
                        v.evaluate_script("window.pauseAero?.()");
                    }
                }
            }
        }
        self.i = j;
        if self.t[j].url.is_empty(){self.t[j].url="aero://newtab".into();}
        let t = &mut self.t[j];
        let h = self.h as usize;
        if t.view.is_none() && !t.url.is_empty() {
            let local=pages::route(&t.url).is_some();
            let private=self.private;
            let base=WebViewBuilder::new_with_web_context(&mut self.ctx).with_incognito(private);
            let builder = if local {
                let uid=pages::next_id();
                t.page_id=uid;
                let initial=std::cell::Cell::new(true);
                base.with_html(include_str!("pages.html"))
                    .with_navigation_handler(move |url| {
                        // NavigateToString exposes the embedded HTML as a data URL once.
                        (url=="about:blank"||url.starts_with("data:text/html;charset=utf-8;base64,")) && initial.replace(false)
                    })
                    .with_on_page_load_handler(move |event,_| if matches!(event,wry::PageLoadEvent::Finished){pages::receive(h,uid,r#"{"cmd":"ready"}"#)})
                    .with_new_window_req_handler(|_,_|wry::NewWindowResponse::Deny)
                    .with_ipc_handler(move |req|pages::receive(h,uid,req.body()))
            }else{
                t.page_id=0;
                base.with_url(&t.url)
                .with_download_completed_handler(move |_,path,ok|if !private{pages::download(h,path,ok)})
                .with_navigation_handler(|s| web(&s) || s == "about:blank")
                .with_new_window_req_handler(move |s, _| {
                    if web(&s) {
                        QUEUE.with(|q| q.borrow_mut().push(s));
                        send(h as _, 33)
                    }
                    wry::NewWindowResponse::Deny
                })
                .with_document_title_changed_handler(move |_| send(h as _, 31))
                .with_on_page_load_handler(move |_, _| send(h as _, 31))};
            match builder.build_as_child(&Host(self.h)) {
                Ok(v) => {
                    let mut token = 0;
                    v.controller().add_AcceleratorKeyPressed(
                        &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, a| {
                            if let Some(a) = a {
                                let mut key = 0;
                                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                                a.KeyEventKind(&mut kind)?;
                                a.VirtualKey(&mut key)?;
                                let id = shortcut(key);
                                if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && id != 0 {
                                    a.SetHandled(true)?;
                                    send(h as _, id);
                                }
                            }
                            Ok(())
                        })),
                        &mut token,
                    );
                    if !local {pages::password_setting(&v,&self.dir,private);}
                    t.view = Some(v)
                }
                Err(e) => {
                    MessageBoxW(
                        self.h,
                        w(&e.to_string()).as_ptr(),
                        w("Aero · WebView2").as_ptr(),
                        MB_ICONERROR,
                    );
                }
            }
        }
        if let Some(v) = &t.view {
            if let Ok(core) = v.webview().cast::<ICoreWebView2_3>() {
                core.Resume();
            }
            t.sleep = false;
            v.set_visible(true);
            v.focus();
        } else {
            SetFocus(self.e);
        }
        self.address();
        self.layout();
        if self.t[j].page_id!=0 {self.update_page();}
    }
    unsafe fn refresh(&mut self) {
        for t in &mut self.t {
            if let Some(v) = &t.view {
                if t.page_id!=0{continue}
                if let Ok(u) = v.url() {
                    if web(&u) && t.url != u {
                        t.url = u;
                    }
                }
                let mut p = windows_core::PWSTR::null();
                if v.webview().DocumentTitle(&mut p).is_ok() && !p.is_null() {
                    let s = take_pwstr(p);
                    if !s.is_empty() {
                        t.title = s.chars().take(100).collect()
                    }
                }
            }
        }
        let u = &self.t[self.i].url;
        if !self.private && web(u) && self.hist.last() != Some(u) {
            self.hist.push(u.clone());
            if self.hist.len() > 2000 {
                self.hist.remove(0);
            }
            save(self.dir.join("history.json"), &self.hist);
        }
        if GetFocus() != self.e {
            self.address()
        }
        self.draw();
        self.persist();
    }
    fn persist(&self) {
        if !self.private {
            let mut list = vec![];
            for t in self.t.iter().cycle().skip(self.i).take(self.t.len()) {
                if web(&t.url) || pages::route(&t.url).is_some() {
                    list.push(t.url.clone())
                }
            }
            save(self.dir.join("session.json"), &list);
        }
    }
    unsafe fn menu(&self, entries: Vec<(usize, String)>) {
        let m = CreatePopupMenu();
        for (id, s) in entries {
            AppendMenuW(m, MF_STRING, id, w(&s.replace('&', "&&")).as_ptr());
        }
        let mut p = zeroed();
        GetCursorPos(&mut p);
        let id = TrackPopupMenu(m, TPM_RETURNCMD, p.x, p.y, 0, self.h, nil());
        DestroyMenu(m);
        if id != 0 {
            send(self.h, id as _)
        }
    }
    unsafe fn nav(&mut self, s: String) {
        self.navigate(s, true);
    }
    unsafe fn traverse(&mut self, forward: bool) {
        let tab = &mut self.t[self.i];
        if tab.page_id == 0 {
            if let Some(v) = &tab.view {
                let mut can = false.into();
                if forward {
                    if v.webview().CanGoForward(&mut can).is_ok() && can.as_bool() {v.go_forward();return}
                } else if v.webview().CanGoBack(&mut can).is_ok() && can.as_bool() {v.go_back();return}
            }
        }
        let target = if forward {tab.forward.pop()} else {tab.back.pop()};
        if let Some(url) = target {
            let current = tab.url.clone();
            if forward {tab.back.push(current)} else {tab.forward.push(current)}
            self.navigate(url, false);
        }
    }
    unsafe fn navigate(&mut self, s: String, record: bool) {
        let name=s.trim().trim_end_matches('/').to_ascii_lowercase();
        if name.starts_with("aero://") {
            let dest=if pages::route(&name).is_some(){name}else{"aero://about".into()};
            let i=self.i;
            if self.t[i].page_id!=0 && self.t[i].view.is_some() {
                let t=&mut self.t[i];
                if record && t.url!=dest {t.back.push(t.url.clone());t.forward.clear();}
                t.url=dest;self.address();self.update_page();return}
            if !record {self.t[i].view=None;}
            if self.t[i].view.is_some(){self.t.push(Tab::new(dest));self.activate(self.t.len()-1)}
            else {self.t[i].url=dest;self.activate(i)}
            return
        }
        let u = resolve(&s, self.engine);
        if self.t[self.i].page_id!=0 {
            let i=self.i;
            let t=&mut self.t[i];
            if record {t.back.push(t.url.clone());t.forward.clear();}
            t.view=None;
            t.page_id=0;
            t.title=u.clone();
            t.url=u;
            self.activate(i);return
        }
        let t = &mut self.t[self.i];
        if let Some(v) = &t.view {
            v.load_url(&u);
            v.focus();
        } else {
            t.url = u;
            self.activate(self.i);
        }
    }
    unsafe fn action(&mut self, id: usize, b: isize) {
        let i = self.i;
        let h = self.h;
        let v = self.t[i].view.as_ref();
        match id{
1=>self.layout(),2=>self.draw(),3=>{let p=POINT{x:b as u16 as i32,y:(b>>16) as u16 as i32};if let Some((_,k))=self.hits.iter().rev().find(|(r,_)|PtInRect(r,p)!=0){send(h,*k)}},
4=>{let delay=[30,300,1800,if memory()>80{30}else{600}][self.mode];for(j,t)in self.t.iter_mut().enumerate(){if j!=i&&!t.sleep&&t.last.elapsed().as_secs()>=delay{if let Some(v)=&t.view{if let Ok(core)=v.webview().cast::<ICoreWebView2_8>(){let mut audio=false.into();if core.IsDocumentPlayingAudio(&mut audio).is_ok()&&!audio.as_bool(){t.sleep=core.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_,_|Ok(())))).is_ok();}}}}}self.draw()},
5=>{SetFocus(self.e);SendMessageW(self.e,0xb1,0,-1);},
6|33=>{let url=if id==33{QUEUE.with(|q|q.borrow_mut().pop().unwrap_or_default())}else{String::new()};self.t.push(Tab::new(url));self.activate(self.t.len()-1)},
7=>send(h,100000+i),
8=>self.activate((i+1)%self.t.len()),
9=>self.menu(self.t.iter().enumerate().map(|(j,t)|(1000+j,t.title.clone())).collect()),
10=>self.traverse(false),11=>self.traverse(true),12=>{if self.t[i].page_id!=0{self.update_page()}else if let Some(v)=v{v.reload();}},
13=>send(h,6),
14=>{let u=self.t[i].url.clone();if web(&u)&&!self.private{if let Some(k)=self.fav.iter().position(|s|s==&u){self.fav.remove(k);}else{self.fav.push(u)}save(self.dir.join("favorites.json"),&self.fav);self.draw();}else{send(h,19)}},
15=>{let mut items=vec![(6,"Nueva pestaña    Ctrl+T"),(18,"Ventana privada"),(34,"Configuración"),(16,"Historial    Ctrl+H"),(17,"Descargas    Ctrl+J"),(36,"Privacidad"),(37,"Extensiones"),(35,"Acerca de Aero"),(19,"Favoritos"),(30,"Rendimiento    Shift+Esc"),(24,"Tema claro / oscuro"),(25,"Elegir buscador"),(60,"Buscar actualizaciones"),(61,"Historial de versiones"),(26,"Ahorro de memoria"),(20,"Pantalla completa    F11")];if v.is_some(){items.extend([(21,"Acercar"),(22,"Alejar"),(23,"Zoom original"),(27,"Herramientas de desarrollo"),(28,"Imprimir / PDF"),(29,"Hibernar pestaña…")])}items.push((99,"Salir"));self.menu(items.into_iter().map(|(k,s)|(k,s.into())).collect())},
16=>self.nav("aero://history".into()),19=>self.nav("aero://bookmarks".into()),
17=>self.nav("aero://downloads".into()),
34=>self.nav("aero://settings".into()),35=>self.nav("aero://about".into()),
36=>self.nav("aero://privacy".into()),37=>self.nav("aero://extensions".into()),
38=>self.page_command(),39=>self.update_page(),
18=>{std::process::Command::new(std::env::current_exe().unwrap()).arg("--private").spawn();},
20=>{self.full=!self.full;if self.full{GetWindowRect(h,&mut self.old);SetWindowLongW(h,GWL_STYLE,WS_POPUP as _);ShowWindow(h,SW_MAXIMIZE);}else{SetWindowLongW(h,GWL_STYLE,WS_OVERLAPPEDWINDOW as _);ShowWindow(h,SW_RESTORE);let r=self.old;MoveWindow(h,r.left,r.top,r.right-r.left,r.bottom-r.top,1);}self.layout()},
21..=23=>{let t=&mut self.t[i];t.zoom=match id{21=>(t.zoom+0.1).min(4.),22=>(t.zoom-0.1).max(0.3),_=>1.};if let Some(v)=&t.view{v.zoom(t.zoom);}},
24=>{self.dark=!self.dark;self.draw()},
25|26=>{let a=if id==25{vec!["Google","DuckDuckGo","Bing"]}else{vec!["Ultra ligero · 30 s","Equilibrado · 5 min","Rendimiento · 30 min","Automático según RAM"]};self.menu(a.iter().enumerate().map(|(k,s)|((if id==25{40}else{50})+k,s.to_string())).collect())},
27=>{if let Some(v)=v{v.webview().OpenDevToolsWindow();}},
28=>{if let Some(v)=v{v.evaluate_script("window.print()");}},
29=>{if MessageBoxW(h,w("Solo se conservará la dirección. Se perderán formularios y se pueden interrumpir descargas o llamadas. ¿Continuar?").as_ptr(),w("Hibernar").as_ptr(),MB_YESNO|MB_DEFBUTTON2)==IDYES{self.t[i].view=None;self.t[i].page_id=0;send(h,6)}},
30=>self.nav("aero://performance".into()),
31=>self.refresh(),
40..=42=>self.engine=id-40,50..=53=>self.mode=id-50,
60=>self.nav("aero://settings/update".into()),61=>self.nav("https://github.com/Tylerpro09/Aero-Updates/releases".into()),
98=>{self.persist();if !self.private && run_update("restart","",""){self.t.clear();DestroyWindow(h);}},
99=>{self.persist();if !self.private&&!std::env::args().any(|s|s=="--test"){updater("apply");}self.t.clear();DestroyWindow(h);},
300000.. =>{if let Some(u)=self.fav.get(id-300000){self.nav(u.clone())}},
200000.. =>{if let Some(u)=self.hist.get(id-200000){self.nav(u.clone())}},
100000.. =>{let j=id-100000;if j<self.t.len(){self.t.remove(j);if self.t.is_empty(){self.t.push(Tab::new(String::new()))}let next=(i-usize::from(j<i)).min(self.t.len()-1);self.i=next;self.activate(next);self.persist()}},
1000.. =>{if id-1000<self.t.len(){self.activate(id-1000)}},_=>()}
        if matches!(id,24|40..=42|50..=53) && self.t[self.i].page_id!=0 {self.update_page();}
        if matches!(id,24|40..=42|50..=53) && !self.private {
            fs::write(
                self.dir.join("settings"),
                [self.dark as u8, self.engine as u8, self.mode as u8],
            );
        }
    }
}
thread_local! {static QUEUE:std::cell::RefCell<Vec<String>>=Default::default();}

fn stats() -> String {
    unsafe {
        use windows_sys::Win32::System::{
            Diagnostics::ToolHelp::*, ProcessStatus::*, Threading::*,
        };
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return "Sin datos".into();
        }
        let mut e: PROCESSENTRY32W = zeroed();
        e.dwSize = size_of_val(&e) as _;
        let mut rows = vec![];
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            rows.push((e.th32ProcessID, e.th32ParentProcessID));
            ok = Process32NextW(snap, &mut e)
        }
        CloseHandle(snap);
        let mut ids = vec![std::process::id()];
        let mut j = 0;
        while j < ids.len() {
            for &(a, b) in &rows {
                if b == ids[j] && !ids.contains(&a) {
                    ids.push(a)
                }
            }
            j += 1
        }
        let mut total = 0;
        let mut count = 0;
        for &id in &ids {
            let p = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, id);
            if !p.is_null() {
                let mut m = zeroed();
                if K32GetProcessMemoryInfo(p, &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as _)
                    != 0
                {
                    total += m.WorkingSetSize;
                    count += 1
                }
                CloseHandle(p);
            }
        }
        format!(
            "Árbol de Aero · {} de {} procesos leídos\nSuma de memoria residente: {} MiB\nPuede contar páginas compartidas varias veces.",
            count,
            ids.len(),
            total / 1048576
        )
    }
}
include!("updater.rs");
fn main() {
    unsafe {
        let start = Instant::now();
        SetProcessDPIAware();
        let args: Vec<_> = std::env::args().skip(1).collect();
        let private = args.iter().any(|s| s == "--private");
        let health = args.iter().any(|s| s == "--aero-health");
        let test = health || args.iter().any(|s| s == "--test");
        let dir = if test {
            std::env::temp_dir().join("AeroTest19")
        } else if std::env::current_exe()
            .unwrap()
            .with_file_name("portable.flag")
            .exists()
        {
            std::env::current_exe().unwrap().with_file_name("Data")
        } else {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("AeroData")
        };
        fs::create_dir_all(&dir);
        let class = w("AeroDesktop");
        let inst = GetModuleHandleW(nil());
        let app_icon = |metric| {
            let pixels = GetSystemMetrics(metric);
            LoadImageW(inst,101usize as *const u16,IMAGE_ICON,pixels,pixels,LR_SHARED) as HICON
        };
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            hIcon: app_icon(SM_CXICON),
            hIconSm: app_icon(SM_CXSMICON),
            lpfnWndProc: Some(procwin),
            hInstance: inst,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(nil(), IDC_ARROW),
            ..zeroed()
        };
        RegisterClassExW(&wc);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            w(if private { "Aero  ·  Privado" } else { "Aero" }).as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1100,
            700,
            nil(),
            nil(),
            inst,
            nil(),
        );
        if h.is_null() {
            return;
        }
        let font = |name: &str, n: i32| {
            CreateFontW(-n, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w(name).as_ptr())
        };
        let f = font("Segoe UI Variable", 16);
        let e = CreateWindowExW(
            0,
            w("EDIT").as_ptr(),
            w("").as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            0,
            0,
            200,
            24,
            h,
            nil(),
            inst,
            nil(),
        );
        SendMessageW(e, WM_SETFONT, f as _, 1);
        let mut tabs: Vec<_> = if private || test {
            vec![]
        } else {
            read(dir.join("session.json"))
                .into_iter()
                .map(Tab::new)
                .collect()
        };
        if let Some(u) = args.iter().find(|s| web(s)||pages::route(s).is_some()) {
            tabs.insert(0, Tab::new(u.clone()))
        }
        if tabs.is_empty() {
            tabs.push(Tab::new(String::new()))
        }
        let cfg = fs::read(dir.join("settings")).unwrap_or_default();
        let mut app = App {
            h,
            e,
            t: tabs,
            i: 0,
            private,
            ctx: WebContext::new(Some(dir.join(if private { "Private" } else { "Web" }))),
            fav: if private {
                vec![]
            } else {
                read(dir.join("favorites.json"))
            },
            hist: if private {
                vec![]
            } else {
                read(dir.join("history.json"))
            },
            dir,
            dark: private || cfg.first() == Some(&1),
            engine: *cfg.get(1).unwrap_or(&0) as usize % 3,
            mode: *cfg.get(2).unwrap_or(&3) as usize % 4,
            full: false,
            old: zeroed(),
            hits: vec![],
            font: f,
            icon: font("Segoe MDL2 Assets", 17),
            start,
        };
        if !health {
            ShowWindow(h, if test { SW_SHOWNOACTIVATE } else { SW_SHOW });
        }
        SetTimer(h, 1, 10000, None);
        if test && !health {
            SetTimer(h, 2, 8000, None);
            fs::write(
                "test.log",
                format!("Window {:?} {:?}", start.elapsed(), stats()),
            );
        }
        app.activate(0);
        if !private && !test {
            telemetry::start(h,&app.dir);
            telemetry::tabs(app.t.len());
        }
        if health {
            if !e.is_null() && !app.hits.is_empty() {
                let out = std::env::current_exe()
                    .unwrap()
                    .with_file_name("AeroUpdate")
                    .join("pending/health.ok");
                fs::write(out, env!("CARGO_PKG_VERSION")).unwrap();
            }
            return;
        }
        if !test && !private {
            updater("auto");
            SetTimer(h, 77, 3600000, None);
        }

        if test {
            for u in args.iter().filter(|s| web(s)||pages::route(s).is_some()).skip(1) {
                app.t.push(Tab::new(u.clone()));
                app.activate(app.t.len() - 1);
            }
            SetTimer(h, 2, 9500, None);
        }
        app.page_command();
        let mut m = zeroed();
        while GetMessageW(&mut m, nil(), 0, 0) > 0 {
            if !private && !test { telemetry::tabs(app.t.len()); }
            if m.hwnd == h && m.message == WM_TIMER && m.wParam == 77 {
                updater("auto");
                continue;
            }
            if test && m.hwnd == h && m.message == WM_TIMER && m.wParam == 2 {
                app.refresh();
                let mut report = format!(
                    "{}\nViews {} {:?}",
                    fs::read_to_string("test.log").unwrap_or_default(),
                    app.t.len(),
                    stats()
                );
                for t in &app.t {
                    report += &format!("\n{} {} {}", t.view.is_some(), t.title, t.url)
                }
                for (x, y) in [
                    (1024, 600),
                    (1366, 768),
                    (1920, 1080),
                    (2560, 1440),
                    (3840, 2160),
                ] {
                    app.render(x, y, true);
                    MoveWindow(h, 0, 0, x, y, 1);
                    app.layout();
                    report += &format!("\n{x}x{y} client {:?}", app.size())
                }
                fs::write("test.log", report);
                send(h, 99);
                continue;
            }
            if m.hwnd == h && m.message == EVENT {
                app.action(m.wParam, m.lParam);
                continue;
            }
            if (m.hwnd == e || m.hwnd == h) && m.message == WM_KEYDOWN {
                let k = shortcut(m.wParam as _);
                if k > 0 {
                    send(h, k);
                    continue;
                }
                if m.hwnd == e && m.wParam == 13 {
                    let mut buf = vec![0; 8192];
                    let len = GetWindowTextW(e, buf.as_mut_ptr(), 8192);
                    app.nav(String::from_utf16_lossy(&buf[..len as usize]));
                    continue;
                }
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
#[test]
fn urls() {
    assert_eq!(resolve("example.com", 0), "https://example.com");
    assert_eq!(resolve("http://localhost:8080", 0), "http://localhost:8080");
}
#[test]
fn search() {
    assert!(resolve("hola mundo", 1).ends_with("hola+mundo"))
}
#[test]
fn schemes() {
    for s in [
        "javascript:alert(1)",
        "file:///C:/",
        "https://user:pass@example.org",
    ] {
        assert!(!web(s))
    }
}
