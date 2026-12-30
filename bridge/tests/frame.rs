#![allow(unsafe_code, clippy::unwrap_used, clippy::panic)]

use std::cell::{Cell, RefCell};
use uicore::{
    FrameInput, FrameOutput, Host, Part, Press, Session, Text, ui_answer, ui_begin_reveal, ui_buttons, ui_close,
    ui_dropdown, ui_end_reveal, ui_field, ui_frame, ui_header, ui_key, ui_keybind, ui_menu_add, ui_menu_open,
    ui_menu_rect, ui_menu_selected, ui_menu_title, ui_mouse, ui_open, ui_page, ui_pointer, ui_slider, ui_toggle,
    ui_toggle_parts, ui_type,
};

const SIZE: (u32, u32) = (1920, 1080);
const STEP: f64 = 0.05;
const NONE: Text = Text { m_data: std::ptr::null(), m_length: 0 };

struct Values {
    m_on: i32,
    m_tinted: i32,
    m_speed: f32,
    m_mode: i32,
    m_name: String,
    m_keys: [i32; 4],
    m_clicked: i32,
}

thread_local! {
    static VALUES: RefCell<Values> = const {
        RefCell::new(Values {
            m_on: 0,
            m_tinted: 1,
            m_speed: 2.0,
            m_mode: 0,
            m_name: String::new(),
            m_keys: [105, 0, 0, 0],
            m_clicked: -1,
        })
    };
    static LOGGED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static BLOCKS: Cell<usize> = const { Cell::new(0) };
}

fn text<R>(source: &str, run: impl FnOnce(Text) -> R) -> R {
    let units: Vec<u16> = source.encode_utf16().collect();
    run(Text { m_data: units.as_ptr(), m_length: units.len() as i32 })
}

fn read(text: Text) -> String {
    if text.m_length == 0 {
        return String::new();
    }

    // SAFETY: the library keeps its text until the next call
    let units: &[u16] = unsafe { std::slice::from_raw_parts(text.m_data, text.m_length as usize) };
    String::from_utf16_lossy(units)
}

extern "C" fn page(_: i32, _: i32) { ui_page(2); }

extern "C" fn block(index: i32) {
    BLOCKS.set(BLOCKS.get() + 1);

    VALUES.with_borrow_mut(|values| {
        if index == 1 {
            text("Other", |title| ui_header(title, NONE, NONE));
            return;
        }

        text("Options", |title| ui_header(title, NONE, NONE));
        text("Enabled", |label| ui_toggle(&mut values.m_on, label, NONE, 1));
        text("Speed", |label| ui_slider(&mut values.m_speed, label, NONE, 1, 0.0, 4.0, 0.0, 1, NONE));
        text("Low\u{1F}High", |options| {
            text("Mode", |label| {
                text("R", |end| ui_dropdown(&mut values.m_mode, label, NONE, 1, options, end, NONE));
            });
        });
        let name: String = values.m_name.clone();
        let flags: i32 = text("Name", |label| text(&name, |value| ui_field(label, value, NONE, NONE, 1, 0, 6)));
        if flags & 1 != 0 {
            values.m_name = read(ui_answer());
        }

        text("Key", |label| ui_keybind(&mut values.m_keys, std::ptr::null_mut(), label, NONE, 1, NONE));

        let shown: i32 = text("more", |key| ui_begin_reveal(key, values.m_on));
        if shown != 0 {
            let mut parts: [Part; 1] = [swatch()];
            text("Tinted", |label| {
                ui_toggle_parts(&mut values.m_tinted, label, NONE, 1, parts.as_mut_ptr(), 1);
            });
        }
        ui_end_reveal();

        text("Save", |save| {
            text("Load", |load| {
                let presses: [Press; 2] = [press(save), press(load)];
                let clicked: i32 = ui_buttons(presses.as_ptr(), 2);
                if clicked >= 0 {
                    values.m_clicked = clicked;
                }
            });
        });
    });
}

fn press(label: Text) -> Press { Press { m_label: label, m_tip: NONE, m_tone: 0, m_enabled: 1 } }

fn swatch() -> Part {
    Part {
        m_kind: 0,
        m_changed: 0,
        m_color: [1.0, 0.0, 0.0, 1.0],
        m_index: 0,
        m_count: 0,
        m_chosen: std::ptr::null_mut(),
        m_states: std::ptr::null_mut(),
        m_options: NONE,
        m_names: NONE,
        m_hints: NONE,
        m_tip: NONE,
        m_keys: [0; 4],
        m_inactive: 0,
        m_pinned: 0,
        m_rainbow: 0,
        m_speed: 0.0,
    }
}

