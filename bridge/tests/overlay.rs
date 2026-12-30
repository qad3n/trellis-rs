#![allow(unsafe_code, clippy::unwrap_used, clippy::panic)]

use std::cell::RefCell;
use uicore::*;

const NONE: Text = Text { m_data: std::ptr::null(), m_length: 0 };
const CLEAR: [f32; 4] = [0.0; 4];
const SIZE: [f32; 2] = [400.0, 200.0];
const WORDS: &str = "<size=20>😀 ab</size> <b>second</b> line";
const PLAIN: i32 = 1 << 8;
const TAKE: i32 = 2;
// one pixel picture
const PIXEL: [u8; 70] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49,
    0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0xF8, 0xDF, 0xE0, 0xF0, 0x1F, 0x00, 0x07, 0x00, 0x02, 0xBF, 0xF4, 0x89, 0xD5,
    0xF2, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[derive(Default)]
struct Seen {
    m_window: bool,
    m_backdrop: bool,
    m_present: bool,
    m_light: f32,
    m_band: [f32; 4],
    m_body: [f32; 4],
    m_below: i32,
    m_inside: i32,
    m_loose: i32,
    m_line: String,
    m_caret: Caret,
    m_spots: Vec<[f32; 2]>,
    m_indices: Vec<i32>,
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

extern "C" fn page(_: i32, _: i32) {}

extern "C" fn block(_: i32) {}

fn spot(words: &str, style: i32, width: f32, index: i32) -> [f32; 2] {
    let mut at: [f32; 2] = [-1.0; 2];
    text(words, |words| ui_spot(words, style, width, index, &mut at));
    at
}

extern "C" fn overlay() {
    SEEN.with_borrow_mut(|seen| {
        seen.m_light = text("row", |key| ui_presence(key, i32::from(seen.m_present), 100.0));
        seen.m_below = text("below", |key| ui_touch(key, &[0.0, 0.0, 1920.0, 1080.0]));

        // tags count, a line break moves down and a slot keeps its size
        let ends: i32 = WORDS.encode_utf16().count() as i32;
        seen.m_spots = [0, 9, 11, 12, 25, ends].map(|index| spot(WORDS, 0, 60.0, index)).to_vec();
        seen.m_spots.push(spot("<b>a", PLAIN, 0.0, 3));

        seen.m_indices = seen
            .m_spots
            .iter()
            .take(5)
            .map(|[x, y]| text(WORDS, |words| ui_index(words, 0, 60.0, x + 1.0, y + 1.0)))
            .collect();
        seen.m_indices.push(text(WORDS, |words| ui_index(words, 0, 60.0, -1.0, 1.0)));
        seen.m_indices.push(text(WORDS, |words| ui_index(words, 0, 60.0, 1.0, 900.0)));

        if seen.m_backdrop {
            ui_backdrop_at(&[10.0, 10.0, 50.0, 50.0]);
        }

        if !seen.m_window {
            return;
        }

        text("window", |key| {
            text("Title", |title| ui_begin_window(key, title, &SIZE, &mut seen.m_band, &mut seen.m_body));
        });

        let [x, y, width, _]: [f32; 4] = seen.m_body;
        seen.m_inside = text("inside", |key| ui_touch(key, &[x, y + 100.0, width, 100.0]));

        let line: String = seen.m_line.clone();
        let caret: &mut Caret = &mut seen.m_caret;
        let flags: i32 = text("line", |key| {
            text(&line, |value| ui_line_at(key, &[x, y, width, 30.0], value, 0, caret, 0, 24.0, &CLEAR))
        });
        if flags & 1 != 0 {
            seen.m_line = read(ui_answer());
        }

        ui_end();

        seen.m_loose += ui_take_key('c' as i32, 0, 0);
    });
}

extern "C" fn copy(_: Text) {}

extern "C" fn paste() -> Text { NONE }

extern "C" fn log(_: i32, line: Text) { LOGGED.with_borrow_mut(|logged| logged.push(read(line))); }

struct Stage(*mut Session, f64);

impl Stage {
    fn frames(&mut self, count: usize) -> FrameOutput {
        let mut output: FrameOutput = FrameOutput::default();
        for _ in 0..count {
            self.1 += 0.02;

            let input: FrameInput =
                FrameInput { m_width: 1920, m_height: 1080, m_scale: 1.0, m_renew: 0, m_seconds: self.1 };
            output = FrameOutput::default();
            ui_frame(self.0, &input, &mut output);
        }
        output
    }

