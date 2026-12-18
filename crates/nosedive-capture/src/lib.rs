//! Opt-in local capture. Pixels stay in a short-lived ring, never in serializable events.
use image::{DynamicImage, RgbaImage, codecs::jpeg::JpegEncoder, imageops::FilterType};
use std::{
    collections::VecDeque,
    time::{SystemTime, UNIX_EPOCH},
};
use xcap::{Monitor, Window};

#[derive(Debug, Clone, Copy)]
pub enum Source {
    Display(usize),
    Window(u32),
}

pub struct Capture {
    source: Device,
}
enum Device {
    Monitor(Monitor),
    Window(Window, u32),
}

pub struct Frame {
    pub size: (u32, u32),
    pub original: (u32, u32),
    pub timestamp_ms: u128,
    jpeg: Vec<u8>,
}
impl Frame {
    pub fn encoded_size(&self) -> usize {
        self.jpeg.len()
    }
    pub fn original_point(&self, x: u32, y: u32) -> Option<(u32, u32)> {
        if x >= self.size.0 || y >= self.size.1 {
            return None;
        }
        Some((
            (u64::from(x) * u64::from(self.original.0) / u64::from(self.size.0)) as u32,
            (u64::from(y) * u64::from(self.original.1) / u64::from(self.size.1)) as u32,
        ))
    }
}

pub fn displays() -> Result<Vec<(u32, u32, f32)>, &'static str> {
    Monitor::all()
        .map_err(|_| "cannot enumerate displays")?
        .into_iter()
        .map(|m| {
            Ok((
                m.width().map_err(|_| "unknown width")?,
                m.height().map_err(|_| "unknown height")?,
                m.scale_factor().map_err(|_| "unknown scale")?,
            ))
        })
        .collect()
}

impl Capture {
    pub fn open(source: Source) -> Result<Self, &'static str> {
        Ok(Self {
            source: match source {
                Source::Display(index) => Device::Monitor(
                    Monitor::all()
                        .map_err(|_| "screen capture unavailable")?
                        .into_iter()
                        .nth(index)
                        .ok_or("unknown display")?,
                ),
                Source::Window(id) => {
                    let window = Window::all()
                        .map_err(|_| "window capture unavailable")?
                        .into_iter()
                        .find(|w| w.id().ok() == Some(id))
                        .ok_or("window not found")?;
                    let pid = window.pid().map_err(|_| "unknown window owner")?;
                    Device::Window(window, pid)
                }
            },
        })
    }
    pub fn next(&self, ring: &mut Ring) -> Result<bool, &'static str> {
        let pixels = match &self.source {
            Device::Monitor(m) => m.capture_image(),
            Device::Window(w, pid) => {
                if w.pid().ok() != Some(*pid) || w.is_minimized().unwrap_or(true) {
                    return Err("window unavailable or changed owner");
                }
                let image = w.capture_image();
                if w.pid().ok() != Some(*pid) {
                    return Err("window changed owner");
                }
                image
            }
        }
        .map_err(|_| "capture failed. Check screen permissions and the desktop session.")?;
        ring.push(pixels)
    }
}

#[derive(Default)]
pub struct Ring {
    frames: VecDeque<Frame>,
    previous: Option<[u8; 256]>,
}

impl Ring {
    pub fn latest(&self) -> Option<&Frame> {
        self.frames.back()
    }
    pub fn push(&mut self, pixels: RgbaImage) -> Result<bool, &'static str> {
        let original = pixels.dimensions();
        if pixels.is_empty() {
            return Err("empty frame");
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "clock unavailable")?
            .as_millis();
        let sample = DynamicImage::ImageRgba8(pixels);
        let mut hash = [0u8; 256];
        let rgba = sample.as_rgba8().ok_or("unsupported pixel format")?;
        // Sample at the center of each cell. Tiny changes may be skipped, so this
        // hash must never be used as an authorization or freshness token.
        for (i, out) in hash.iter_mut().enumerate() {
            let x = (2 * (i as u32 % 16) + 1) * original.0 / 32;
            let y = (2 * (i as u32 / 16) + 1) * original.1 / 32;
            let [r, g, b, _] = rgba.get_pixel(x, y).0;
            *out = ((u16::from(r) * 3 + u16::from(g) * 6 + u16::from(b)) / 10) as u8;
        }
        if self.latest().is_some_and(|f| f.original == original)
            && self
                .previous
                .is_some_and(|old| old.iter().zip(hash).all(|(&a, b)| a.abs_diff(b) < 3))
        {
            return Ok(false);
        }
        let reduced = if original.0.max(original.1) > 1280 {
            sample.resize(1280, 1280, FilterType::Nearest)
        } else {
            sample
        };
        let rgb = reduced.into_rgb8();
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 78)
            .encode_image(&rgb)
            .map_err(|_| "JPEG encoding failed")?;
        if self.frames.len() >= 3 {
            self.frames.pop_front();
        }
        self.frames.push_back(Frame {
            size: rgb.dimensions(),
            original,
            timestamp_ms: stamp,
            jpeg,
        });
        self.previous = Some(hash);
        Ok(true)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn change_gate_and_bounded_storage() {
        let mut ring = Ring::default();
        for shade in [2, 55, 110, 163, 255] {
            let img = RgbaImage::from_pixel(40, 20, image::Rgba([shade; 4]));
            assert!(ring.push(img.clone()).unwrap());
            assert!(!ring.push(img).unwrap());
        }
        assert_eq!(ring.frames.len(), 3);
        let frame = ring.latest().unwrap();
        assert!(frame.jpeg.starts_with(&[255, 216]));
        assert!(ring.push(RgbaImage::new(2560, 120)).unwrap());
        let frame = ring.latest().unwrap();
        assert_eq!(frame.size, (1280, 60));
        assert_eq!(frame.original_point(50, 20), Some((100, 40)));
        assert_eq!(frame.original_point(1280, 20), None);
    }
}
