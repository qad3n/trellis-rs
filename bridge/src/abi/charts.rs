use super::canvas::{area, placed};
use crate::array;
use crate::text::{Text, borrowed};
use trellis_gui::{Scale, Ui};

// a chart that fills a rect
fn chart(name: &str, key: Text, rect: *const [f32; 4], add: impl FnOnce(&mut Ui<'_>, f32)) {
    placed(name, key, rect, |ui| {
        add(ui, area(rect).h);
        0
    });
}

// each name with its value, names past the values stay out
fn named<'a>(names: &'a [String], values: *const f32, count: i32) -> Vec<(&'a str, f64)> {
    let values: &[f32] = array::view(values, count);
    borrowed(names).into_iter().zip(values.iter().copied().map(f64::from)).collect()
}

// one line per name, count points each lie line after line in the values
#[unsafe(no_mangle)]
pub extern "C" fn ui_plot_at(key: Text, rect: *const [f32; 4], names: Text, values: *const f32, count: i32, own: i32) {
    chart("ui_plot_at", key, rect, |ui, height| {
        let names: Vec<String> = names.list();
        let lines: i32 = i32::try_from(names.len()).unwrap_or(0);
        let values: Vec<f64> =
            array::view(values, count.max(0).saturating_mul(lines)).iter().copied().map(f64::from).collect();
        let runs: Vec<(&str, &[f64])> =
            borrowed(&names).into_iter().zip(values.chunks_exact(count.max(1) as usize)).collect();
        let scale: Scale = if own != 0 { Scale::Own } else { Scale::Shared };
        ui.plot(&runs, scale, height);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_bars_at(key: Text, rect: *const [f32; 4], names: Text, values: *const f32, count: i32) {
    chart("ui_bars_at", key, rect, |ui, height| {
        let names: Vec<String> = names.list();
        ui.bars(&named(&names, values, count), height);
    });
}

// one bar split by the share of each value
#[unsafe(no_mangle)]
pub extern "C" fn ui_shares_at(key: Text, rect: *const [f32; 4], names: Text, values: *const f32, count: i32) {
    chart("ui_shares_at", key, rect, |ui, height| {
        let names: Vec<String> = names.list();
        ui.shares(&named(&names, values, count), height);
    });
}
