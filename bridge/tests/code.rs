#![allow(unsafe_code, clippy::unwrap_used, clippy::panic)]

use std::cell::RefCell;
use uicore::*;

const NONE: Text = Text { m_data: std::ptr::null(), m_length: 0 };
const DOWN: i32 = 274;
const LEFT: i32 = 276;
const FREE: i32 = 0;
const HELD: i32 = 1;
const TAKE: i32 = 2;

#[derive(Default)]
struct Seen {
    m_room: [f32; 4],
    m_code: String,
    m_caret: Caret,
    m_field: String,
    m_state: i32,
    m_wanted: bool,
    m_popup: bool,
    // presses of the down key the page got, plain and while typing
    m_plain: i32,
    m_typing: i32,
    m_loose: String,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::new(Seen::default());
    static LOGGED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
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

extern "C" fn page(_: i32, _: i32) {
    SEEN.with_borrow_mut(|seen| {
        ui_room(&mut seen.m_room);

        let [x, y, width, _]: [f32; 4] = seen.m_room;
        let line = |row: f32| [x, y + row * 30.0, width, 28.0];

        if ui_take_text() != 0 {
            seen.m_loose.push_str(&read(ui_answer()));
        }
        seen.m_plain += ui_take_key(DOWN, 0, 0);
        seen.m_typing += ui_take_key(DOWN, 0, 1);

        let code: String = seen.m_code.clone();
        let caret: &mut Caret = &mut seen.m_caret;
        let flags: i32 = text("line", |key| text(&code, |value| ui_code_at(key, &line(0.0), value, 8, caret)));
        if flags & 1 != 0 {
            seen.m_code = read(ui_answer());
        }

        if std::mem::take(&mut seen.m_wanted) {
            text("name", |key| ui_field_focus(key));
        }

        let typed: String = seen.m_field.clone();
        seen.m_state =
            text("name", |key| text(&typed, |value| ui_field_at(key, &line(1.0), value, NONE, NONE, 1, 0, 0)));
        if seen.m_state & 1 != 0 {
            seen.m_field = read(ui_answer());
        }

        text("pop", |key| {
            if std::mem::take(&mut seen.m_popup) {
                ui_popup_set(key, 1);
            }

            if ui_begin_popup(key, &line(3.0), 200.0, 60.0, &mut [0.0; 4]) != 0 {
                ui_end();
            }
        });
    });
}

extern "C" fn block(_: i32) {}

extern "C" fn overlay() {}

extern "C" fn copy(_: Text) {}

extern "C" fn paste() -> Text { NONE }

extern "C" fn log(_: i32, line: Text) { LOGGED.with_borrow_mut(|logged| logged.push(read(line))); }

struct Stage(*mut Session, f64);

impl Stage {
    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.1 += 0.05;

            let input: FrameInput =
                FrameInput { m_width: 1920, m_height: 1080, m_scale: 1.0, m_renew: 0, m_seconds: self.1 };
            let mut output: FrameOutput = FrameOutput::default();
            ui_frame(self.0, &input, &mut output);
        }
    }

    fn press(&mut self, x: f32, y: f32) {
        ui_pointer(self.0, x, y, 1);

        self.frames(2);

        ui_mouse(self.0, 0, 1);

        self.frames(1);
    }

    fn click(&mut self, x: f32, y: f32) {
        self.press(x, y);

        ui_mouse(self.0, 0, 0);

        self.frames(2);
    }

    fn key(&mut self, code: i32) {
        ui_key(self.0, code, 1, 0);

        self.frames(1);

        ui_key(self.0, code, 0, 0);

        self.frames(2);
    }

    fn write(&mut self, letters: &str) {
        text(letters, |letters| ui_type(self.0, letters));

        self.frames(2);
    }
}

fn caret() -> (i32, i32, i32) {
    SEEN.with_borrow(|seen| (seen.m_caret.m_caret, seen.m_caret.m_anchor, seen.m_caret.m_focus))
}

fn place(at: i32, anchor: i32, focus: i32) {
    SEEN.with_borrow_mut(|seen| seen.m_caret = Caret { m_caret: at, m_anchor: anchor, m_focus: focus });
}

