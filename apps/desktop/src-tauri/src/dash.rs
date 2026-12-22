//! Draws Dash, the green pointer that shows where Nosedive looks and clicks. Pure drawing,
//! so the pictures can be checked on every system.
use tiny_skia::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Idle,
    Listening,
    Thinking,
    Working,
    /// Waits for the person.
    Paused,
    Error,
    Done,
}
impl Mood {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "idle" => Self::Idle,
            "listening" => Self::Listening,
            "thinking" => Self::Thinking,
            "working" => Self::Working,
            "paused" => Self::Paused,
            "error" => Self::Error,
            "done" => Self::Done,
            _ => return None,
        })
    }
    /// Light side, dark side and glow.
    fn colors(self) -> [[u8; 3]; 3] {
        match self {
            Self::Listening => [[94, 234, 212], [13, 148, 136], [45, 212, 191]],
            Self::Paused => [[253, 224, 71], [217, 119, 6], [251, 191, 36]],
            Self::Error => [[251, 113, 133], [190, 18, 60], [244, 63, 94]],
            _ => [[74, 240, 160], [5, 122, 85], [41, 232, 146]],
        }
    }
}
pub struct Frame {
    pub mood: Mood,
    /// Seconds in this mood.
    pub time: f32,
    pub level: f32,
    pub scale: f32,
    /// Where it came from during a flight, relative to the tip.
    pub tail: (f32, f32),
    /// Seconds since a click landed at the tip.
    pub ripple: Option<f32>,
    /// No shimmer, shake or trail.
    pub calm: bool,
}
/// White text on black, as the system drew it.
pub struct Words {
    pub width: u32,
    pub height: u32,
    pub ink: Vec<u8>,
}
/// Size of the picture and the place of the tip in it, before scaling.
pub const WIDE: f32 = 320.0;
pub const HIGH: f32 = 180.0;
pub const TIP: (f32, f32) = (142.0, 62.0);
/// The longest text that fits into the pill.
pub const TEXT: f32 = 250.0;

