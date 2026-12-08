//! 色の計算 (sRGB ⇔ OKLab/OKLCH・混ぜる・コントラスト比)。依存なし。
use crate::js::round;

/// 0..1 (ガンマのかかった sRGB)
pub type Rgb = [f64; 3];

/// #RRGGBB (と #RGB) の 3 つの値 (0..255)。読めない所は 0
pub fn hex_bytes(hex: &str) -> [u8; 3] {
    let h = hex.trim_start_matches('#');
    let long: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
    let c = |i: usize| long.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(0);
    [c(0), c(2), c(4)]
}

pub fn hex_to_rgb(hex: &str) -> Rgb {
    hex_bytes(hex).map(|v| v as f64 / 255.0)
}

pub fn rgb_to_hex(rgb: Rgb) -> String {
    let c = |v: f64| format!("{:02X}", round(v.clamp(0.0, 1.0) * 255.0) as i64);
    format!("#{}{}{}", c(rgb[0]), c(rgb[1]), c(rgb[2]))
}

pub fn to_linear(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_gamma(v: f64) -> f64 {
    if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

pub fn rgb_to_oklab(rgb: Rgb) -> [f64; 3] {
    let [r, g, b] = rgb.map(to_linear);
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s]
}

pub fn oklab_to_rgb([ll, a, b]: [f64; 3]) -> Rgb {
    let l = (ll + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (ll - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s = (ll - 0.0894841775 * a - 1.291485548 * b).powi(3);
    [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s].map(to_gamma)
}

#[derive(Clone, Copy, Debug)]
pub struct Lch {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

pub fn hex_to_oklch(hex: &str) -> Lch {
    let [l, a, b] = rgb_to_oklab(hex_to_rgb(hex));
    Lch { l, c: a.hypot(b), h: ((b.atan2(a) * 180.0) / std::f64::consts::PI + 360.0) % 360.0 }
}

pub fn oklch_to_hex(Lch { l, c, h }: Lch) -> String {
    // 色域の外なら彩度を下げて収める
    let mut cc = c;
    while cc >= 0.0 {
        let rad = h * std::f64::consts::PI / 180.0;
        let rgb = oklab_to_rgb([l, cc * rad.cos(), cc * rad.sin()]);
        if rgb.iter().all(|&v| (-0.001..=1.001).contains(&v)) {
            return rgb_to_hex(rgb);
        }
        cc -= 0.002;
    }
    rgb_to_hex(oklab_to_rgb([l, 0.0, 0.0]))
}

/// a に b を t の割合で混ぜる (OKLab で)
pub fn mix(a: &str, b: &str, t: f64) -> String {
    let aa = rgb_to_oklab(hex_to_rgb(a));
    let bb = rgb_to_oklab(hex_to_rgb(b));
    rgb_to_hex(oklab_to_rgb([0, 1, 2].map(|i| aa[i] + (bb[i] - aa[i]) * t)))
}

/// fg を不透明度 alpha で bg の上に重ねた色 (sRGB の値でそのまま混ぜる。画面の合成と同じ)
pub fn blend(fg: &str, bg: &str, alpha: f64) -> String {
    let f = hex_to_rgb(fg);
    let b = hex_to_rgb(bg);
    rgb_to_hex([0, 1, 2].map(|i| f[i] * alpha + b[i] * (1.0 - alpha)))
}

/// WCAG 2 の相対輝度 (ガンマのかかった 0..1 の RGB から)
pub fn luminance_rgb([r, g, b]: Rgb) -> f64 {
    0.2126 * to_linear(r) + 0.7152 * to_linear(g) + 0.0722 * to_linear(b)
}

pub fn luminance(hex: &str) -> f64 {
    luminance_rgb(hex_to_rgb(hex))
}

/// WCAG 2 のコントラスト比
pub fn contrast(a: &str, b: &str) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    let (hi, lo) = if x >= y { (x, y) } else { (y, x) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_and_mix() {
        assert!((contrast("#000000", "#FFFFFF") - 21.0).abs() < 1e-9);
        assert_eq!(blend("#000000", "#FFFFFF", 0.5), "#808080");
        assert_eq!(rgb_to_hex(hex_to_rgb("#2A2E36")), "#2A2E36");
        assert_eq!(mix("#2A2E36", "#2A2E36", 0.3), "#2A2E36");
        // 3 桁の色は 6 桁に広げる (落ちない)
        assert_eq!(hex_bytes("#abc"), [0xaa, 0xbb, 0xcc]);
        assert_eq!(hex_bytes("#ab"), [0xab, 0, 0]);
    }
}