#[test]
fn aHostEditsALineOfCode() {
    let host: Host =
        Host { m_page: page, m_block: block, m_overlay: overlay, m_copy: copy, m_paste: paste, m_log: log };
    let session: *mut Session = text("MENU", |title| ui_open(&host, title, std::ptr::null(), 0, std::ptr::null(), 0));
    text("MAIN", |label| ui_menu_add(session, label, NONE, 1));

    ui_menu_open(session, 1);

    ui_focus(session, 1);

    SEEN.with_borrow_mut(|seen| seen.m_code = "\ta😀b".to_string());

    let mut stage: Stage = Stage(session, 0.0);
    stage.frames(60);

    let [x, y, _, _]: [f32; 4] = SEEN.with_borrow(|seen| seen.m_room);
    assert_eq!(caret(), (0, 0, FREE));

    // no field has the keyboard so the page gets it all
    stage.write("up");
    stage.key(DOWN);

    SEEN.with_borrow(|seen| assert_eq!((seen.m_loose.as_str(), seen.m_plain, seen.m_typing), ("up", 1, 0)));

    // the caret counts utf 16 units and nothing is selected on the way in
    place(4, 4, TAKE);

    stage.frames(1);

    assert_eq!(caret(), (4, 4, HELD));

    stage.write("x");

    SEEN.with_borrow(|seen| assert_eq!((seen.m_code.as_str(), seen.m_loose.as_str()), ("\ta😀xb", "up")));

    assert_eq!(caret(), (5, 5, HELD));

    stage.key(LEFT);
    stage.key(LEFT);

    assert_eq!(caret(), (2, 2, HELD));

    // only the asking page takes a key from a line that is typed in
    stage.key(DOWN);

    SEEN.with_borrow(|seen| assert_eq!((seen.m_plain, seen.m_typing), (1, 1)));

    place(5, 1, HELD);

    stage.write("yz");

    SEEN.with_borrow(|seen| assert_eq!(seen.m_code, "\tyzb"));

    stage.write("123456789");

    SEEN.with_borrow(|seen| assert_eq!(seen.m_code.chars().count(), 8));

    // the first half of a tab is before it, the second behind it
    stage.click(x + 2.0, y + 14.0);

    assert_eq!(caret(), (0, 0, HELD));

    stage.click(x + 300.0, y + 14.0);

    assert_eq!(caret(), (8, 8, HELD));

    // a field that takes the keyboard leaves the line without it
    stage.click(x + 20.0, y + 44.0);

    assert_eq!(caret().2, FREE);

    place(0, 0, FREE);

    // pressed in the frame the line takes the keyboard
    ui_pointer(session, x + 300.0, y + 14.0, 1);

    stage.frames(2);
    place(0, 0, TAKE);
    ui_mouse(session, 0, 1);

    stage.frames(1);

    ui_mouse(session, 0, 0);

    stage.frames(2);

    assert_eq!(caret(), (8, 8, HELD));

    place(8, 8, FREE);

    stage.frames(2);

    // asked for by a press beside the line
    ui_pointer(session, x + 20.0, y + 200.0, 1);

    stage.frames(2);
    place(3, 3, TAKE);
    ui_mouse(session, 0, 1);

    stage.frames(1);

    ui_mouse(session, 0, 0);

    stage.frames(2);

    assert_eq!(caret(), (3, 3, HELD));

    place(8, 8, FREE);

    stage.frames(2);

    SEEN.with_borrow_mut(|seen| seen.m_wanted = true);

    stage.frames(2);
    stage.write("name");

    SEEN.with_borrow(|seen| assert!(seen.m_field == "name" && seen.m_state & 16 != 0));

    // an open popup keeps the keys from the page below
    SEEN.with_borrow_mut(|seen| seen.m_popup = true);

    stage.frames(4);
    stage.key(DOWN);
    stage.write("more");

    SEEN.with_borrow(|seen| assert_eq!((seen.m_loose.as_str(), seen.m_plain, seen.m_typing), ("up", 1, 1)));

    LOGGED.with_borrow(|logged| assert!(logged.is_empty(), "{logged:?}"));

    ui_close(session);
}
