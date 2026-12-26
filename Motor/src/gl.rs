//! Limited canvas backend. Only constant clear/scissor commands are accepted.
use crate::media::Picture;
use std::{ffi::CStr, ptr::null_mut, sync::Arc};
use windows_sys::Win32::{
    Graphics::{Gdi::*, OpenGL::*},
    UI::WindowsAndMessaging::*,
};
#[derive(Debug, Clone)]
enum Op {
    Color([f32; 4]),
    Scissor([i32; 4]),
    Enabled(bool),
    Clear,
}
#[derive(Default)]
pub struct Canvas {
    pub id: String,
    ops: Vec<Op>,
}
fn args<T: std::str::FromStr, const N: usize>(s: &str) -> Option<[T; N]> {
    s.split(',')
        .map(|v| v.trim().parse::<T>().ok())
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()
}
impl Canvas {
    pub fn scan(&mut self, source: &str) {
        let mut canvas = None;
        let mut context = None;
        for stmt in source.split(';').take(128) {
            let s = stmt.trim();
            let s = ["const ", "var ", "let "]
                .iter()
                .find_map(|p| s.strip_prefix(p))
                .unwrap_or(s);
            if let Some((name, value)) = s.split_once('=') {
                let v = value.trim();
                if let Some(id) = v
                    .strip_prefix("document.getElementById(")
                    .and_then(|s| s.strip_suffix(')'))
                {
                    self.id = id.trim().trim_matches(['\'', '"']).to_string();
                    canvas = Some(name.trim());
                    continue;
                }
                if let Some((obj, typ)) = v.split_once(".getContext(") {
                    if Some(obj) == canvas
                        && matches!(
                            typ.trim_end_matches(')').trim_matches(['\'', '"']),
                            "webgl" | "webgl2"
                        )
                    {
                        context = Some(name.trim())
                    }
                }
                continue;
            }
            let Some((obj, rest)) = s.split_once('.') else {
                continue;
            };
            if Some(obj) != context || self.ops.len() >= 64 {
                continue;
            }
            let Some((call, a)) = rest.strip_suffix(')').and_then(|x| x.split_once('(')) else {
                continue;
            };
            match call {
                "clearColor" => {
                    if let Some(v) = args::<f32, 4>(a) {
                        if v.iter().all(|x| x.is_finite()) {
                            self.ops.push(Op::Color(v))
                        }
                    }
                }
                "scissor" => {
                    if let Some(v) = args::<i32, 4>(a) {
                        if v.iter().all(|x| (0..=2048).contains(x)) {
                            self.ops.push(Op::Scissor(v))
                        }
                    }
                }
                "enable" | "disable" if a == format!("{obj}.SCISSOR_TEST") => {
                    self.ops.push(Op::Enabled(call == "enable"))
                }
                "clear" if a == format!("{obj}.COLOR_BUFFER_BIT") => self.ops.push(Op::Clear),
                _ => {}
            }
        }
    }
    pub fn draw(&mut self, id: &str, w: i32, h: i32) -> Option<(Arc<Picture>, String)> {
        if id.is_empty() || id != self.id || self.ops.is_empty() {
            return None;
        }
        let ops = std::mem::take(&mut self.ops);
        let (w, h) = (w.clamp(1, 1024), h.clamp(1, 768));
        unsafe {
            let window = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                null_mut(),
                WS_POPUP,
                0,
                0,
                w,
                h,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            if window.is_null() {
                return None;
            }
            let dc = GetDC(window);
            let result = (|| {
                let fmt = PIXELFORMATDESCRIPTOR {
                    nSize: std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16,
                    nVersion: 1,
                    dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
                    iPixelType: PFD_TYPE_RGBA,
                    cColorBits: 32,
                    ..std::mem::zeroed()
                };
                let index = ChoosePixelFormat(dc, &fmt);
                if index <= 0 || SetPixelFormat(dc, index, &fmt) == 0 {
                    return None;
                }
                let gl = wglCreateContext(dc);
                if gl.is_null() {
                    return None;
                }
                if wglMakeCurrent(dc, gl) == 0 {
                    wglDeleteContext(gl);
                    return None;
                }
                let p = glGetString(GL_RENDERER);
                let renderer = if p.is_null() {
                    String::new()
                } else {
                    CStr::from_ptr(p.cast()).to_string_lossy().into_owned()
                };
                glViewport(0, 0, w, h);
                glClearColor(0., 0., 0., 1.);
                glClear(GL_COLOR_BUFFER_BIT);
                for op in ops {
                    match op {
                        Op::Color([a, b, c, d]) => glClearColor(a, b, c, d),
                        Op::Scissor([x, y, w, h]) => glScissor(x, y, w, h),
                        Op::Enabled(true) => glEnable(GL_SCISSOR_TEST),
                        Op::Enabled(false) => glDisable(GL_SCISSOR_TEST),
                        Op::Clear => glClear(GL_COLOR_BUFFER_BIT),
                    }
                }
                let mut raw = vec![0u8; (w * h * 4) as usize];
                glReadPixels(
                    0,
                    0,
                    w,
                    h,
                    GL_RGBA,
                    GL_UNSIGNED_BYTE,
                    raw.as_mut_ptr().cast(),
                );
                let ok = glGetError() == GL_NO_ERROR;
                wglMakeCurrent(null_mut(), null_mut());
                wglDeleteContext(gl);
                if !ok {
                    return None;
                }
                let mut pixels = Vec::with_capacity(raw.len());
                for row in raw.chunks_exact((w * 4) as usize).rev() {
                    for p in row.chunks_exact(4) {
                        pixels.extend_from_slice(&[p[2], p[1], p[0], 255]);
                    }
                }
                Some((Arc::new(Picture { w, h, pixels }), renderer))
            })();
            ReleaseDC(window, dc);
            DestroyWindow(window);
            result
        }
    }
}
#[test]
fn canvas_pixels() {
    let mut gl = Canvas::default();
    gl.scan("const c=document.getElementById('x');const g=c.getContext('webgl');g.clearColor(1,0,0,1);g.clear(g.COLOR_BUFFER_BIT);g.enable(g.SCISSOR_TEST);g.scissor(0,0,4,4);g.clearColor(0,1,0,1);g.clear(g.COLOR_BUFFER_BIT);");
    let (img, driver) = gl.draw("x", 16, 16).unwrap();
    println!("GL_RENDERER {driver}");
    assert_eq!(&img.pixels[..3], &[0, 0, 255]);
    assert_eq!(&img.pixels[960..963], &[0, 255, 0]);
}