    fn click(&mut self, x: f32, y: f32) {
        ui_pointer(self.0, x, y, 1);

        self.frames(2);

        ui_mouse(self.0, 0, 1);

        self.frames(1);

        ui_mouse(self.0, 0, 0);

        self.frames(1);
    }
}

fn change(run: impl FnOnce(&mut Seen)) { SEEN.with_borrow_mut(run); }

fn seen<R>(run: impl FnOnce(&Seen) -> R) -> R { SEEN.with_borrow(run) }

fn stage() -> Stage {
    let host: Host =
        Host { m_page: page, m_block: block, m_overlay: overlay, m_copy: copy, m_paste: paste, m_log: log };
    let session: *mut Session = text("MENU", |title| ui_open(&host, title, std::ptr::null(), 0, std::ptr::null(), 0));
    text("MAIN", |label| ui_menu_add(session, label, NONE, 1));

    ui_focus(session, 1);

    Stage(session, 0.0)
}

fn quiet() { LOGGED.with_borrow(|logged| assert!(logged.is_empty(), "{logged:?}")); }

#[test]
fn aWindowTakesTheScreenAndFadesAway() {
    let mut stage: Stage = stage();
    stage.frames(30);
    stage.click(960.0, 600.0);

    assert_eq!(seen(|seen| seen.m_below) & 2, 2);

    change(|seen| seen.m_window = true);

    let first: i32 = stage.frames(1).m_quads;

    assert!(first > 0);

    stage.frames(40);

    seen(|seen| {
        let ([x, y, width, height], [left, top, wide, tall]) = (seen.m_band, seen.m_body);
        assert_eq!((width, wide, tall), (400.0, 400.0, 200.0));
        assert_eq!((x, y + height), (left, top));
        assert_eq!((x + width * 0.5, (y + top + tall) * 0.5), (960.0, 540.0));
        assert_eq!(seen.m_caret.m_focus, 0);
    });

    // beside the window nothing below hears the pointer
    stage.click(100.0, 100.0);

    assert_eq!(seen(|seen| (seen.m_below, seen.m_inside)), (0, 0));

    stage.click(960.0, 600.0);

    assert_eq!(seen(|seen| (seen.m_below, seen.m_inside & 2)), (0, 2));

    ui_key(stage.0, 'c' as i32, 1, 0);

    stage.frames(1);

    ui_key(stage.0, 'c' as i32, 0, 0);

    // what lies below the window gets no keys
    assert_eq!(seen(|seen| seen.m_loose), 0);

    // letters are hidden and still typed
    change(|seen| seen.m_caret.m_focus = TAKE);

    stage.frames(1);

    text("hey", |letters| ui_type(stage.0, letters));

    stage.frames(2);

    assert_eq!(seen(|seen| (seen.m_line.clone(), seen.m_caret.m_caret)), ("hey".to_string(), 3));

    change(|seen| seen.m_window = false);

    assert!(stage.frames(2).m_quads > 0);
    assert_eq!(stage.frames(60).m_quads, 0);

    stage.click(100.0, 100.0);

    assert_eq!(seen(|seen| seen.m_below) & 2, 2);

    quiet();

    ui_close(stage.0);
}

#[test]
fn offsetsFollowWrappedText() {
    let mut stage: Stage = stage();
    stage.frames(1);

    seen(|seen| {
        let [start, face, space, letter, second, end, plain] = seen.m_spots[..] else {
            panic!("{:?}", seen.m_spots);
        };
        assert_eq!((start, face), ([0.0; 2], [0.0; 2]));
        assert!(space[0] > 0.0 && letter[0] > space[0] && letter[1] == 0.0);
        assert_eq!(second[0], 0.0);
        assert!(second[1] >= 20.0 && end[1] > second[1] && end[0] > 0.0);
        assert!(plain[0] > 0.0);

        assert_eq!(seen.m_indices, [9, 9, 11, 12, 25, -1, -1]);
    });

    quiet();

    ui_close(stage.0);
}

#[test]
fn overlaysShareThePictureAndTheirLight() {
    let mut stage: Stage = stage();
    change(|seen| seen.m_backdrop = true);

    assert_eq!(stage.frames(3).m_quads, 0);

    let path = std::env::temp_dir().join(format!("overlay-{}.png", std::process::id()));
    std::fs::write(&path, PIXEL).unwrap();

    text(path.to_str().unwrap(), |path| ui_backdrop(stage.0, path, 0, 0.5, std::ptr::null()));

    assert!(stage.frames(3).m_quads > 0);

    text("", |path| ui_backdrop(stage.0, path, 0, 0.5, std::ptr::null()));

    assert_eq!(stage.frames(3).m_quads, 0);

    std::fs::remove_file(&path).unwrap();

    change(|seen| seen.m_present = true);
    stage.frames(1);

    let early: f32 = seen(|seen| seen.m_light);
    stage.frames(60);

    assert!(early < 1.0 && seen(|seen| seen.m_light) == 1.0);

    change(|seen| seen.m_present = false);
    stage.frames(60);

    assert_eq!(seen(|seen| seen.m_light), 0.0);

    quiet();

    ui_close(stage.0);
}
