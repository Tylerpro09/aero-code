use html5ever::tokenizer::*;
use std::cell::RefCell;
#[derive(Clone, Debug, Default)]
pub struct Style {
    pub node: Option<std::sync::Arc<str>>,
    pub click: Option<std::sync::Arc<str>>,
    pub size: i32,
    pub bold: bool,
    pub color: Option<u32>,
    pub href: Option<String>,
    pub hide: bool,
    pub italic: bool,
    pub underline: bool,
    pub form: Option<(String, String)>,
    pub columns: usize,
    pub gap: i32,
    pub flex: bool,
    pub clip: Option<String>,
    pub bg: Option<u32>,
}
#[derive(Debug)]
pub enum Item {
    Row(usize, i32),
    Cell,
    EndRow,
    Break(i32),
    Image {
        src: String,
        alt: String,
        width: i32,
        pic: Option<std::sync::Arc<crate::media::Picture>>,
    },
    Text(String, Style),
}
#[derive(Default)]
struct Parser {
    canvas: crate::gl::Canvas,
    stack: Vec<(String, Style)>,
    items: Vec<Item>,
    buf: String,
    skip: Option<String>,
    excess: usize,
    row: Option<(usize, usize, usize)>,
    form: Option<String>,
    sheet: crate::css::Sheet,
    scripts: crate::scripts::Scripts,
}
fn block(n: &str) -> bool {
    matches!(
        n,
        "body"
            | "div"
            | "article"
            | "section"
            | "main"
            | "li"
            | "br"
            | "hr"
            | "p"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "tr"
            | "header"
            | "footer"
            | "nav"
            | "aside"
            | "ul"
            | "ol"
            | "blockquote"
            | "pre"
    )
}
impl Parser {
    fn end_row(&mut self) {
        if let Some((_, index, count)) = self.row.take() {
            if let Item::Row(cols, _) = &mut self.items[index] {
                if *cols == 0 {
                    *cols = count.clamp(1, 12)
                }
            }
            self.items.push(Item::EndRow);
        }
    }
    fn style(&self) -> Style {
        self.stack.last().map(|p| p.1.clone()).unwrap_or(Style {
            size: 18,
            ..Default::default()
        })
    }
    fn flush(&mut self) {
        let s = self.style();
        if !self.buf.is_empty() && !s.hide {
            self.items
                .push(Item::Text(std::mem::take(&mut self.buf), s))
        }
        self.buf.clear()
    }
    fn feed(&mut self, t: Token) {
        if self.items.len() > 40000 {
            return;
        }
        match t {
            CharacterTokens(x) if self.skip.is_none() => self.buf.push_str(&x),
            TagToken(tag) => {
                let n = tag.name.to_string();
                if let Some(ref skip) = self.skip {
                    if &n == skip && tag.kind == EndTag {
                        self.skip = None
                    }
                    return;
                }
                self.flush();
                if tag.kind == StartTag
                    && matches!(
                        n.as_str(),
                        "style" | "script" | "title" | "template" | "svg" | "iframe"
                    )
                {
                    self.skip = Some(n);
                    return;
                }
                if block(&n) {
                    self.items
                        .push(Item::Break(if n.starts_with('h') || n == "p" {
                            10
                        } else {
                            3
                        }))
                }
                if tag.kind == EndTag {
                    if self.excess > 0 {
                        self.excess -= 1;
                        return;
                    }
                    if let Some(i) = self.stack.iter().rposition(|p| p.0 == n) {
                        if self.row.is_some_and(|(d, _, _)| d > i) {
                            self.end_row()
                        }
                        if n == "form" {
                            self.form = None;
                        }
                        self.stack.truncate(i)
                    }
                    return;
                }
                let mut s = self.style();
                s.flex = false;
                s.columns = 0;
                s.gap = 10;
                match n.as_str() {
                    "h1" => {
                        s.size = 34;
                        s.bold = true
                    }
                    "h2" => {
                        s.size = 26;
                        s.bold = true
                    }
                    "h3" | "strong" | "b" => s.bold = true,
                    "small" => s.size = 14,
                    "li" => self.items.push(Item::Text("• ".into(), s.clone())),
                    _ => {}
                }
                let attr = |name: &str| {
                    tag.attrs
                        .iter()
                        .find(|a| &*a.name.local == name)
                        .map(|a| a.value.as_ref())
                        .unwrap_or("")
                };
                if n == "a" && !attr("href").is_empty() && attr("href").len() < 4096 {
                    s.href = Some(attr("href").to_owned());
                    s.color = Some(0xc85b14);
                    s.underline = true;
                }
                if n == "i" || n == "em" {
                    s.italic = true
                }
                if !attr("id").is_empty() && attr("id").len() < 128 {
                    s.node = Some(attr("id").into());
                }
                if n == "button" && !attr("onclick").is_empty() && attr("onclick").len() < 2048 {
                    s.click = Some(attr("onclick").into());
                    s.underline = true;
                    s.color = Some(0x866624);
                }
                self.sheet.apply(&n, attr("id"), attr("class"), &mut s);
                crate::css::set(&mut s, attr("style"));
                if tag.attrs.iter().any(|a| &*a.name.local == "hidden") {
                    s.hide = true
                }
                if !s.hide {
                    if let Some((depth, _, ref mut count)) = self.row {
                        if depth == self.stack.len() && n != "br" {
                            self.items.push(Item::Cell);
                            *count += 1
                        }
                    }
                    if self.row.is_none()
                        && s.flex
                        && !tag.self_closing
                        && matches!(
                            n.as_str(),
                            "div" | "section" | "main" | "article" | "nav" | "ul"
                        )
                    {
                        self.row = Some((self.stack.len() + 1, self.items.len(), 0));
                        self.items.push(Item::Row(s.columns, s.gap));
                    }
                    if n == "form" {
                        self.form = if attr("method").is_empty()
                            || attr("method").eq_ignore_ascii_case("get")
                        {
                            Some(attr("action").to_string())
                        } else {
                            None
                        };
                    }
                    if n == "input"
                        && matches!(attr("type"), "" | "text" | "search")
                        && !attr("name").is_empty()
                        && attr("name").len() < 128
                    {
                        if let Some(action) = &self.form {
                            let mut style = s.clone();
                            style.form = Some((action.clone(), attr("name").into()));
                            style.underline = true;
                            style.color = Some(0x745c14);
                            self.items.push(Item::Text(
                                format!(
                                    "[ Escribir · {} ]",
                                    if attr("placeholder").is_empty() {
                                        attr("name")
                                    } else {
                                        attr("placeholder")
                                    }
                                ),
                                style,
                            ));
                        }
                    }
                    if let Some(v) = self.scripts.text.remove(attr("id")) {
                        self.items.push(Item::Text(v, s.clone()));
                        s.hide = true;
                    } else if n == "canvas" {
                        let w = attr("width").parse().unwrap_or(300);
                        let h = attr("height").parse().unwrap_or(150);
                        if let Some((pic, _)) = self.canvas.draw(attr("id"), w, h) {
                            self.items.push(Item::Image {
                                src: String::new(),
                                width: pic.w,
                                pic: Some(pic),
                                alt: String::new(),
                            });
                            s.hide = true;
                        }
                    } else if n == "img" {
                        self.items.push(Item::Image {
                            src: attr("src").to_string(),
                            alt: attr("alt").chars().take(128).collect(),
                            width: attr("width").parse::<i32>().unwrap_or(0).clamp(0, 1024),
                            pic: None,
                        });
                    } else if matches!(n.as_str(), "audio" | "video" | "source")
                        && !attr("src").is_empty()
                        && attr("src").len() < 4096
                    {
                        let mut style = s.clone();
                        style.clip = Some(attr("src").to_string());
                        style.underline = true;
                        style.color = Some(0x725812);
                        self.items.push(Item::Text("▶ Reproducir".into(), style));
                    }
                }
                if !tag.self_closing
                    && !matches!(
                        n.as_str(),
                        "meta"
                            | "link"
                            | "base"
                            | "input"
                            | "img"
                            | "hr"
                            | "br"
                            | "source"
                            | "area"
                            | "wbr"
                            | "embed"
                            | "param"
                            | "track"
                            | "col"
                    )
                {
                    if self.stack.len() < 128 {
                        self.stack.push((n, s))
                    } else {
                        self.excess += 1
                    }
                }
            }
            _ => {}
        }
    }
}
#[derive(Default)]
struct Sink(RefCell<Parser>);
impl TokenSink for Sink {
    type Handle = ();
    fn process_token(&self, t: Token, _: u64) -> TokenSinkResult<()> {
        let action = raw(&t);
        self.0.borrow_mut().feed(t);
        action
    }
}
fn raw(t: &Token) -> TokenSinkResult<()> {
    if let TagToken(tag) = t {
        if tag.kind == StartTag {
            match tag.name.as_ref() {
                "style" => return TokenSinkResult::RawData(states::RawKind::Rawtext),
                "script" => return TokenSinkResult::RawData(states::RawKind::ScriptData),
                _ => {}
            }
        }
    }
    TokenSinkResult::Continue
}
#[derive(Default)]
struct Meta {
    kind: String,
    buf: String,
    parser: Parser,
    links: Vec<String>,
    budget: usize,
}
#[derive(Default)]
struct Scan(RefCell<Meta>);
impl TokenSink for Scan {
    type Handle = ();
    fn process_token(&self, t: Token, _: u64) -> TokenSinkResult<()> {
        let result = raw(&t);
        let mut m = self.0.borrow_mut();
        match t {
            TagToken(tag) if tag.kind == StartTag => {
                let attr = |name: &str| {
                    tag.attrs
                        .iter()
                        .find(|a| &*a.name.local == name)
                        .map(|a| a.value.as_ref())
                        .unwrap_or("")
                };
                match tag.name.as_ref() {
                    "style" => m.kind = "style".into(),
                    "script"
                        if attr("src").is_empty()
                            && matches!(
                                attr("type"),
                                "" | "text/javascript" | "application/javascript"
                            ) =>
                    {
                        m.kind = "script".into()
                    }
                    "link"
                        if attr("rel")
                            .split_whitespace()
                            .any(|x| x.eq_ignore_ascii_case("icon"))
                            && attr("href").len() < 4096
                            && !m.links.iter().any(|s| s.starts_with("favicon:")) =>
                    {
                        m.links.push(format!("favicon:{}", attr("href")))
                    }
                    "link"
                        if attr("rel").eq_ignore_ascii_case("stylesheet")
                            && m.links.len() < 3
                            && attr("href").len() < 2048 =>
                    {
                        m.links.push(attr("href").to_owned())
                    }
                    _ => {}
                }
            }
            CharacterTokens(s) if !m.kind.is_empty() && m.budget + s.len() < 262144 => {
                m.budget += s.len();
                m.buf.push_str(&s)
            }
            TagToken(tag) if tag.kind == EndTag && &*tag.name == m.kind.as_str() => {
                let body = std::mem::take(&mut m.buf);
                if m.kind == "style" {
                    m.parser.sheet.read(&body)
                } else if body.len() < 32768 {
                    m.parser.canvas.scan(&body);
                    m.parser.scripts.run(&body)
                }
                m.kind.clear()
            }
            _ => {}
        }
        result
    }
}
pub fn parse(html: &str) -> Vec<Item> {
    document(html, "").0
}
pub fn document(html: &str, external: &str) -> (Vec<Item>, Vec<String>) {
    let mut meta = Meta::default();
    if html
        .as_bytes()
        .windows(2)
        .any(|w| w[0] == b'<' && matches!(w[1], b's' | b'S' | b'l' | b'L'))
    {
        let q = BufferQueue::default();
        q.push_back(html.into());
        let scan = Tokenizer::new(Scan::default(), TokenizerOpts::default());
        let _ = scan.feed(&q);
        scan.end();
        meta = scan.sink.0.into_inner();
    }
    if !external.is_empty() {
        let mut sheet = crate::css::Sheet::default();
        sheet.read(external);
        sheet.append(meta.parser.sheet);
        meta.parser.sheet = sheet
    }

    let q = BufferQueue::default();
    q.push_back(html.into());
    let tokenizer = Tokenizer::new(Sink(RefCell::new(meta.parser)), TokenizerOpts::default());
    let _ = tokenizer.feed(&q);
    tokenizer.end();
    let mut p = tokenizer.sink.0.into_inner();
    p.flush();
    p.end_row();
    (p.items, meta.links)
}
#[test]
fn content() {
    let r = parse(
        "<script>ignored()</script><p style='display:none'>hide</p><a href='/x'>A &amp; B</a>",
    );
    let t: Vec<_> = r
        .iter()
        .filter_map(|i| {
            if let Item::Text(t, s) = i {
                Some((t.as_str(), s.href.as_deref()))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(t, vec![("A & B", Some("/x"))])
}
#[test]
fn inline() {
    assert!(
        matches!(&parse("<b style='color:#112233'>x</b>")[0],Item::Text(_,s) if s.bold&&s.color==Some(0x332211))
    )
}
#[test]
fn page() {
    let (doc, links) = document(
        r#"<link rel="stylesheet" href="/base.css"><style>.hi{color:#abcdef}</style><p id="x" class="hi">old</p><img src="x.png"><script>document.getElementById('x').textContent='Nuevo '+(3*4);</script>"#,
        "",
    );
    assert_eq!(links, vec!["/base.css"]);
    assert!(doc
        .iter()
        .any(|i| matches!(i,Item::Text(t,s) if t=="Nuevo 12"&&s.color==Some(0xefcdab))));
    assert!(!doc.iter().any(|i| matches!(i,Item::Text(t,_) if t=="old")));
}
#[test]
fn flow() {
    let items=parse("<div style='display:flex'><b>A</b><b>B</b></div><form action='/x'><input name='q'></form><video src='v.avi'></video>");
    assert!(items.iter().any(|i| matches!(i, Item::Row(2, _))));
    assert!(items
        .iter()
        .any(|i| matches!(i,Item::Text(_,s) if s.form.is_some())));
    assert!(items
        .iter()
        .any(|i| matches!(i,Item::Text(_,s) if s.clip.is_some())));
}
pub fn click(items: &mut [Item], index: usize) -> bool {
    let Some(Item::Text(_, s)) = items.get(index) else {
        return false;
    };
    let Some(code) = s.click.clone() else {
        return false;
    };
    let mut script = crate::scripts::Scripts::default();
    script.run(&code);
    for item in items {
        if let Item::Text(text, style) = item {
            if let Some(id) = &style.node {
                if let Some(value) = script.text.remove(&**id) {
                    *text = value
                }
            }
        }
    }
    true
}
#[test]
fn click_text() {
    let mut d = parse(
        r#"<p id="target">old</p><button onclick="document.getElementById('target').textContent='Nuevo '+(2+2)">Go</button>"#,
    );
    let i = d.len() - 1;
    assert!(click(&mut d, i));
    assert!(d
        .iter()
        .any(|x| matches!(x,Item::Text(t,_) if t=="Nuevo 4")));
}
#[test]
fn grid_columns() {
    let d=parse("<style>.cards{display:grid;grid-template-columns:repeat(3,1fr);gap:12px}</style><section class='cards'><div>A</div><div>B</div></section>");
    assert!(d.iter().any(|t| matches!(t, Item::Row(3, 12))));
}
