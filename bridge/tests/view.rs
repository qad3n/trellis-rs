#![allow(unsafe_code, clippy::unwrap_used)]

use std::cell::Cell;
use uicore::*;

const NONE: Text = Text { m_data: std::ptr::null(), m_length: 0 };
const INK: [f32; 4] = [1.0, 0.5, 0.2, 1.0];
const VIEWS: [(&str, f32); 2] = [("list", 100.0), ("detail", 400.0)];
// frame short enough to see fade
const STEP: f64 = 0.005;

thread_local! {
    static SHOWN: Cell<usize> = const { Cell::new(0) };
}

fn text<R>(source: &str, run: impl FnOnce(Text) -> R) -> R {
    let units: Vec<u16> = source.encode_utf16().collect();
    run(Text { m_data: units.as_ptr(), m_length: units.len() as i32 })
}

extern "C" fn page(_: i32, _: i32) {}

extern "C" fn block(_: i32) {}

extern "C" fn overlay() {
    let (name, x): (&str, f32) = VIEWS[SHOWN.get()];
    text("switch", |key| text(name, |view| ui_begin_view(key, view)));

    ui_fill(&[x, 100.0, 50.0, 50.0], 0.0, &INK);

    ui_end();
}

extern "C" fn copy(_: Text) {}

extern "C" fn paste() -> Text { NONE }

extern "C" fn log(_: i32, _: Text) {}

struct Stage(*mut Session, f64);

impl Stage {
    // most quads any of these frames drew and what the last one drew
    fn quads(&mut self, count: usize) -> (i32, i32) {
        let (mut most, mut last): (i32, i32) = (0, 0);
        for _ in 0..count {
            self.1 += STEP;

            let input: FrameInput =
                FrameInput { m_width: 1920, m_height: 1080, m_scale: 1.0, m_renew: 0, m_seconds: self.1 };
            let mut output: FrameOutput = FrameOutput::default();
            ui_frame(self.0, &input, &mut output);

            last = output.m_quads;
            most = most.max(last);
        }
        (most, last)
    }
}

#[test]
fn aSwitchedViewFadesOutUnderTheNextOne() {
    let host: Host =
        Host { m_page: page, m_block: block, m_overlay: overlay, m_copy: copy, m_paste: paste, m_log: log };
    let session: *mut Session = text("MENU", |title| ui_open(&host, title, std::ptr::null(), 0, std::ptr::null(), 0));
    let mut stage: Stage = Stage(session, 0.0);
    let (_, still): (i32, i32) = stage.quads(200);
    assert!(still > 0);

    for shown in [1, 0] {
        SHOWN.set(shown);

        assert_eq!(stage.quads(200), (still * 2, still));
    }

    ui_close(session);
}
