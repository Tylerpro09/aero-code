use base64::{engine::general_purpose::STANDARD, Engine};
use image::{ImageReader, Limits};
use std::{io::Cursor, sync::Arc};
use url::Url;
#[derive(Debug)]
pub struct Picture {
    pub w: i32,
    pub h: i32,
    pub pixels: Vec<u8>,
}
pub fn picture(src: &str, base: &Url) -> Option<Arc<Picture>> {
    let bytes = if src.starts_with("data:image/") {
        let (head, b) = src.split_once(',')?;
        if !head.ends_with(";base64") || b.len() > 2_000_000 {
            return None;
        }
        STANDARD.decode(b).ok()?
    } else {
        crate::net::resource(base, src)?
    };
    decode(bytes)
}
pub fn decode(bytes: Vec<u8>) -> Option<Arc<Picture>> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(48 * 1024 * 1024);
    reader.limits(limits);
    let mut img = reader.decode().ok()?;
    if img.width() > 1024 || img.height() > 768 {
        img = img.thumbnail(1024, 768)
    }
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut pixels = img.into_rgba8().into_raw();
    for p in pixels.chunks_exact_mut(4) {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = (((*c as u32) * a + 255 * (255 - a)) / 255) as u8
        }
        p.swap(0, 2);
        p[3] = 255
    }
    Some(Arc::new(Picture { w, h, pixels }))
}
#[test]
fn formats() {
    for fmt in [
        image::ImageFormat::Png,
        image::ImageFormat::Jpeg,
        image::ImageFormat::WebP,
        image::ImageFormat::Gif,
    ] {
        let mut c = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(12, 7)
            .write_to(&mut c, fmt)
            .unwrap();
        let p = decode(c.into_inner()).unwrap();
        assert_eq!((p.w, p.h, p.pixels.len()), (12, 7, 336));
    }
    assert!(decode(vec![1, 2]).is_none())
}
