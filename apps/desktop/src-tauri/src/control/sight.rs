//! What the model gets to see of a window, and where its answers point on the screen.
//! Pictures stay in memory for one step and are never written anywhere.
use super::spoken::Result;
use base64::Engine;
use image::{RgbImage, codecs::jpeg::JpegEncoder, imageops};

/// left, top, right, bottom in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area(pub i32, pub i32, pub i32, pub i32);
impl Area {
    pub fn width(self) -> u32 {
        (self.2 - self.0).max(0) as u32
    }
    pub fn height(self) -> u32 {
        (self.3 - self.1).max(0) as u32
    }
    pub fn shared(self, other: Self) -> Option<Self> {
        let both = Self(
            self.0.max(other.0),
            self.1.max(other.1),
            self.2.min(other.2),
            self.3.min(other.3),
        );
        (both.width() > 0 && both.height() > 0).then_some(both)
    }
    pub fn joined(self, other: Self) -> Self {
        Self(
            self.0.min(other.0),
            self.1.min(other.1),
            self.2.max(other.2),
            self.3.max(other.3),
        )
    }
    pub fn holds(self, (x, y): (i32, i32)) -> bool {
        (self.0..self.2).contains(&x) && (self.1..self.3).contains(&y)
    }
}

/// Largest size that no hosted service scales down again. Scaling on their side would
/// shift every position in the answer.
fn fitted(width: u32, height: u32) -> (u32, u32) {
    let (long, short) = (width.max(height), width.min(height));
    let scale = (1365.0 / f64::from(long))
        .min(768.0 / f64::from(short))
        .min(1.0);
    let side = |v: u32| ((f64::from(v) * scale).floor() as u32).max(1);
    (side(width), side(height))
}

const HIDDEN: [u8; 3] = [128, 128, 128];

