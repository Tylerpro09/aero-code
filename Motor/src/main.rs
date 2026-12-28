#![windows_subsystem = "windows"]
mod css;
mod engine;
mod gl;
mod layout;
mod media;
mod net;
mod player;
mod profile;
mod badge;
mod scripts;
mod tabs;
use engine::{parse, Item};
use layout::Layout;
use std::{
    cell::RefCell,
    mem::zeroed,
    ptr::null_mut,
    sync::mpsc::{channel, Receiver},
    time::Instant,
};
use url::Url;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
const HOME: &str = "aero://inicio";
const LANDING: &str = r#"<style>h1{color:#15685e;font-size:40px}.sub{color:#385571}.badge{background-color:#d1f5e6;color:#135747;font-weight:bold}h2{color:#193550}</style>
<p class="badge">AERO  /  MOTOR  0.3 DEV</p><h1>¿Qué quieres leer?</h1><p class="sub">Escribe una dirección o busca en la web desde la barra superior.</p>
<h2>Lectura rápida</h2><p><a href="https://example.org/">Página de ejemplo</a>   <a href="https://www.rfc-editor.org/rfc/rfc9110.html">Guía de HTTP</a>   <a href="https://es.wikipedia.org/wiki/Internet">Internet en Wikipedia</a></p>
<h2>Atajos</h2><p><b>Ctrl + T</b> abre otra pestaña. <b>Ctrl + Tab</b> cambia de pestaña. <b>Ctrl + W</b> la cierra.</p>
<p><b>Ctrl + L</b> selecciona la dirección. <b>F5</b> recarga la página.</p>
<p><b>Ctrl + D</b> guarda un favorito. <b>Ctrl + B</b> abre favoritos. <b>Ctrl + H</b> abre el historial.</p>
 <h2>Compatibilidad experimental</h2><p id="demo">Probando operaciones de texto…</p><script>const tipos=2+2;document.getElementById('demo').textContent='Formatos de imagen disponibles: '+tipos;</script>
