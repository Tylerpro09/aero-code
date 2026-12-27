use crate::engine::{Item, Style};
use std::collections::HashMap;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};
#[derive(Default)]
pub struct Layout {
    pub words: Vec<Word>,
    pictures: Vec<(i32, i32, i32, i32, std::sync::Arc<crate::media::Picture>)>,
    pub height: i32,
    pub width: i32,
    fonts: HashMap<(i32, bool, bool, bool), HFONT>,
}
pub struct Word {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    font: HFONT,
    text: Vec<u16>,
    color: u32,
    bg: Option<u32>,
    pub link: Option<usize>,
}
impl Drop for Layout {
    fn drop(&mut self) {
        for f in self.fonts.values() {
            unsafe {
                DeleteObject(*f);
            }
        }
    }
}
impl Layout {
    unsafe fn font(&mut self, s: &Style) -> HFONT {
        *self
            .fonts
            .entry((s.size, s.bold, s.underline, s.italic))
            .or_insert_with(|| {
                CreateFontW(
                    -s.size,
                    0,
                    0,
                    0,
                    if s.bold { 650 } else { 400 },
                    s.italic as u32,
                    s.underline as u32,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    windows_sys::w!("Segoe UI"),
                )
            })
    }
    pub unsafe fn reflow(&mut self, dc: HDC, items: &[Item], width: i32) {
        self.width = width;
        self.words.clear();
        self.pictures.clear();
        let mut left = ((width - 940) / 2).max(24);
        let mut right = (width - left).max(left + 80);
        let (mut x, mut y, mut line, mut gap) = (left, 24, 0, 0);
        let orig = GetCurrentObject(dc, OBJ_FONT as u32);
        let (outer, edge) = (left, right);
        let (mut top, mut bottom, mut gutter, mut cell, mut cols, mut nth) = (0, 0, 0, 0, 1, 0);
        for (i, item) in items.iter().enumerate() {
            match item {
                Item::Row(n, g) => {
                    top = y + line + gap;
                    bottom = top;
                    gutter = *g;
                    cols = (*n as i32)
                        .min(((edge - outer + gutter) / (90 + gutter)).max(1))
                        .max(1);
                    cell = (edge - outer + gutter) / cols;
                    nth = 0;
                    x = outer;
                    y = top;
                    line = 0;
                    gap = 0;
                }
                Item::Cell => {
                    bottom = bottom.max(y + line);
                    if nth > 0 && nth % cols == 0 {
                        top = bottom + gutter;
                    }
                    left = outer + nth % cols * cell;
                    right = left + (cell - gutter).max(10);
                    x = left;
                    y = top;
                    line = 0;
                    gap = 0;
                    nth += 1;
                }
                Item::EndRow => {
                    left = outer;
                    right = edge;
                    x = left;
                    y = bottom.max(y + line);
                    line = 0;
                    gap = 10;
                }
                Item::Break(m) => {
                    if line > 0 {
                        y += line;
                        line = 0;
                    }
                    gap = gap.max(*m);
                    x = left;
                }
                Item::Image {
                    pic, width, alt, ..
                } => {
                    y += line + gap;
                    line = 0;
                    gap = 8;
                    x = left;
                    if let Some(p) = pic {
                        let w = if *width == 0 { p.w } else { *width }
                            .min(right - left)
                            .min(p.w * 2)
                            .max(1);
                        let h = (w * p.h / p.w).max(1);
                        self.pictures.push((left, y, w, h, p.clone()));
                        y += h
                    } else if !alt.is_empty() {
                        let font = self.font(&Style {
                            size: 16,
                            ..Default::default()
                        });
                        self.words.push(Word {
                            x,
                            y,
                            w: right - left,
                            h: 20,
                            font,
                            text: alt.encode_utf16().collect(),
                            color: 0x785b44,
                            bg: None,
                            link: None,
                        });
                        y += 24
                    }
                }
                Item::Text(text, s) => {
                    let font = self.font(s);
                    SelectObject(dc, font);
                    let mut sz: SIZE = std::mem::zeroed();
                    for word in text.split_whitespace() {
                        if self.words.len() >= 60000 {
                            break;
                        }
                        y += gap;
                        gap = 0;
                        let mut value: Vec<u16> = word.encode_utf16().take(2048).collect();
                        while !value.is_empty() {
                            let mut count = 0;
                            GetTextExtentExPointW(
                                dc,
                                value.as_ptr(),
                                value.len() as i32,
                                right - left,
                                &mut count,
                                std::ptr::null_mut(),
                                &mut sz,
                            );
                            let mut cut = (count as usize).max(1).min(value.len());
                            if cut < value.len() && (0xd800..=0xdbff).contains(&value[cut - 1]) {
                                cut += 1
                            }
                            let rest = value.split_off(cut);
                            GetTextExtentPoint32W(dc, value.as_ptr(), value.len() as i32, &mut sz);
                            if x > left && x + sz.cx > right {
                                y += line;
                                line = 0;
                                x = left;
                            }
                            line = line.max(sz.cy + 7);
                            self.words.push(Word {
                                x,
                                y,
                                w: sz.cx,
                                h: sz.cy,
                                font,
                                text: value,
                                bg: s.bg,
                                color: s.color.unwrap_or(0x40291a),
                                link: (s.href.is_some()
                                    || s.clip.is_some()
                                    || s.form.is_some()
                                    || s.click.is_some())
                                .then_some(i),
                            });
                            x += sz.cx + s.size / 4;
                            value = rest;
                        }
                    }
                }
            }
        }
        SelectObject(dc, orig);
        self.words.sort_by_key(|word| word.y);
        self.pictures.sort_by_key(|p| p.1);
        self.height = y + line + 36;
    }
    pub unsafe fn draw(&self, dc: HDC, scroll: i32, h: i32) {
        let orig = GetCurrentObject(dc, OBJ_FONT as u32);
        SetBkMode(dc, TRANSPARENT as i32);
        for (x, y, w, height, p) in &self.pictures {
            let top = y - scroll + 134;
            if top > h || top + height < 134 {
                continue;
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = p.w;
            info.bmiHeader.biHeight = -p.h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            StretchDIBits(
                dc,
                *x,
                top,
                *w,
                *height,
                0,
                0,
                p.w,
                p.h,
                p.pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
        let i = self.words.partition_point(|w| w.y < scroll - 100);
        for w in &self.words[i..] {
            let y = w.y - scroll + 134;
            if y > h {
                break;
            }
            if y + w.h < 134 {
                continue;
            }
            SelectObject(dc, w.font);
            if let Some(bg) = w.bg {
                SetBkMode(dc, OPAQUE as i32);
                SetBkColor(dc, bg);
            } else {
                SetBkMode(dc, TRANSPARENT as i32);
            }
            SetTextColor(
                dc,
                if crate::profile::dark() && w.bg.is_none() {
                    if w.link.is_some() {
                        0xead477
                    } else {
                        0xf0ece8
                    }
                } else {
                    w.color
                },
            );
            TextOutW(dc, w.x, y, w.text.as_ptr(), w.text.len() as i32);
        }
        SelectObject(dc, orig);
    }
}