extern "C" fn overlay() {}

extern "C" fn copy(_: Text) {}

extern "C" fn paste() -> Text { NONE }

extern "C" fn log(_: i32, line: Text) { LOGGED.with_borrow_mut(|logged| logged.push(read(line))); }

struct Stage {
    m_session: *mut Session,
    m_seconds: f64,
}

impl Stage {
    fn new() -> Self {
        let host: Host =
            Host { m_page: page, m_block: block, m_overlay: overlay, m_copy: copy, m_paste: paste, m_log: log };
        let session: *mut Session =
            text("MENU", |title| ui_open(&host, title, std::ptr::null(), 0, std::ptr::null(), 0));
        assert!(!session.is_null());

        text("MAIN", |label| text("One\u{1F}Two", |subs| ui_menu_add(session, label, subs, 0)));
        text("MENU", |title| ui_menu_title(session, title, NONE, 0, NONE));

        ui_menu_open(session, 1);

        ui_focus(session);
        Self { m_session: session, m_seconds: 0.0 }
    }

    fn frame(&mut self) -> FrameOutput {
        self.m_seconds += STEP;

        let input: FrameInput =
            FrameInput { m_width: SIZE.0, m_height: SIZE.1, m_scale: 1.0, m_renew: 0, m_seconds: self.m_seconds };
        let mut output: FrameOutput = FrameOutput::default();
        ui_frame(self.m_session, &input, &mut output);
        output
    }

    fn settle(&mut self) -> FrameOutput {
        for _ in 0..60 {
            self.frame();
        }
        self.frame()
    }

    fn click(&mut self, x: f32, y: f32) -> FrameOutput {
        ui_pointer(self.m_session, x, y, 1);

        self.frame();

        ui_mouse(self.m_session, 0, 1);

        self.frame();

        ui_mouse(self.m_session, 0, 0);
        self.frame()
    }

    // presses every spot of a grid over the menu until something holds
    fn search(&mut self, done: impl Fn(&FrameOutput) -> bool) -> bool {
        let mut rect: [f32; 4] = [0.0; 4];
        assert_eq!(ui_menu_rect(self.m_session, &mut rect), 1);

        let [left, top, width, height]: [f32; 4] = rect;
        let mut y: f32 = top + 60.0;
        while y < top + height {
            let mut x: f32 = left + 180.0;
            while x < left + width {
                let output: FrameOutput = self.click(x, y);
                if done(&output) {
                    return true;
                }
                x += 60.0;
            }
            y += 10.0;
        }
        false
    }
}

fn ui_focus(session: *mut Session) { uicore::ui_focus(session, 1); }

impl Drop for Stage {
    fn drop(&mut self) { ui_close(self.m_session); }
}

#[test]
fn aMenuPageDrawsAndAnswersInput() {
    let mut stage: Stage = Stage::new();
    let first: FrameOutput = stage.frame();
    assert!(first.m_textureCount > 0 && first.m_changed == 1);

    let still: FrameOutput = stage.settle();
    assert_eq!((still.m_changed, still.m_textureCount, still.m_opened), (0, 0, 1));

    assert!(still.m_quads > 100 && still.m_batchCount >= 1);
    assert!(still.m_bounds[2] > 400.0 && still.m_bounds[3] > 400.0);
    assert!(BLOCKS.get() > 0);

    assert_eq!(ui_menu_selected(stage.m_session), 0);

    assert!(stage.search(|_| VALUES.with_borrow(|values| values.m_on == 1)));

    assert_eq!(stage.frame().m_covered, 1);

    stage.settle();

    assert!(stage.search(|_| VALUES.with_borrow(|values| values.m_clicked == 1)));

    LOGGED.with_borrow(|logged| assert!(logged.is_empty(), "{logged:?}"));
}

#[test]
fn typedTextReachesAFieldAndStopsAtItsLimit() {
    let mut stage: Stage = Stage::new();
    stage.settle();

    assert!(stage.search(|output| output.m_typing == 1));

    text("abcdefgh", |letters| ui_type(stage.m_session, letters));

    ui_key(stage.m_session, 97, 1, 0);

    stage.frame();

    VALUES.with_borrow(|values| assert_eq!(values.m_name, "abcdef"));
}