fn ink([r, g, b]: [u8; 3], alpha: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8);
    paint
}
fn line(width: f32) -> Stroke {
    Stroke {
        width,
        line_join: LineJoin::Round,
        line_cap: LineCap::Round,
        ..Default::default()
    }
}
fn shape(points: &[(f32, f32)]) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(points[0].0, points[0].1);
    for p in &points[1..] {
        path.line_to(p.0, p.1);
    }
    path.close();
    path.finish()
}
fn pill(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    let r = h / 2.0;
    let k = r * 0.5523;
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    p.cubic_to(x + w, y + r + k, x + w - r + k, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.cubic_to(x + r - k, y + h, x, y + r + k, x, y + r);
    p.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    p.close();
    p.finish()
}

/// Straight alpha is never used here: the result is premultiplied, as Windows wants it.
pub fn draw(f: &Frame, words: Option<&Words>) -> Option<Pixmap> {
    let s = f.scale;
    let mut map = Pixmap::new((WIDE * s).ceil() as u32, (HIGH * s).ceil() as u32)?;
    let [light, dark, glow] = f.mood.colors();
    // One short shake, then still.
    let shake = if f.mood == Mood::Error && !f.calm {
        6.0 * (-5.0 * f.time).exp() * (38.0 * f.time).sin()
    } else {
        0.0
    };
    let at = Transform::from_translate(TIP.0 + shake, TIP.1).post_scale(s, s);
    let fill = FillRule::Winding;

    let far = f.tail.0.hypot(f.tail.1);
    if far > 4.0 && !f.calm {
        // A soft tail of shrinking dots, limited to what fits into the picture.
        let k = (84.0 / far).min(1.0);
        for i in 1..=30 {
            let part = i as f32 / 30.0;
            let (x, y) = (15.0 + f.tail.0 * k * part, 15.0 + f.tail.1 * k * part);
            let dot = PathBuilder::from_circle(x, y, 9.0 * (1.0 - part) + 1.5)?;
            map.fill_path(&dot, &ink(glow, 0.2 * (1.0 - part)), fill, at, None);
        }
    }
    let center = (16.0, 16.0);
    let mut halo = Paint {
        anti_alias: true,
        ..Default::default()
    };
    let tone = |a: u8| Color::from_rgba8(glow[0], glow[1], glow[2], a);
    halo.shader = RadialGradient::new(
        Point::from_xy(center.0, center.1),
        0.0,
        Point::from_xy(center.0, center.1),
        38.0,
        vec![
            GradientStop::new(0.0, tone(110)),
            GradientStop::new(1.0, tone(0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )?;
    map.fill_path(
        &PathBuilder::from_circle(center.0, center.1, 38.0)?,
        &halo,
        fill,
        at,
        None,
    );
    if f.mood == Mood::Listening {
        let breath = if f.calm { 0.0 } else { (f.time * 3.0).sin() };
        for (i, base) in [27.0, 38.0].into_iter().enumerate() {
            let radius = base + 9.0 * f.level.clamp(0.0, 1.0) * (i + 1) as f32 * 0.7 + breath;
            let ring = PathBuilder::from_circle(center.0, center.1, radius)?;
            map.stroke_path(
                &ring,
                &ink(glow, 0.75 - 0.35 * i as f32),
                &line(3.5),
                at,
                None,
            );
        }
    }
    if let Some(age) = f.ripple.filter(|a| *a < 0.45) {
        let part = age / 0.45;
        for (radius, width) in [(6.0 + 24.0 * part, 3.0), (3.0 + 12.0 * part, 2.0)] {
            let ring = PathBuilder::from_circle(0.0, 0.0, radius)?;
            map.stroke_path(
                &ring,
                &ink([10, 50, 38], 0.5 * (1.0 - part)),
                &line(width + 2.0),
                at,
                None,
            );
            map.stroke_path(&ring, &ink(glow, 1.0 - part), &line(width), at, None);
        }
    }

    // A folded paper dart. The tip is the exact place.
    let (tip, right, fold, left) = ((0.0, 0.0), (39.0, 14.5), (19.5, 19.5), (14.5, 39.0));
    let body = shape(&[tip, right, fold, left])?;
    map.stroke_path(&body, &ink([6, 40, 30], 0.35), &line(8.0), at, None);
    map.stroke_path(&body, &ink([255, 255, 255], 1.0), &line(5.5), at, None);
    map.fill_path(
        &shape(&[tip, right, fold])?,
        &ink(light, 1.0),
        fill,
        at,
        None,
    );
    map.fill_path(&shape(&[tip, fold, left])?, &ink(dark, 1.0), fill, at, None);
    if f.mood == Mood::Thinking && !f.calm {
        // Light that runs over the wings.
        let x = (f.time * 0.9).fract() * 90.0 - 25.0;
        let mut shine = Paint {
            anti_alias: true,
            ..Default::default()
        };
        let white = |a| Color::from_rgba8(255, 255, 255, a);
        shine.shader = LinearGradient::new(
            Point::from_xy(x - 12.0, x - 12.0),
            Point::from_xy(x + 12.0, x + 12.0),
            vec![
                GradientStop::new(0.0, white(0)),
                GradientStop::new(0.5, white(225)),
                GradientStop::new(1.0, white(0)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )?;
        map.fill_path(&body, &shine, fill, at, None);
    }
    let badge = at.pre_translate(32.0, 32.0);
    if matches!(f.mood, Mood::Paused | Mood::Error | Mood::Done) {
        let pop = if f.calm { 1.0 } else { (f.time * 7.0).min(1.0) };
        let badge = badge.pre_scale(pop.max(0.05), pop.max(0.05));
        let white = ink([255, 255, 255], 1.0);
        map.fill_path(
            &PathBuilder::from_circle(0.0, 0.0, 12.0)?,
            &white,
            fill,
            badge,
            None,
        );
        map.fill_path(
            &PathBuilder::from_circle(0.0, 0.0, 9.8)?,
            &ink(dark, 1.0),
            fill,
            badge,
            None,
        );
        let mut sign = PathBuilder::new();
        match f.mood {
            Mood::Paused => {
                for x in [-2.8, 2.8] {
                    sign.move_to(x, -3.6);
                    sign.line_to(x, 3.6);
                }
            }
            Mood::Error => {
                sign.move_to(0.0, -4.6);
                sign.line_to(0.0, 0.8);
                sign.move_to(0.0, 4.6);
                sign.line_to(0.0, 4.7);
            }
            _ => {
                sign.move_to(-4.4, 0.3);
                sign.line_to(-1.2, 3.6);
                sign.line_to(4.6, -3.4);
            }
        }
        map.stroke_path(&sign.finish()?, &white, &line(2.6), badge, None);
    }

    if let Some(words) = words.filter(|w| w.width > 0) {
        let text = words.width as f32 / s;
        let (w, h) = (text + 46.0, 32.0);
        let x = (TIP.0 + 16.0 - w / 2.0).clamp(3.0, (WIDE - w - 3.0).max(3.0));
        let y = 122.0;
        let page = Transform::from_scale(s, s);
        let back = pill(x, y, w, h)?;
        map.fill_path(&back, &ink([13, 27, 24], 0.95), fill, page, None);
        map.stroke_path(&back, &ink(glow, 0.45), &line(1.2), page, None);
        let dot = PathBuilder::from_circle(x + 18.0, y + h / 2.0, 4.2)?;
        map.fill_path(&dot, &ink(glow, 1.0), fill, page, None);
        let left = ((x + 30.0) * s) as u32;
        let top = ((y + h / 2.0) * s) as i32 - words.height as i32 / 2;
        let (mw, mh) = (map.width(), map.height());
        let pixels = map.pixels_mut();
        for row in 0..words.height {
            for col in 0..words.width {
                let (px, py) = (left + col, top + row as i32);
                if px >= mw || !(0..mh as i32).contains(&py) {
                    continue;
                }
                let a = u32::from(words.ink[(row * words.width + col) as usize]);
                let p = &mut pixels[(py as u32 * mw + px) as usize];
                let mix = |old: u8, new: u32| ((new * a + u32::from(old) * (255 - a)) / 255) as u8;
                let alpha = mix(p.alpha(), 255);
                if let Some(new) = PremultipliedColorU8::from_rgba(
                    mix(p.red(), 236).min(alpha),
                    mix(p.green(), 253).min(alpha),
                    mix(p.blue(), 245).min(alpha),
                    alpha,
                ) {
                    *p = new;
                }
            }
        }
    }
    Some(map)
}
/// A flight that starts fast and lands softly. `part` runs from 0 to 1.
pub fn ease(part: f32) -> f32 {
    1.0 - (1.0 - part.clamp(0.0, 1.0)).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [&str; 7] = [
        "idle",
        "listening",
        "thinking",
        "working",
        "paused",
        "error",
        "done",
    ];
    fn frame(mood: Mood) -> Frame {
        Frame {
            mood,
            time: 0.5,
            level: 0.6,
            scale: 2.0,
            tail: if mood == Mood::Working {
                (120.0, 60.0)
            } else {
                (0.0, 0.0)
            },
            ripple: None,
            calm: false,
        }
    }
    #[test]
    fn every_mood_looks_different_and_points_with_its_tip() {
        let words = Words {
            width: 160,
            height: 22,
            ink: vec![255; 160 * 22],
        };
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for name in ALL {
            let mood = Mood::named(name).unwrap();
            let map = draw(&frame(mood), (mood != Mood::Idle).then_some(&words)).unwrap();
            if let Some(folder) = std::env::var_os("DASH_PICTURES") {
                map.save_png(std::path::Path::new(&folder).join(format!("{name}.png")))
                    .unwrap();
            }
            // Just inside the tip is the pointer, the corners stay free.
            let at = |x: f32, y: f32| map.pixel((x * 2.0) as u32, (y * 2.0) as u32).unwrap();
            assert_eq!(at(TIP.0 + 8.0, TIP.1 + 6.0).alpha(), 255, "{name}");
            assert_eq!(at(1.0, 1.0).alpha(), 0);
            assert_eq!(at(WIDE - 2.0, HIGH - 2.0).alpha(), 0);
            assert!(!seen.contains(&map.data().to_vec()), "{name}");
            seen.push(map.data().to_vec());
        }
        assert_eq!(Mood::named("angry"), None);
    }
    #[test]
    fn long_text_and_large_screens_stay_inside() {
        let width = (TEXT * 3.0) as u32;
        let words = Words {
            width,
            height: 60,
            ink: vec![200; width as usize * 60],
        };
        let mut f = frame(Mood::Done);
        f.scale = 3.0;
        f.ripple = Some(0.2);
        let map = draw(&f, Some(&words)).unwrap();
        assert_eq!((map.width(), map.height()), (960, 540));
        for y in 0..540 {
            assert_eq!(map.pixel(959, y).unwrap().alpha(), 0);
        }
    }
    #[test]
    fn flights_land_exactly() {
        assert_eq!((ease(0.0), ease(1.0), ease(9.0)), (0.0, 1.0, 1.0));
        assert!(ease(0.5) > 0.8);
    }
}