pub struct Sight {
    area: Area,
    pixels: RgbImage,
    /// The range of positions in the model's answer.
    pub grid: (u32, u32),
}
impl Sight {
    /// `bgra` holds the screen inside `area`. `layers` go from the lowest window to the
    /// highest: true shows it, false hides what lies under it. Nothing else is shown.
    pub fn new(area: Area, bgra: &[u8], layers: &[(Area, bool)], secret: &[Area]) -> Result<Self> {
        let (w, h) = (area.width(), area.height());
        if w < 16 || h < 16 || bgra.len() != w as usize * h as usize * 4 {
            return Err("nopicture");
        }
        let mut shown = vec![false; w as usize * h as usize];
        let mut paint = |part: Area, on: bool| {
            if let Some(part) = part.shared(area) {
                for y in part.1 - area.1..part.3 - area.1 {
                    let row = y as usize * w as usize;
                    shown[row + (part.0 - area.0) as usize..row + (part.2 - area.0) as usize]
                        .fill(on);
                }
            }
        };
        for &(part, on) in layers {
            paint(part, on);
        }
        for &part in secret {
            paint(part, false);
        }
        let mut bright = 0;
        let pixels = RgbImage::from_fn(w, h, |x, y| {
            let i = y as usize * w as usize + x as usize;
            if !shown[i] {
                return image::Rgb(HIDDEN);
            }
            let [b, g, r] = [bgra[i * 4], bgra[i * 4 + 1], bgra[i * 4 + 2]];
            bright = bright.max(r).max(g).max(b);
            image::Rgb([r, g, b])
        });
        // Exclusive full screen and protected video come back black.
        if bright < 12 {
            return Err("nopicture");
        }
        Ok(Self {
            area,
            pixels,
            grid: (w, h),
        })
    }
    /// The visible share of the picture.
    pub fn shown(&self) -> f32 {
        let hidden = self.pixels.pixels().filter(|p| p.0 == HIDDEN).count();
        let (w, h) = self.pixels.dimensions();
        1.0 - hidden as f32 / (w * h) as f32
    }
    pub fn size(&self) -> (u32, u32) {
        fitted(self.pixels.width(), self.pixels.height())
    }
    pub fn picture(&self) -> Result<String> {
        let (w, h) = self.size();
        encode(&imageops::resize(
            &self.pixels,
            w,
            h,
            imageops::FilterType::Triangle,
        ))
    }
    /// The surroundings of one point, for a question about a single control.
    pub fn around(&self, at: (i32, i32)) -> Result<String> {
        if !self.area.holds(at) {
            return Err("nopicture");
        }
        let (w, h) = self.pixels.dimensions();
        let (cw, ch) = (w.min(360), h.min(240));
        let x = ((at.0 - self.area.0) as u32)
            .saturating_sub(cw / 2)
            .min(w - cw);
        let y = ((at.1 - self.area.1) as u32)
            .saturating_sub(ch / 2)
            .min(h - ch);
        let part = imageops::crop_imm(&self.pixels, x, y, cw, ch).to_image();
        // Small icons are easier to recognise enlarged.
        encode(&imageops::resize(
            &part,
            cw * 2,
            ch * 2,
            imageops::FilterType::Triangle,
        ))
    }
    /// A position from the model as a place on the screen. Hidden parts cannot be chosen.
    pub fn place(&self, x: u64, y: u64) -> Result<(i32, i32)> {
        let (gw, gh) = (u64::from(self.grid.0), u64::from(self.grid.1));
        if x > gw || y > gh {
            return Err("invalid");
        }
        // The far edge belongs to the picture too.
        let (x, y) = (x.min(gw - 1), y.min(gh - 1));
        let (w, h) = self.pixels.dimensions();
        let px = ((2 * x + 1) * u64::from(w) / (2 * gw)) as u32;
        let py = ((2 * y + 1) * u64::from(h) / (2 * gh)) as u32;
        if self.pixels.get_pixel(px, py).0 == HIDDEN {
            return Err("covered");
        }
        Ok((self.area.0 + px as i32, self.area.1 + py as i32))
    }
    /// Whether the spot looks different now, so a click would land on something else.
    pub fn differs(&self, later: &Self, at: (i32, i32)) -> bool {
        if self.area != later.area {
            return true;
        }
        let (w, h) = self.pixels.dimensions();
        let (cx, cy) = (at.0 - self.area.0, at.1 - self.area.1);
        let (mut sum, mut count) = (0u64, 0u64);
        for y in (cy - 20).max(0)..(cy + 20).min(h as i32) {
            for x in (cx - 20).max(0)..(cx + 20).min(w as i32) {
                let a = self.pixels.get_pixel(x as u32, y as u32).0;
                let b = later.pixels.get_pixel(x as u32, y as u32).0;
                sum += (0..3).map(|i| u64::from(a[i].abs_diff(b[i]))).sum::<u64>();
                count += 3;
            }
        }
        // Hover effects and a blinking cursor stay well below this.
        count == 0 || sum / count > 40
    }
}
/// Side of the squares that are looked at to find an empty place.
const CELL: u32 = 16;
/// The left top corner for a card of this size where it hides the least: plain background,
/// away from text, pictures and `avoid`. `bgra` holds the screen inside `area`.
pub fn quiet(area: Area, bgra: &[u8], card: (u32, u32), avoid: &[Area]) -> Option<(i32, i32)> {
    let (w, h) = (area.width(), area.height());
    let (cols, rows) = ((w / CELL) as usize, (h / CELL) as usize);
    // One free square around the card, so that it does not touch what is next to it.
    let (cw, ch) = (
        card.0.div_ceil(CELL) as usize + 2,
        card.1.div_ceil(CELL) as usize + 2,
    );
    if cw > cols || ch > rows || bgra.len() != w as usize * h as usize * 4 {
        return None;
    }
    let busy = |col: usize, row: usize| {
        let (left, top) = (col as u32 * CELL, row as u32 * CELL);
        let spot = Area(
            area.0 + left as i32,
            area.1 + top as i32,
            area.0 + (left + CELL) as i32,
            area.1 + (top + CELL) as i32,
        );
        if avoid.iter().any(|a| a.shared(spot).is_some()) {
            return 60.0;
        }
        let mut low = [255u8; 3];
        let mut high = [0u8; 3];
        for y in (top..top + CELL).step_by(2) {
            for x in (left..left + CELL).step_by(2) {
                let i = (y as usize * w as usize + x as usize) * 4;
                for c in 0..3 {
                    low[c] = low[c].min(bgra[i + c]);
                    high[c] = high[c].max(bgra[i + c]);
                }
            }
        }
        let range = (0..3).map(|c| high[c] - low[c]).max().unwrap_or(0);
        match range {
            0..=10 => 0.0,
            11..=40 => 0.4,
            _ => 1.0,
        }
    };
    // Sums of everything above and to the left make each candidate four additions.
    let mut sums = vec![0f32; (cols + 1) * (rows + 1)];
    let at = |col: usize, row: usize| row * (cols + 1) + col;
    for row in 0..rows {
        let mut line = 0.0;
        for col in 0..cols {
            line += busy(col, row);
            sums[at(col + 1, row + 1)] = sums[at(col + 1, row)] + line;
        }
    }
    let mut best: Option<(f32, usize, usize)> = None;
    for row in 0..=rows - ch {
        for col in 0..=cols - cw {
            let hidden =
                sums[at(col + cw, row + ch)] - sums[at(col, row + ch)] - sums[at(col + cw, row)]
                    + sums[at(col, row)];
            // Among equally empty places, the right side at about a third of the height.
            let aside = (cols - cw - col) as f32 / cols as f32;
            let lower = (row as f32 / rows as f32 - 0.3).abs();
            let cost = hidden + (aside + lower) * 4.0;
            if best.is_none_or(|(c, ..)| cost < c) {
                best = Some((cost, col, row));
            }
        }
    }
    best.map(|(_, col, row)| {
        (
            area.0 + ((col as u32 + 1) * CELL) as i32,
            area.1 + ((row as u32 + 1) * CELL) as i32,
        )
    })
}
/// Whether two small pictures differ in more than a blinking cursor or a spinner.
pub fn stirred(before: &[u8], after: &[u8]) -> bool {
    let changed = before
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after.as_chunks::<4>().0)
        .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 24))
        .count();
    before.len() != after.len() || changed * 100 > before.len() / 4 * 2
}
fn encode(picture: &RgbImage) -> Result<String> {
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 82)
        .encode_image(picture)
        .map_err(|_| "nopicture")?;
    Ok(base64::engine::general_purpose::STANDARD.encode(jpeg))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    const SCREEN: Area = Area(-100, 50, 1820, 1130);
    fn filled(area: Area, shade: u8) -> Vec<u8> {
        vec![shade; area.width() as usize * area.height() as usize * 4]
    }
    pub fn sample() -> Sight {
        let mut sight = Sight::new(SCREEN, &filled(SCREEN, 200), &[(SCREEN, true)], &[]).unwrap();
        sight.grid = sight.size();
        sight
    }
    #[test]
    fn cards_go_where_nothing_is() {
        let area = Area(100, 0, 1380, 800);
        let mut page = filled(area, 250);
        // Text on the left and across the bottom, like a shopping cart with a summary.
        let mut write = |part: Area| {
            for y in part.1..part.3 {
                for x in part.0..part.2 {
                    if (x / 3 + y / 5) % 2 == 0 {
                        let i = (y * 1280 + x - 100) as usize * 4;
                        page[i..i + 3].fill(20);
                    }
                }
            }
        };
        let text = [
            Area(140, 100, 900, 780),
            Area(960, 100, 1340, 330),
            Area(900, 700, 1380, 790),
        ];
        text.iter().for_each(|&t| write(t));
        let card = (340, 130);
        let (x, y) = quiet(area, &page, card, &[]).unwrap();
        let place = Area(x, y, x + 340, y + 130);
        assert!(text.iter().all(|t| t.shared(place).is_none()), "{place:?}");
        assert!(x > 900 && place.shared(area) == Some(place));
        // Where the person points stays free, even if it is empty.
        let pointer = Area(1000, 340, 1380, 540);
        let (x, y) = quiet(area, &page, card, &[pointer]).unwrap();
        assert!(pointer.shared(Area(x, y, x + 340, y + 130)).is_none());
        assert_eq!(quiet(area, &page, (1300, 100), &[]), None);
        assert_eq!(quiet(area, &page[4..], card, &[]), None);
    }
    #[test]
    fn small_movements_do_not_count() {
        let still = vec![100; 100 * 4];
        let mut later = still.clone();
        later[..8].fill(255);
        assert!(!stirred(&still, &later));
        later[..40].fill(255);
        assert!(stirred(&still, &later));
        assert!(stirred(&still, &[]));
    }
    #[test]
    fn pictures_fit_every_service() {
        assert_eq!(fitted(1920, 1080), (1365, 767));
        assert_eq!(fitted(800, 600), (800, 600));
        for (w, h) in [(3840, 2160), (1080, 1920), (5120, 1440), (1200, 1200)] {
            let (a, b) = fitted(w, h);
            assert!(a.max(b) <= 1365 && a.min(b) <= 768);
            // The strictest documented limit is 1568 patches of 28 pixels.
            assert!(a.div_ceil(28) * b.div_ceil(28) <= 1568);
        }
    }
    #[test]
    fn positions_come_back_to_the_screen() {
        let mut sight = sample();
        assert_eq!(sight.place(0, 0), Ok((-100, 50)));
        let (w, h) = sight.grid;
        let (x, y) = sight.place(u64::from(w) / 2, u64::from(h) / 2).unwrap();
        assert!((x - 860).abs() <= 2 && (y - 590).abs() <= 2, "{x} {y}");
        assert_eq!(
            sight.place(u64::from(w), 0),
            sight.place(u64::from(w) - 1, 0)
        );
        assert_eq!(sight.place(u64::from(w) + 1, 0), Err("invalid"));
        sight.grid = (1000, 1000);
        let (x, y) = sight.place(999, 999).unwrap();
        assert!(SCREEN.holds((x, y)) && x > 1815 && y > 1125);
    }
    #[test]
    fn other_windows_and_passwords_stay_hidden() {
        let window = Area(0, 100, 900, 700);
        let other = Area(500, 100, 700, 300);
        let menu = Area(600, 200, 1000, 400);
        let password = Area(100, 500, 300, 530);
        let sight = Sight::new(
            SCREEN,
            &filled(SCREEN, 200),
            &[(window, true), (other, false), (menu, true)],
            &[password],
        )
        .unwrap();
        let shown =
            |x: i32, y: i32| sight.pixels.get_pixel((x + 100) as u32, (y - 50) as u32).0 != HIDDEN;
        assert!(shown(10, 110) && shown(650, 250) && shown(950, 390));
        assert!(!shown(550, 150) && !shown(150, 510) && !shown(-50, 60) && !shown(1200, 900));
        assert_eq!(sight.place(1100, 800), Err("covered"));
        assert!(sight.picture().unwrap().starts_with("/9j/"));
        assert!(sight.around((10, 110)).unwrap().starts_with("/9j/"));
        assert!(sight.around((5000, 0)).is_err());
    }
    #[test]
    fn black_screens_and_changes_are_noticed() {
        let all = [(SCREEN, true)];
        assert_eq!(
            Sight::new(SCREEN, &filled(SCREEN, 3), &all, &[]).err(),
            Some("nopicture")
        );
        assert!(Sight::new(SCREEN, &[0; 8], &all, &[]).is_err());
        let first = sample();
        let near = Sight::new(SCREEN, &filled(SCREEN, 180), &all, &[]).unwrap();
        let far = Sight::new(SCREEN, &filled(SCREEN, 60), &all, &[]).unwrap();
        assert!(!first.differs(&near, (500, 500)));
        assert!(first.differs(&far, (500, 500)));
    }
}