<p>PNG, JPEG, GIF y WebP. Se muestran fotogramas estáticos. Solo se admiten algunas expresiones y asignaciones de texto de JavaScript. Evita sitios que requieran iniciar sesión.</p>"#;
type Reply = (String, Vec<Item>, u128, u128, String, Vec<String>);
struct Saved {
    items: Vec<Item>,
    url: String,
    scroll: i32,
    history: Vec<String>,
    future: Vec<String>,
    assets: Option<Receiver<Vec<Item>>>,
}
fn assets(url: String, body: String, links: Vec<String>) -> Option<Vec<Item>> {
    let base = Url::parse(&url).ok()?;
    let mut css = String::new();
    for link in links {
        if let Some(raw) = net::resource(&base, &link) {
            if raw.len() < 262144 {
                css.push_str(&String::from_utf8_lossy(&raw));
                css.push('\n')
            }
        }
    }
    let mut items = engine::document(&body, &css).0;
    let mut seen = std::collections::HashMap::new();
    let mut bytes = 0;
    for item in &mut items {
        if let Item::Image { src, pic, .. } = item {
            if src.is_empty() {
                continue;
            }
            if seen.len() >= 10 || bytes >= 12 * 1024 * 1024 {
                break;
            }
            *pic = seen
                .entry(src.clone())
                .or_insert_with(|| {
                    let p = media::picture(src, &base);
                    if let Some(im) = &p {
                        bytes += im.pixels.len()
                    }
                    p
                })
                .clone();
        }
    }
    Some(items)
}
struct App {
    icons: Vec<tabs::Icon>,
    form: Option<(Url, String)>,
    player: Option<player::Player>,
    clip: Option<Receiver<Result<player::Clip, String>>>,
    tabs: Vec<Option<Saved>>,
    active: usize,
    future: Vec<String>,
    assets: Option<Receiver<Vec<Item>>>,
    edit: HWND,
    bar: HWND,
    items: Vec<Item>,
    layout: Layout,
    url: String,
    scroll: i32,
    history: Vec<String>,
    job: Option<Receiver<Reply>>,
    timing: Option<(Instant, u128, u128)>,
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
unsafe fn label(h: HWND, t: &str) {
    SetWindowTextW(h, wide(t).as_ptr());
}
fn load(address: String) -> Reply {
    let now = Instant::now();
    let (addr, body) = if address == "aero://favorites" || address == "aero://history" {
        let fav = address.ends_with("favorites");
        (address, profile::page(fav))
    } else if address == HOME {
        (address, LANDING.to_owned())
    } else {
        match Url::parse(&address)
            .map_err(|e| e.to_string())
            .and_then(|u| net::fetch(&u))
        {
            Ok(v) => v,
            Err(e) => {
                return (
                    address,
                    parse(&format!("<h2>No se pudo abrir la página</h2><p>{e}</p>")),
                    now.elapsed().as_millis(),
                    0,
                    String::new(),
                    vec![],
                )
            }
        }
    };
    let ms = now.elapsed().as_millis();
    let start = Instant::now();
    let (items, links) = engine::document(&body, "");
    (addr, items, ms, start.elapsed().as_micros(), body, links)
}
impl App {
    unsafe fn tabs_ui(&self, h: HWND) {
        let title = format!(
            "{} · Aero Dev 0.3   ·   Pestaña {} de {}   ·   {}",
            profile::name(),
            self.active + 1,
            self.tabs.len(),
            self.url.chars().take(90).collect::<String>()
        );
        label(h, &title);
        label(
            GetDlgItem(h, 7),
            &format!("{} / {}  ›", self.active + 1, self.tabs.len()),
        );
    }
    unsafe fn switch(&mut self, h: HWND, id: usize) {
        if self.job.is_some() {
            return;
        }
        if id == 6 && self.tabs.len() >= 24 {
            label(self.bar, "Máximo de 24 pestañas");
            return;
        }
        if id == 8 && self.tabs.len() == 1 {
            PostMessageW(h, WM_CLOSE, 0, 0);
            return;
        }
        if id == 7 && self.tabs.len() == 1 {
            return;
        }
        self.player = None;
        self.clip = None;
        self.form = None;
        let old = Saved {
            url: std::mem::take(&mut self.url),
            items: std::mem::take(&mut self.items),
            history: std::mem::take(&mut self.history),
            future: std::mem::take(&mut self.future),
            scroll: self.scroll,
            assets: self.assets.take(),
        };
        self.tabs[self.active] = Some(old);
        self.timing = None;
        self.layout = Layout::default();
        match id {
            6 => {
                self.active = self.tabs.len();
                self.tabs.push(None);
                self.icons.push(Default::default());
                self.go(h, HOME.into(), false);
            }
            100..=123 => self.active = id - 100,
            7 => self.active = (self.active + 1) % self.tabs.len(),
            8 => {
                self.icons.remove(self.active);
                self.tabs.remove(self.active);
                self.active = self.active.min(self.tabs.len() - 1)
            }
            _ => {}
        }
        if let Some(tab) = self.tabs[self.active].take() {
            self.items = tab.items;
            self.url = tab.url;
            self.history = tab.history;
            self.future = tab.future;
            self.scroll = tab.scroll;
            self.assets = tab.assets;
            label(self.edit, &self.url);
            label(self.bar, "Pestaña recuperada");
            self.receive_assets(h);
        }
        self.tabs_ui(h);
        InvalidateRect(h, null_mut(), 1);
    }
    unsafe fn receive_assets(&mut self, h: HWND) {
        if let Some(Ok(items)) = self.assets.as_ref().map(|rx| rx.try_recv()) {
            self.items = items;
            self.layout = Layout::default();
            self.assets = None;
            InvalidateRect(h, null_mut(), 1);
        }
    }

