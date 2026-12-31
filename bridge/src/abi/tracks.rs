use super::canvas::{area, give};
use crate::array;
use crate::guard::guard;
use trellis_core::math::Rect;
use trellis_gui::{Axis, Track, fit};

// cells down when vertical, empty rect for tracks without room
#[unsafe(no_mangle)]
pub extern "C" fn ui_fit(
    rect: *const [f32; 4],
    vertical: i32,
    gap: f32,
    tracks: *const Track,
    count: i32,
    out: *mut [f32; 4],
) {
    guard("ui_fit", || {
        let axis: Axis = if vertical != 0 {
            Axis::Vertical
        } else {
            Axis::Horizontal
        };
        let cells: Vec<Option<Rect>> = fit(area(rect), axis, gap, array::view(tracks, count));
        for (out, cell) in array::edit(out, count).iter_mut().zip(cells) {
            give(out, cell.unwrap_or_default());
        }
    });
}
