//! 字体のファイルから、字の幅と高さの目安だけを読む (skrifa。resvg 0.50 の中の usvg も同じ skrifa で字体を読む)。
//! 読む表: head (unitsPerEm)・hhea (ascent・descent)・OS/2 (capHeight・xHeight)・cmap (字 → 字形)・hmtx (送り幅)。
//! GSUB/GPOS (字の置き換え・詰め) は読まない。1 字ずつの送り幅だけで足りる (text.rs の measure は 1 字ずつ足す)。
use regex::Regex;
use skrifa::raw::TableProvider;
use skrifa::{FontRef, MetadataProvider};
use std::sync::LazyLock;

use crate::err::{Ctx, Result};

pub struct Font {
    font: FontRef<'static>,
    pub units_per_em: f64,
    #[allow(dead_code)] // テストで前の値 (fontkit) と見比べる
    pub ascent: f64,
    pub descent: f64,
    pub cap_height: f64,
    #[allow(dead_code)]
    pub x_height: f64,
}

/// 結合する記号 (\p{M}: 濁点の U+3099 など) と見えない字 (Default_Ignorable: U+00AD・異体字セレクタなど) は幅 0。
/// 前に使っていた fontkit の layout と同じ
static ZERO_WIDTH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{M}\p{Default_Ignorable_Code_Point}]$").unwrap());

impl Font {
    pub fn read(bytes: &'static [u8]) -> Result<Font> {
        let font = FontRef::new(bytes).ctx(|| "字体を読めない".into())?;
        let head = font.head().ctx(|| "字体に head の表が無い".into())?;
        let hhea = font.hhea().ctx(|| "字体に hhea の表が無い".into())?;
        let os2 = font.os2().ctx(|| "字体に OS/2 の表が無い".into())?;
        let ascent = hhea.ascender().to_i16() as f64;
        let (x_height, cap_height) = if os2.version() >= 2 {
            (os2.sx_height().unwrap_or(0) as f64, os2.s_cap_height().unwrap_or(0) as f64)
        } else {
            (0.0, ascent)
        };
        Ok(Font {
            units_per_em: head.units_per_em() as f64,
            ascent,
            descent: hhea.descender().to_i16() as f64,
            cap_height,
            x_height,
            font,
        })
    }

    /// 字 (コードポイント) の送り幅 (unitsPerEm の単位)。字形が無ければ .notdef (0 番) の幅
    pub fn advance(&self, ch: char) -> f64 {
        let mut buf = [0u8; 4];
        if ZERO_WIDTH.is_match(ch.encode_utf8(&mut buf)) {
            return 0.0;
        }
        let gid = self.font.charmap().map(ch).unwrap_or_default();
        self.font.hmtx().ok().and_then(|h| h.advance(gid)).unwrap_or(0) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 前に使っていた fontkit 3.0.0 の layout(ch).advanceWidth と同じ値か (2026-11-22 に fontkit で取った値)
    #[test]
    fn biz_ud_pgothic() {
        let want: [(&str, [u32; 10]); 2] = [
            ("Regular", [683, 1290, 1556, 655, 1229, 2007, 1966, 0, 0, 2048]),
            ("Bold", [683, 1290, 1597, 655, 1229, 2048, 1966, 0, 0, 2048]),
        ];
        let cps = ['\u{20}', '\u{31}', '\u{41}', '\u{69}', '\u{3001}', '\u{3042}', '\u{30fc}', '\u{3099}', '\u{ad}', '\u{1f600}'];
        for (weight, widths) in want {
            let bytes = std::fs::read(format!("fonts/BIZUDPGothic-{weight}.ttf")).unwrap();
            let f = Font::read(Box::leak(bytes.into_boxed_slice())).unwrap();
            assert_eq!([f.units_per_em, f.ascent, f.descent, f.cap_height, f.x_height], [2048.0, 1802.0, -246.0, 1567.0, 1108.0]);
            for (cp, w) in cps.iter().zip(widths) {
                assert_eq!((*cp, f.advance(*cp)), (*cp, w as f64), "{weight}");
            }
        }
    }
}
