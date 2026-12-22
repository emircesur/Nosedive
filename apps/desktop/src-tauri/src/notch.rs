//! Compact strip at the top of the display that holds the window. It only moves
//! and sizes the existing window, so consent, focus and approval checks stay the same.
use tauri::{PhysicalPosition, PhysicalRect, PhysicalSize, WebviewWindow};

const WIDTH: std::ops::RangeInclusive<f64> = 200.0..=560.0;
const HEIGHT: std::ops::RangeInclusive<f64> = 36.0..=440.0;

fn place(
    area: &PhysicalRect<i32, u32>,
    scale: f64,
    width: f64,
    height: f64,
) -> Option<(PhysicalSize<u32>, PhysicalPosition<i32>)> {
    if !WIDTH.contains(&width) || !HEIGHT.contains(&height) || !scale.is_finite() || scale <= 0. {
        return None;
    }
    let size = PhysicalSize::new(
        ((width * scale).ceil() as u32).min(area.size.width),
        ((height * scale).ceil() as u32).min(area.size.height),
    );
    let left = area.position.x + ((area.size.width - size.width) / 2) as i32;
    Some((size, PhysicalPosition::new(left, area.position.y)))
}

#[tauri::command]
pub fn notch(window: WebviewWindow, width: f64, height: f64) -> Result<(), &'static str> {
    if window.label() != "main" {
        return Err("denied");
    }
    let screen = window
        .current_monitor()
        .map_err(|_| "screen")?
        .ok_or("screen")?;
    let (size, position) =
        place(screen.work_area(), screen.scale_factor(), width, height).ok_or("size")?;
    window.set_size(size).map_err(|_| "size")?;
    window.set_position(position).map_err(|_| "position")
}

#[test]
fn stays_centered_inside_the_work_area() {
    let area = |x, y, w, h| PhysicalRect {
        position: PhysicalPosition::new(x, y),
        size: PhysicalSize::new(w, h),
    };
    let (size, at) = place(&area(0, 0, 1920, 1040), 1., 480., 200.).unwrap();
    assert_eq!((size.width, size.height, at.x, at.y), (480, 200, 720, 0));
    // A second display on the left with a taskbar at the top and 150% scaling.
    let (size, at) = place(&area(-2560, 48, 2560, 1392), 1.5, 480., 60.).unwrap();
    assert_eq!((size.width, size.height, at.x, at.y), (720, 90, -1640, 48));
    // Never wider than a small display.
    let (size, at) = place(&area(0, 0, 640, 480), 2., 480., 300.).unwrap();
    assert_eq!((size.width, size.height, at.x), (640, 480, 0));
    for (w, h) in [
        (f64::NAN, 60.),
        (480., f64::INFINITY),
        (0., 60.),
        (480., 2000.),
    ] {
        assert!(place(&area(0, 0, 1920, 1080), 1., w, h).is_none());
    }
}
