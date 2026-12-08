//! SVG → 画素・PNG (resvg)。字体は fonts/ の 3 つ (BIZ UDPGothic の 2 つと、赤ペンの Klee One) だけを渡し、システムの字体は読まない (どこで動かしても同じ絵になる)。
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;
use std::sync::LazyLock;

use crate::err::{Ctx, Result};
use crate::text::{FONT_BOLD, FONT_PEN, FONT_REGULAR};
use crate::tokens::tokens;

static OPTIONS: LazyLock<usvg::Options> = LazyLock::new(|| usvg::Options { font_family: tokens().font.family.clone(), ..Default::default() });

/// 字体は fonts/ のファイルだけ (fontdb は字が要るときに初めて作られる)
static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(|| {
    usvg::FontdbResolver::new(|| {
        let mut db = usvg::fontdb::Database::new();
        for f in [FONT_REGULAR, FONT_BOLD, FONT_PEN] {
            let data = std::fs::read(f).unwrap_or_else(|e| panic!("{f} を読めない ({e})。./run.sh fonts で取る"));
            db.load_font_data(data);
        }
        db
    })
});

/// SVG を描く。width を渡すと、その幅に縮める (高さは比で、切り上げ)
pub fn render(svg: &str, width: Option<u32>) -> Result<Pixmap> {
    let resolvers = usvg::Resolvers { font: &*FONTS, ..Default::default() };
    let tree = usvg::Tree::from_str(svg, &OPTIONS, &resolvers).ctx(|| "SVG を読めない".into())?;
    let size = tree.size();
    let (w, h) = match width {
        Some(w) => (w, (w as f32 * size.height() / size.width()).ceil() as u32),
        None => (size.width().ceil() as u32, size.height().ceil() as u32),
    };
    let mut pm = Pixmap::new(w, h).ctx(|| format!("{w}×{h} の絵を作れない"))?;
    let ts = Transform::from_scale(w as f32 / size.width(), h as f32 / size.height());
    resvg::render(&tree, ts, &mut pm.as_mut());
    Ok(pm)
}

pub fn png(svg: &str) -> Result<Vec<u8>> {
    render(svg, None)?.encode_png().ctx(|| "PNG に書けない".into())
}

pub fn png_width(svg: &str, width: u32) -> Result<Vec<u8>> {
    render(svg, Some(width))?.encode_png().ctx(|| "PNG に書けない".into())
}

/// base64 (data: の URL 用。RFC 4648 の標準の表・= で埋める)
pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = ((c[0] as u32) << 16) | ((*c.get(1).unwrap_or(&0) as u32) << 8) | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { T[((n >> (18 - 6 * i)) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64() {
        for (i, o) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(super::base64(i.as_bytes()), o);
        }
        assert_eq!(super::base64(&[0xfb, 0xff, 0xbf]), "+/+/");
    }
}
