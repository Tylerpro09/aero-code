use super::*;
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::System::{Diagnostics::ToolHelp::*, ProcessStatus::*, Threading::*};
static TABS: AtomicUsize = AtomicUsize::new(0);
static STATE: Mutex<Option<State>> = Mutex::new(None);
static GENERATION: AtomicUsize = AtomicUsize::new(0);
struct State {
    period: u64,
    send: u64,
    memory: bool,
    cpu: bool,
    preview: String,
    last: u64,
}
pub fn tabs(n: usize) {
    TABS.store(n, Ordering::Relaxed);
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn config(s: &str) -> Option<State> {
    let v: serde_json::Value = serde_json::from_str(s).ok()?;
    let period = v["period"].as_u64()?;
    let send = v["send"].as_u64()?;
    let memory = v["memory"].as_bool()?;
    let cpu = v["cpu"].as_bool()?;
    if v["consent"] != 1
        || !(1..=3600).contains(&period)
        || !(300..=86400).contains(&send)
        || !(memory || cpu)
    {
        return None;
    }
    Some(State {
        period,
        send,
        memory,
        cpu,
        preview: String::new(),
        last: 0,
    })
}
pub unsafe fn start(h: HWND, dir: &PathBuf) {
    let path = dir.join("metrics.json");
    if !path.exists() {
        settings(h, dir, false, true);
    } else if let Some(c) = config(&fs::read_to_string(path).unwrap_or_default()) {
        enable(c)
    }
}
fn enable(c: State) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    *STATE.lock().unwrap() = Some(c);
    std::thread::spawn(move || run(generation));
}
unsafe fn ask(h: HWND, t: &str) -> bool {
    MessageBoxW(
        h,
        w(t).as_ptr(),
        w("Aero � Telemetr�a").as_ptr(),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
    ) == IDYES
}
pub unsafe fn settings(h: HWND, dir: &PathBuf, blocked: bool, first: bool) {
    let title = w("aero://telemetry");
    if blocked {
        MessageBoxW(
            h,
            w("Telemetr�a excluida en esta sesi�n.").as_ptr(),
            title.as_ptr(),
            MB_OK,
        );
        return;
    }
    let file = dir.join("metrics.json");
    let info = STATE.lock().unwrap().as_ref().map(|c| {
        format!(
            "Muestreo cada {} s. Env�o cada {} s. �ltimo env�o (Unix UTC): {}\n{}",
            c.period,
            c.send,
            if c.last == 0 {
                "pendiente".into()
            } else {
                c.last.to_string()
            },
            c.preview
        )
    });
    if let Some(info) = info {
        let answer=MessageBoxW(h,w(&format!("{info}\n\nS�: desactivar, cancelar pendientes y borrar datos locales.\nNo: exportar vista previa a metrics-export.txt en el perfil.\nCancelar: mantener configuraci�n.")).as_ptr(),title.as_ptr(),MB_YESNOCANCEL|MB_DEFBUTTON3);
        if answer == IDNO {
            let _ = fs::write(dir.join("metrics-export.txt"), info);
        }
        if answer != IDYES {
            return;
        }
        GENERATION.fetch_add(1, Ordering::SeqCst);
        *STATE.lock().unwrap() = None;
        let _ = fs::remove_file(dir.join("metrics-export.txt"));
        if fs::write(&file, b"{}").is_err() && fs::remove_file(&file).is_err() {
            MessageBoxW(
                h,
                w("No se pudo guardar la revocaci�n. Revisa los permisos de metrics.json.")
                    .as_ptr(),
                title.as_ptr(),
                MB_OK,
            );
        }
        return;
    }
    if first {
        let _ = fs::write(&file, b"{}");
    }
    if !ask(
        h,
        "Ayudar a mejorar Aero enviando estad�sticas an�nimas de rendimiento y estabilidad.\n\nEnv�o opcional por HTTPS a Aero Metrics (Render y Supabase). Informes individuales hasta 7 d�as. Incluye versi�n, intervalo de pesta�as e identificador aleatorio diario. Sin direcciones, historial ni inc�gnito. Puedes revocar desde aero://telemetry. �Configurar?",
    ) {
        return;
    }
    let mem = ask(h, "�Incluir memoria privada y residente del �rbol de Aero?");
    let cpu = ask(h, "�Incluir uso de CPU de Aero y procesos secundarios?");
    if !mem && !cpu {
        return;
    }
    let (period, send) = match MessageBoxW(
        h,
        w("S�: ultraligero (60 s / 24 h).\nNo: equilibrado (10 s / 6 h).\nCancelar: otros modos.")
            .as_ptr(),
        title.as_ptr(),
        MB_YESNOCANCEL | MB_DEFBUTTON3,
    ) {
        IDYES => (60, 86400),
        IDNO => (10, 21600),
        _ => {
            if ask(h, "�Activar modo avanzado (5 s / 1 h)?") {
                (5, 3600)
            } else {
                return;
            }
        }
    };
    let data = json!({"consent":1,"period":period,"send":send,"memory":mem,"cpu":cpu}).to_string();
    if fs::write(&file, &data).is_ok() {
        enable(config(&data).unwrap());
    }
}
unsafe fn read_tree() -> Option<(usize, usize, HashMap<u32, u64>)> {
    let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if snap == INVALID_HANDLE_VALUE {
        return None;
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

    let (mut private, mut resident, mut ticks) = (0, 0, HashMap::new());
    for id in ids {
        let p = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, id);
        if p.is_null() {
            return None;
        }
        let mut m: PROCESS_MEMORY_COUNTERS_EX = zeroed();
        let (mut a, mut b, mut k, mut u) = (zeroed(), zeroed(), zeroed(), zeroed());
        let good = K32GetProcessMemoryInfo(
            p,
            (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            size_of_val(&m) as u32,
        ) != 0
            && GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u) != 0;
        CloseHandle(p);
        if !good {
            return None;
        }
        private += m.PrivateUsage;
        resident += m.WorkingSetSize;
        let time = |x: FILETIME| ((x.dwHighDateTime as u64) << 32) + x.dwLowDateTime as u64;
        ticks.insert(id, time(k) + time(u));
    }
    Some((private, resident, ticks))
}
#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(h: usize, p: *mut u8, n: u32, flags: u32) -> i32;
}
fn token() -> Option<String> {
    let mut id = [0u8; 16];
    if unsafe { BCryptGenRandom(0, id.as_mut_ptr(), 16, 2) } != 0 {
        return None;
    }
    Some(format!("{:032x}", u128::from_le_bytes(id)))
}
fn send(body: &str, g: usize) -> bool {
    use windows_sys::Win32::Networking::WinHttp::*;
    struct Handle(*mut std::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }
    unsafe {
        let client = Handle(WinHttpOpen(
            w("AeroMetrics/1").as_ptr(),
            WINHTTP_ACCESS_TYPE_NO_PROXY,
            nil(),
            nil(),
            0,
        ));
        if client.0.is_null() || WinHttpSetTimeouts(client.0, 5000, 5000, 5000, 60000) == 0 {
            return false;
        }
        let conn = Handle(WinHttpConnect(
            client.0,
            w("aero-metrics-tylerpro09.onrender.com").as_ptr(),
            443,
            0,
        ));
        if conn.0.is_null() {
            return false;
        }
        let req = Handle(WinHttpOpenRequest(
            conn.0,
            w("POST").as_ptr(),
            w("/api/v1/telemetry").as_ptr(),
            nil(),
            nil(),
            nil(),
            WINHTTP_FLAG_SECURE,
        ));
        let flags: u32 =
            WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
        if req.0.is_null()
            || WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&flags as *const u32).cast(),
                4,
            ) == 0
            || GENERATION.load(Ordering::SeqCst) != g
        {
            return false;
        }
        let len = body.len() as u32;
        if WinHttpSendRequest(
            req.0,
            w("Content-Type: application/json").as_ptr(),
            u32::MAX,
            body.as_ptr().cast(),
            len,
            len,
            0,
        ) == 0
            || WinHttpReceiveResponse(req.0, nil()) == 0
        {
            return false;
        }
        let mut code = 0u32;
        let mut size = 4;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            nil(),
            (&mut code as *mut u32).cast(),
            &mut size,
            nil(),
        ) != 0
            && code == 200
    }
}
fn bucket(n: usize) -> usize {
    [1, 5, 10, 20, 50, 100, 500]
        .into_iter()
        .find(|&i| n <= i)
        .unwrap_or(501)
}
fn run(g: usize) {
    let Some(mut session) = token() else { return };
    let mut day = now() / 86400;
    let mut prev: Option<(Instant, HashMap<u32, u64>)> = None;
    let mut values: HashMap<&str, (f64, usize)> = HashMap::new();
    let mut due = Instant::now();
    let mut delay = 60;
    let mut bin = 0;
    loop {
        let (period, send_every, mem, cpu) = {
            let guard = STATE.lock().unwrap();
            let Some(c) = guard.as_ref() else { return };
            (c.period, c.send, c.memory, c.cpu)
        };
        std::thread::sleep(Duration::from_secs(period));
        if GENERATION.load(Ordering::SeqCst) != g {
            return;
        }
        let Some((p, r, times)) = (unsafe { read_tree() }) else {
            continue;
        };
        let n = bucket(TABS.load(Ordering::Relaxed));
        if day != now() / 86400 {
            day = now() / 86400;
            let Some(next) = token() else { return };
            session = next;
            values.clear();
            prev = None;
        }
        if n != bin {
            bin = n;
            values.clear();
            prev = None;
        }
        let mut add = |k, x| {
            let e = values.entry(k).or_default();
            e.1 += 1;
            e.0 += (x - e.0) / (e.1 as f64);
        };
        if mem {
            add("memory.private", p as f64 / 1048576.0);
            add("memory.resident", r as f64 / 1048576.0);
        }
        if cpu {
            if let Some((at, old)) = prev.take() {
                let delta: u64 = times
                    .iter()
                    .filter_map(|(i, t)| old.get(i).map(|v| t.saturating_sub(*v)))
                    .sum();
                let pct = delta as f64
                    / 100000.0
                    / at.elapsed().as_secs_f64()
                    / std::thread::available_parallelism().map_or(1, |x| x.get()) as f64;
                if pct <= 100.0 {
                    add("cpu.total", pct);
                }
            }
            prev = Some((Instant::now(), times));
        }
        if values.is_empty() {
            continue;
        }
        let mut metrics: HashMap<_, _> = values
            .iter()
            .map(|(k, v)| (*k, (v.0 * 100.0).round() / 100.0))
            .collect();
        let mut report=json!({"session":session,"version":env!("CARGO_PKG_VERSION"),"tabs":bin});
        if super::update_json("prefs.json")["share"]==true {
            let st=super::update_json("state.json");
            let channel=super::installed_build().0;
            if super::CHANNELS.contains(&channel) {
                report["channel"]=json!(channel);
                metrics.insert("update.participant",1.);
                if st["day"].as_u64()==Some(now()/86400) {
                    for (key,field) in [("update.success","successes"),("update.error","failures"),("update.switch","switches")] {
                        metrics.insert(key,st[field].as_f64().unwrap_or(0.).min(10000.));
                    }
                    if st["successes"].as_u64().unwrap_or(0)>0 {
                        metrics.insert("update.duration",st["duration"].as_f64().unwrap_or(0.).min(86400000.));
                    }
                }
            }
        }
        report["metrics"]=json!(metrics);
        let body=report.to_string();
        {
            let mut lock = STATE.lock().unwrap();
            if GENERATION.load(Ordering::SeqCst) != g {
                return;
            }
            if let Some(c) = lock.as_mut() {
                c.preview = body.clone();
            }
        }
        if due.elapsed().as_secs() >= send_every {
            if send(&body, g) {
                let mut lock = STATE.lock().unwrap();
                if GENERATION.load(Ordering::SeqCst) != g {
                    return;
                }
                if let Some(c) = lock.as_mut() {
                    c.last = now();
                }
                values.clear();
                due = Instant::now();
                delay = 60;
            } else {
                for _ in 0..delay {
                    std::thread::sleep(Duration::from_secs(1));
                    if GENERATION.load(Ordering::SeqCst) != g {
                        return;
                    }
                }
                delay = (delay * 2).min(3600);
            }
        }
    }
}
#[test]
fn consent() {
    assert!(config("{}").is_none());
    assert!(config(r#"{"consent":0,"period":1,"send":300,"cpu":true,"memory":true}"#).is_none());
    assert_eq!(bucket(17), 20);
    assert_ne!(token(), token());
}