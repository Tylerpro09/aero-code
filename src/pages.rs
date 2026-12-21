use super::*;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(1);
pub fn next_id() -> usize {
    NEXT.fetch_add(1, Ordering::Relaxed)
}
const PAGES: [(&str, &str); 15] = [
    ("newtab", "Nueva pestaña"),
    ("update","Actualizaciones"),
    ("settings", "Configuración"),
    ("history", "Historial"),
    ("downloads", "Descargas"),
    ("bookmarks", "Favoritos"),
    ("extensions", "Extensiones"),
    ("performance", "Rendimiento"),
    ("passwords", "Contraseñas"),
    ("privacy", "Privacidad"),
    ("flags", "Funciones experimentales"),
    ("version", "Versión"),
    ("about", "Acerca de Aero"),
    ("telemetry", "Telemetría"),
    ("tabs", "Pestañas"),
];
pub fn route(url: &str) -> Option<(&'static str, &'static str)> {
    let k = url.strip_prefix("aero://")?;
    let k = match k.strip_prefix("settings/") {
        Some(section @ ("update" | "privacy" | "passwords" | "performance" | "flags" | "telemetry")) => section,
        Some(_) => return None,
        None => k,
    };
    PAGES.iter().copied().find(|(p, _)| *p == k)
}
thread_local! {
 static EVENTS:RefCell<VecDeque<(usize,String)>>=RefCell::new(VecDeque::new());
 static FILES:RefCell<VecDeque<(String,bool)>>=RefCell::new(VecDeque::new());
}
pub fn receive(h: usize, id: usize, s: &str) {
    if s.len() > 16384 {
        return;
    }
    EVENTS.with(|q| {
        let mut q = q.borrow_mut();
        if q.len() < 32 {
            q.push_back((id, s.into()));
            unsafe { send(h as _, 38) }
        }
    })
}
pub fn download(h: usize, path: Option<PathBuf>, ok: bool) {
    let name = path
        .as_deref()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Descarga".into());
    FILES.with(|f| {
        let mut f = f.borrow_mut();
        f.push_front((name, ok));
        f.truncate(100);
    });
    unsafe { send(h as _, 39) }
}
fn option(dir: &PathBuf, name: &str) -> bool {
    fs::read(dir.join(name)).ok().as_deref() == Some(&[1])
}
pub unsafe fn password_setting(v: &WebView, dir: &PathBuf, private: bool) -> bool {
    if let Ok(cfg) = v
        .webview()
        .Settings()
        .and_then(|s| s.cast::<ICoreWebView2Settings4>())
    {
        return cfg
            .SetIsPasswordAutosaveEnabled(!private && option(dir, "password-save"))
            .is_ok();
    }
    false
}
impl App {
    pub(super) unsafe fn update_page(&mut self) {
        self.render_page(self.i);
    }
    unsafe fn render_page(&mut self, i: usize) {
        let Some((page, title)) = route(&self.t[i].url) else {
            return;
        };
        self.t[i].title = title.into();
        let Some(v) = self.t[i].view.as_ref() else {
            return;
        };
        let mut data = json!({"url":self.t[i].url,"settings":self.t[i].url=="aero://settings" || self.t[i].url.starts_with("aero://settings/"),"page":page,"title":title,"pages":PAGES,"version":env!("CARGO_PKG_VERSION"),"private":self.private,"dark":self.dark,"mode":self.mode,"engine":self.engine,"compact":option(&self.dir,"compact-pages"),"tabCount":self.t.len()});
        if matches!(page,"update"|"about"|"version") {
            data["updates"]=update_status();
        }
        match page {
            "history" if !self.private => data["items"] = json!(self.hist),
            "bookmarks" | "newtab" if !self.private => data["items"] = json!(self.fav),
            "downloads" if !self.private => data["files"] = FILES.with(|f| json!(*f.borrow())),
            "passwords" => {
                data["saving"] = json!(option(&self.dir, "password-save") && !self.private);
                data["supported"] = json!(
                    v.webview()
                        .Settings()
                        .and_then(|s| s.cast::<ICoreWebView2Settings4>())
                        .is_ok()
                );
            }
            "performance" => {
                data["memory"] = json!(memory());
                data["stats"] = json!(stats());
                data["sleeping"] = json!(self.t.iter().filter(|t| t.sleep).count());
                data["uptime"] = json!(self.start.elapsed().as_secs());
            }
            "tabs" => data["items"] = json!(self.t.iter().map(|t| &t.title).collect::<Vec<_>>()),
            _ => {}
        }
        v.evaluate_script(&format!("window.renderAero && window.renderAero({data})"));
        self.draw();
    }
    pub(super) unsafe fn page_command(&mut self) {
        while let Some((id, msg)) = EVENTS.with(|q| q.borrow_mut().pop_front()) {
            self.handle_event(id, msg)
        }
    }
    unsafe fn handle_event(&mut self, id: usize, msg: String) {
        if msg.contains("\"rendered\"") && std::env::args().any(|a| a == "--test") {
            if let Ok(o) = serde_json::from_str::<Value>(&msg) {
                if o["cmd"] == "rendered" {
                    if let Some(t) = self.t.iter_mut().find(|t| {
                        t.page_id == id && route(&t.url).map(|x| x.0) == o["page"].as_str()
                    }) {
                        t.title = format!("OK:{}", o["value"].as_u64().unwrap_or_default());
                    }
                    return;
                }
            }
        }
        if msg == r#"{"cmd":"ready"}"# {
            if let Some(j) = self.t.iter().position(|t| t.page_id == id) {
                self.render_page(j);
            }
            return;
        }
        if id == 0 || self.t[self.i].page_id != id {
            return;
        }
        let Some((page, _)) = route(&self.t[self.i].url) else {
            return;
        };
        let Ok(obj) = serde_json::from_str::<Value>(&msg) else {
            return;
        };
        let s = obj["value"].as_str().unwrap_or("");
        let idx = obj["value"].as_u64().unwrap_or(u64::MAX) as usize;
        let cmd = obj["cmd"].as_str().unwrap_or("");
        if cmd != "ready" && obj["page"].as_str() != Some(page) {
            return;
        }
        if page=="update" {
            if cmd=="poll" {
                if let Some(v)=&self.t[self.i].view {
                    v.evaluate_script(&format!("window.channelStatus?.({})",update_status()));
                }
                return
            }
            if !self.private {
                let state=update_json("state.json");
                let dispatched=match cmd {
                    "checkChannel" if CHANNELS.contains(&s)=>run_update("manual",s,""),
                    "installChannel" if state["phase"]=="available" && state["digest"]==s && s.len()==64=>{
                        let target=state["selected"].as_str().unwrap_or("");
                        if !CHANNELS.contains(&target){return}
                        let mut prompt=format!("Instalar Aero {} ({}) al reiniciar. Se guardará una copia de recuperación.",state["target"].as_str().unwrap_or(""),target);
                        if state["down"]==true {prompt.push_str("\nPuede ser una versión anterior. Se conservará una copia del perfil.")}
                        if state["legacy"]==true {prompt.push_str("\nEsta compilación no incluye el selector de canales y su actualizador solo consulta Stable. Para volver al selector tendrás que reinstalar la edición actual.")}
                        if MessageBoxW(self.h,w(&prompt).as_ptr(),w("Confirmar actualización").as_ptr(),MB_YESNO|MB_ICONWARNING|MB_DEFBUTTON2)!=IDYES{return}
                        run_update("install",target,s)
                    }
                    "preference" if matches!(s,"auto"|"background"|"restart"|"notify"|"metered")=>run_update("pref",s,""),
                    "cancelDownload" if state["phase"]=="download"=>run_update("cancel","",""),
                    "discard" =>run_update("discard","",""),
                    "restartNow" if state["pending"].as_str().is_some_and(|p|!p.is_empty())=>{send(self.h,98);return}
                    _=>true
                };
                if !dispatched {MessageBoxW(self.h,w("No se pudo iniciar el actualizador.").as_ptr(),w("Aero").as_ptr(),MB_ICONERROR);}
            }
        }
        match cmd {
            "ready" | "refresh" => {}
            "go" if route(s).is_some() => {
                self.nav(s.into());
                return;
            }
            "search" if page == "newtab" && !s.trim().is_empty() => {
                self.nav(s.trim().into());
                return;
            }
            "tab" if page == "tabs" && idx < self.t.len() => {
                self.activate(idx);
                return;
            }
            "open" if matches!(page, "history" | "bookmarks" | "newtab") && !self.private => {
                let list = if page == "history" {
                    &self.hist
                } else {
                    &self.fav
                };
                if let Some(url) = list.get(idx).filter(|s| web(s)) {
                    self.nav(url.clone());
                }
                return;
            }
            "remove" if matches!(page, "history" | "bookmarks") && !self.private => {
                let (list, file) = if page == "history" {
                    (&mut self.hist, "history.json")
                } else {
                    (&mut self.fav, "favorites.json")
                };
                if idx < list.len()
                    && MessageBoxW(
                        self.h,
                        w("¿Quitar esta entrada?").as_ptr(),
                        w("Aero").as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2,
                    ) == IDYES
                {
                    list.remove(idx);
                    save(self.dir.join(file), list)
                }
            }
            "folder" if page == "downloads" => {
                std::process::Command::new("explorer.exe")
                    .arg("shell:Downloads")
                    .spawn();
            }
            "downloads" if page == "downloads" => {
                if let Some(v) = self.t[self.i].view.as_ref() {
                    if let Ok(c) = v.webview().cast::<ICoreWebView2_9>() {
                        c.OpenDefaultDownloadDialog();
                    }
                }
            }
            "toggle" if matches!(page, "passwords" | "flags") && !self.private => {
                let k = if page == "flags" {
                    "compact-pages"
                } else {
                    "password-save"
                };
                if fs::write(self.dir.join(k), [(!option(&self.dir, k)) as u8]).is_err() {
                    MessageBoxW(
                        self.h,
                        w("No se pudo guardar el ajuste").as_ptr(),
                        w("Aero").as_ptr(),
                        0,
                    );
                    return;
                }
                if page == "passwords" {
                    for t in &self.t {
                        if let Some(v) = &t.view {
                            password_setting(v, &self.dir, false);
                        }
                    }
                }
            }
            "telemetry" if matches!(page, "privacy" | "telemetry") && !self.private => {
                telemetry::settings(
                    self.h,
                    &self.dir,
                    std::env::args().any(|a| a == "--test" || a == "--aero-health"),
                    false,
                )
            }
            "theme" if page == "settings" => send(self.h, 24),
            "engine" if page == "settings" && idx < 3 => send(self.h, 40 + idx),
            "mode" if matches!(page, "settings" | "performance") && idx < 4 => {
                send(self.h, 50 + idx)
            }
            "private" if page == "privacy" && !self.private => send(self.h, 18),
            "update" if matches!(page, "about" | "version") && !self.private => send(self.h, 60),
            "repo" if page == "about" => {
                self.nav("https://github.com/Tylerpro09/aero-code".into());
                return;
            }
            "releases" if matches!(page, "about" | "version") => send(self.h, 61),
            _ => return,
        }
        self.update_page();
    }
}
#[test]
fn only_known_routes() {
    for (page, _) in PAGES {
        assert!(route(&format!("aero://{page}")).is_some());
    }
    for bad in [
        "https://example.com",
        "aero://settings.evil",
        "aero://history?redirect",
        "javascript:alert(1)",
    ] {
        assert!(route(bad).is_none())
    }
}

#[test]
fn settings_routes_are_scoped() {
    for name in ["update","privacy","passwords","performance","flags","telemetry"] {
        assert_eq!(route(&format!("aero://settings/{name}")),route(&format!("aero://{name}")));
    }
    for bad in ["settings/newtab","settings/../privacy","settings.evil/privacy","settings/history"] {
        assert!(route(&format!("aero://{bad}")).is_none());
    }
}
