//! Paper-background removal on raw RGBA pixels.
use crate::models::rgb;

/// Paper (estimated from the corners) becomes transparent; ink takes `ink`.
pub fn remove_background(px: &mut [u8], w: usize, h: usize, ink: &str) {
    if w == 0 || h == 0 || px.len() != w * h * 4 {
        return;
    }
    let lum = |p: &[u8], i: usize| (p[i] as f64 + p[i + 1] as f64 + p[i + 2] as f64) / 3.0;
    let corners = [0, w - 1, (h - 1) * w, h * w - 1];
    let bg = corners.iter().map(|i| lum(px, i * 4)).sum::<f64>() / 4.0;
    let [r, g, b] = rgb(ink);
    for i in (0..px.len()).step_by(4) {
        let a = ((bg - lum(px, i) - 25.0) / 70.0).clamp(0.0, 1.0);
        px[i] = r;
        px[i + 1] = g;
        px[i + 2] = b;
        px[i + 3] = (a * 255.0).round() as u8;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn paper_clears_and_ink_recolors() {
        let mut p = vec![250u8; 3 * 3 * 4];
        p[16..20].copy_from_slice(&[10, 10, 10, 255]);
        super::remove_background(&mut p, 3, 3, "#1e286e");
        assert_eq!(p[3], 0);
        assert_eq!(&p[16..20], &[0x1e, 0x28, 0x6e, 255]);
    }

    #[test]
    fn bad_dimensions_are_ignored() {
        super::remove_background(&mut [], 0, 0, "#000000");
        super::remove_background(&mut [1, 2, 3], 5, 5, "#000000");
    }
}