    unsafe fn go(&mut self, h: HWND, mut u: String, record: bool) {
        self.form = None;
        u = u.trim().to_owned();
        if matches!(
            u.as_str(),
            "aero://profiles"
                | "aero://settings/profiles"
                | "aero://settings/profile"
                | "aero://settings/importData"
                | "aero://settings/sync"
        ) {
            if profile::temporary() {
                label(self.bar, "Los perfiles no están disponibles en modo temporal")
            } else {
                profile::manager(&u)
            }
            return;
        }
        if u.is_empty() {
            u = HOME.into()
        } else if !u.contains("://") {
            if u.contains(char::is_whitespace)
                || (!u.contains('.') && !u.contains(':') && u != "localhost")
            {
                let mut search = Url::parse(match profile::val("SEARCH").as_str() {
                    "Google" => "https://www.google.com/search",
                    "Bing" => "https://www.bing.com/search",
                    _ => "https://html.duckduckgo.com/html/",
                })
                .unwrap();
                search.query_pairs_mut().append_pair("q", &u);
                u = search.to_string()
            } else {
                u = format!("https://{u}")
            }
        }
        if !matches!(u.as_str(), HOME | "aero://history" | "aero://favorites")
            && !Url::parse(&u).is_ok_and(|u| net::valid(&u))
        {
            label(self.bar, "Dirección no admitida");
            return;
        }
        if self.job.is_some() {
            label(self.bar, "Descarga en curso…");
            return;
        }
        if record && !self.url.is_empty() && self.url != u {
            self.future.clear();
            self.history.push(self.url.clone())
        }
        label(self.edit, &u);
        label(self.bar, "Cargando…");
        self.timing = Some((Instant::now(), 0, 0));
        self.player = None;
        self.clip = None;
        self.assets = None;
        self.items.clear();
        self.layout = Layout::default();
        self.scroll = 0;
        let (tx, rx) = channel();
        self.job = Some(rx);
        let handle = h as usize;
        std::thread::spawn(move || {
            let _ = tx.send(load(u));
            PostMessageW(handle as HWND, WM_APP + 1, 0, 0);
        });
        InvalidateRect(h, null_mut(), 1);
    }
    unsafe fn paint(&mut self, h: HWND) {
        let mut ps = zeroed();
        let dc = BeginPaint(h, &mut ps);
        let mut r = zeroed();
        GetClientRect(h, &mut r);
        if self.layout.width != r.right {
            self.layout.reflow(dc, &self.items, r.right);
        }
        self.scroll = self
            .scroll
            .clamp(0, (self.layout.height + 134 - r.bottom).max(0));
        tabs::paint(dc, r.right, self.active, &self.icons);
        IntersectClipRect(dc, 0, 134, r.right, r.bottom);
        if profile::dark() {
            let brush = CreateSolidBrush(0x241c16);
            FillRect(dc, &r, brush);
            DeleteObject(brush);
        }
        self.layout.draw(dc, self.scroll, r.bottom);
        EndPaint(h, &ps);
        if self.job.is_none() {
            if let Some((start, ms, us)) = self.timing.take() {
                label(self.bar,&format!("   Lectura    ·    Descarga {ms} ms    ·    HTML {us} µs    ·    Primer dibujo {} ms",start.elapsed().as_millis()))
            }
        }
    }
    unsafe fn command(&mut self, h: HWND, id: usize) {
        match id {
            16 => {
                let menu = CreatePopupMenu();
                if menu.is_null() { return; }
                for (id,title) in [(6,"Nueva pestaña"),(13,"Favoritos"),(14,"Historial"),(12,"Tú y Aero")] {
                    AppendMenuW(menu, MF_STRING, id, wide(title).as_ptr());
                }
                let mut rect = zeroed();
                GetWindowRect(GetDlgItem(h, 16), &mut rect);
                let id=TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTALIGN, rect.right, rect.bottom, 0, h, null_mut());
                DestroyMenu(menu);
                if id>0 { PostMessageW(h,WM_COMMAND,id as usize,0); }
            }
            12 => {
                if profile::temporary() {
                    label(
                        self.bar,
                        "Sesión temporal · sin acceso a perfiles guardados",
                    )
                } else {
                    profile::manager("quick")
                }
            }
            13 => self.go(h, "aero://favorites".into(), true),
            14 => self.go(h, "aero://history".into(), true),
            15 => {
                if profile::val("MODE") == "normal" && self.url.starts_with("http") {
                    label(
                        self.bar,
                        if profile::record("favorites.bin", &self.url).is_ok() {
                            "Favorito guardado"
                        } else {
                            "No se pudo guardar"
                        },
                    )
                } else {
                    label(
                        self.bar,
                        "Abre una página en un perfil local para guardar favoritos",
                    )
                }
            }
            10 => {
                if let Some(p) = &self.player {
                    label(self.bar, &p.toggle().unwrap_or_else(|e| e))
                }
            }
            11 => {
                if self.form.take().is_some() {
                    label(self.edit, &self.url);
                }
                self.player = None;
                self.clip = None;
                label(self.bar, "Detenido")
            }
            1 if self.job.is_none() => {
                if let Some(u) = self.history.pop() {
                    self.future.push(self.url.clone());
                    self.go(h, u, false)
                }
            }
            6..=8 => self.switch(h, id),
            9 if self.job.is_none() => {
                if let Some(u) = self.future.pop() {
                    self.history.push(self.url.clone());
                    self.go(h, u, false)
                }
            }
            2 => self.go(h, HOME.into(), true),
            3 => {
                let mut buf = [0; 8192];
                let n = GetWindowTextW(self.edit, buf.as_mut_ptr(), 8192);
                let value = String::from_utf16_lossy(&buf[..n as usize]);
                if let Some((mut url, key)) = self.form.take() {
                    url.query_pairs_mut().append_pair(&key, &value);
                    self.go(h, url.into(), true)
                } else {
                    self.go(h, value, true)
                }
            }
            _ => {}
        }
    }
}
unsafe extern "system" fn window(h: HWND, m: u32, a: usize, b: isize) -> isize {
    if m == WM_APP + 18 {
        badge::reload(h);
        return 0;
    }
    if m == WM_DRAWITEM && a == 12 && b != 0 {
        let item = &*(b as *const windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT);
        let dc = item.hDC;
        let mut r = item.rcItem;
        if badge::draw(dc,&r) { return 1; }
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, 0xffffff);
        let mut name = wide(
            &profile::name()
                .chars()
                .take(1)
                .collect::<String>()
                .to_uppercase(),
        );
        DrawTextW(
            dc,
            name.as_mut_ptr(),
            -1,
            &mut r,
            DT_SINGLELINE | DT_CENTER | DT_VCENTER,
        );
        return 1;
    }
    if m == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    let handled = APP.with(|cell| {
        let Ok(mut data) = cell.try_borrow_mut() else {
            return false;
        };
        let Some(app) = data.as_mut() else {
            return false;
        };
        match m {
            k if k == WM_APP + 3 => {
                if let Some(Ok(result)) = app.clip.as_ref().map(|rx| rx.try_recv()) {
                    app.clip = None;
                    match result.and_then(player::Player::play) {
                        Ok(p) => {
                            app.player = Some(p);
                            label(app.bar, "Reproduciendo · F8 pausa · Esc detiene")
                        }
                        Err(err) => label(app.bar, &err),
                    }
                }
            }
            k if k==WM_APP+4=>{for icon in &mut app.icons{icon.receive()}InvalidateRect(h,null_mut(),1);},WM_PAINT => app.paint(h),
            WM_SIZE => {
                let w = (b as i32 & 65535).max(300);
                MoveWindow(app.edit, 148, 14, (w - 350).max(24), 31, 1);
                MoveWindow(GetDlgItem(h, 16), w - 44, 12, 34, 36, 1);
                MoveWindow(GetDlgItem(h, 12), w - 86, 12, 36, 36, 1);
                MoveWindow(GetDlgItem(h, 15), w - 130, 12, 40, 34, 1);
                MoveWindow(GetDlgItem(h, 3), w - 192, 12, 56, 34, 1);
                MoveWindow(app.bar, 235, 58, (w - 244).max(0), 26, 1);
                for (id, x, ww) in [(6, 12, 40), (7, 55, 75), (8, 133, 40), (9, 176, 54)] {
                    MoveWindow(GetDlgItem(h, id), x, 52, ww, 32, 1);
                }
                InvalidateRect(h, null_mut(), 1);
            }
            WM_COMMAND => app.command(h, a & 65535),
            WM_MOUSEWHEEL => {
                app.scroll -= (a as isize >> 16) as i16 as i32;
                InvalidateRect(h, null_mut(), 1);
            }
            WM_LBUTTONUP => {
                let x = b as i16 as i32;
                let py=(b>>16) as i16 as i32;
 if py<134{if py>=94{let mut r=zeroed();GetClientRect(h,&mut r);let(start,w)=tabs::bounds(r.right,app.active,app.tabs.len());let idx=start+(x.max(0)/w) as usize;if idx<app.tabs.len()&&idx!=app.active{app.switch(h,100+idx)}}return true}
 let y=py-134+app.scroll;
                if let Some(i) = app
                    .layout
                    .words
                    .iter()
                    .find(|w| x >= w.x && x < w.x + w.w && y >= w.y && y < w.y + w.h)
                    .and_then(|w| w.link)
                {
                    if engine::click(&mut app.items,i){app.layout=Layout::default();InvalidateRect(h,null_mut(),1);return true}
 if let Item::Text(_, s) = &app.items[i] {
                        if let Some((action,key))=&s.form{
 if let Ok(base)=Url::parse(&app.url){if let Ok(url)=base.join(action){if net::valid(&url)&&url.origin()==base.origin(){
 app.form=Some((url,key.clone()));label(app.edit,"");label(app.bar,"Formulario GET · escribe arriba y pulsa Enter. Esc cancela.");SetFocus(app.edit);return true;
 }}}
 label(app.bar,"Formulario externo no permitido");return true;
 }
 if let Some(path) = s.clip.clone() {
                            let base = app.url.clone();
                            let (tx, rx) = channel();
                            app.clip = Some(rx);
                            app.player = None;
                            let id = h as usize;
                            label(app.bar, "Cargando multimedia…");
                            std::thread::spawn(move || {
                                if tx.send(player::download(&base, &path)).is_ok() {
                                    PostMessageW(id as HWND, WM_APP + 3, 0, 0);
                                }
                            });
                            return true;
                        }
                        if let Some(u) = s
                            .href
                            .as_ref()
                            .and_then(|v| Url::parse(&app.url).ok()?.join(v).ok())
                            .filter(net::valid)
                        {
                            app.go(h, u.to_string(), true)
                        }
                    }
                }
            }
            k if k == WM_APP + 2 => app.receive_assets(h),
            k if k == WM_APP + 1 => {
                if let Some(Ok((url, items, ms, us, body, links))) =
                    app.job.take().map(|r| r.try_recv())
                {
                    let mut links=links;let icon=links.iter().position(|s|s.starts_with("favicon:")).map(|i|links.remove(i)[8..].to_owned());
 app.icons[app.active]=tabs::Icon::start(&url,icon,h as usize);app.url=url;
                    if profile::record("history.bin", &app.url).is_err() {
                        label(app.bar, "Error al guardar el historial");
                    }
                    label(app.edit, &app.url);
                    app.items = items;
                    app.tabs_ui(h);
                    if !links.is_empty()
                        || app.items.iter().any(|it| matches!(it, Item::Image {src,..} if !src.is_empty()))
                    {
                        let addr = app.url.clone();
                        let (handle, (tx, rx)) = (h as usize, channel());
                        app.assets = Some(rx);
                        std::thread::spawn(move || {
                            if let Some(items) = assets(addr, body, links) {
                                if tx.send(items).is_ok() {
                                    PostMessageW(handle as HWND, WM_APP + 2, 0, 0);
                                }
                            }
                        });
                    }
                    app.layout = Layout::default();
                    if let Some(t) = &mut app.timing {
                        t.1 = ms;
                        t.2 = us
                    }
                    InvalidateRect(h, null_mut(), 1);
                }
            }
            _ => return false,
        };
        true
    });
    if handled {
        0
    } else {
        DefWindowProcW(h, m, a, b)
    }
}
unsafe fn child(h: HWND, k: &str, t: &str, id: usize, x: i32, w: i32, flags: u32) -> HWND {
    let c = CreateWindowExW(
        0,
        wide(k).as_ptr(),
        wide(t).as_ptr(),
        WS_VISIBLE | WS_CHILD | flags,
        x,
        12,
        w,
        34,
        h,
        id as _,
        GetModuleHandleW(null_mut()),
        null_mut(),
    );
    SendMessageW(c, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as usize, 1);
    c
}
fn main() {
    let Ok(_lock) = profile::init() else {
        unsafe {
            MessageBoxW(
                null_mut(),
                wide("Perfil ocupado o no disponible").as_ptr(),
                wide("Aero").as_ptr(),
                MB_ICONWARNING,
            );
        }
        return;
    };
    unsafe {
        SetProcessDPIAware();
        let name = wide("AeroNative26");
        let instance = GetModuleHandleW(null_mut());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window),
            hIcon: LoadIconW(instance, 101usize as *const u16),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetStockObject(WHITE_BRUSH) as _,
            lpszClassName: name.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            0,
            name.as_ptr(),
            wide("Aero Motor · Vista experimental").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1080,
            740,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if h.is_null() {
            return;
        }
        child(h, "BUTTON", "Atrás", 1, 12, 62, 0);
        child(h, "BUTTON", "Inicio", 2, 80, 62, 0);
        child(h, "BUTTON", "Ir", 3, 950, 56, 0);
        for (id, name) in [(6, "+"), (7, "1 / 1"), (8, "×"), (9, "→")] {
            child(h, "BUTTON", name, id, 0, 42, 0);
        }
        let icon = child(
            h,
            "BUTTON",
            &profile::name().chars().take(1).collect::<String>(),
            12,
            920,
            36,
            BS_OWNERDRAW as u32,
        );
        let _ = icon;
        child(h, "BUTTON", "⋮", 16, 970, 34, 0);
        badge::attach(h);
        child(h, "BUTTON", "☆", 15, 860, 40, 0);
        let edit = child(
            h,
            "EDIT",
            "",
            4,
            148,
            800,
            WS_BORDER | ES_AUTOHSCROLL as u32,
        );
        let bar = child(h, "STATIC", "", 5, 0, 860, 0);
        APP.with(|c| {
            *c.borrow_mut() = Some(App {
                icons: vec![tabs::Icon::default()],
                form: None,
                player: None,
                clip: None,
                edit,
                bar,
                tabs: vec![None],
                active: 0,
                future: Vec::new(),
                assets: None,
                items: vec![],
                layout: Layout::default(),
                url: String::new(),
                scroll: 0,
                history: vec![],
                job: None,
                timing: None,
            })
        });
        ShowWindow(h, SW_SHOW);
        let mut r = zeroed();
        GetClientRect(h, &mut r);
        SendMessageW(h, WM_SIZE, 0, r.right as isize);
        APP.with(|c| {
            c.borrow_mut().as_mut().unwrap().go(
                h,
                std::env::args()
                    .nth(1)
                    .or_else(|| std::env::var("AERO_DEV_URL").ok())
                    .unwrap_or(HOME.into()),
                false,
            )
        });
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN {
                if msg.wParam == 119 || msg.wParam == 27 {
                    SendMessageW(h, WM_COMMAND, if msg.wParam == 119 { 10 } else { 11 }, 0);
                    continue;
                }

                if GetKeyState(17) < 0 {
                    let id = match msg.wParam {
                        68 => 15,
                        72 => 14,
                        66 => 13,
                        84 => 6,
                        9 => 7,
                        87 => 8,
                        _ => 0,
                    };
                    if id != 0 {
                        SendMessageW(h, WM_COMMAND, id, 0);
                        continue;
                    }
                }
                if msg.wParam == 13 && msg.hwnd == edit {
                    SendMessageW(h, WM_COMMAND, 3, 0);
                    continue;
                }
                if msg.wParam == 76 && GetKeyState(17) < 0 {
                    SetFocus(edit);
                    SendMessageW(edit, 0xb1, 0, -1);
                    continue;
                }
                if msg.wParam == 116 {
                    SendMessageW(h, WM_COMMAND, 3, 0);
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
#[test]
fn home() {
    let (_, items, _, _, _, _) = load(HOME.into());
    assert!(items.len() > 8)
}
