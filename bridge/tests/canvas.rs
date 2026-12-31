#![allow(unsafe_code, clippy::unwrap_used, clippy::panic)]

use std::cell::{Cell, RefCell};
use trellis_gui::Track;
use uicore::*;

const NONE: Text = Text { m_data: std::ptr::null(), m_length: 0 };
const INK: [f32; 4] = [1.0, 0.5, 0.2, 1.0];

#[derive(Default)]
struct Seen {
    m_room: [f32; 4],
    m_width: f32,
    m_wrapped: f32,
    m_plain: f32,
    m_cut: i32,
    m_label: [f32; 4],
    m_button: i32,
    m_typed: String,
    m_on: i32,
    m_reel: Option<Reel>,
    m_tab: i32,
    m_under: i32,
    m_reaches: i32,
    m_tag: [f32; 2],
    m_tagged: [f32; 2],
    m_popup: [f32; 4],
    m_inner: i32,
    m_copies: i32,
    m_zoomed: [f32; 4],
    m_large: i32,
    m_after: [f32; 4],
    m_head: [f32; 4],
    m_body: [f32; 4],
    m_cells: [[f32; 4]; 3],
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::new(Seen::default());
    static COVER: Cell<bool> = const { Cell::new(false) };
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
        ui_fill(&line(0.0), &INK);

        ui_outline(&line(0.0), 1.0, &INK);

        ui_line(&[x, y, x + 50.0, y + 9.0], 1.0, &INK);

        ui_picture(&line(0.0), 7, &[0.0, 0.0, 1.0, 1.0], &INK);

        ui_outline_edged(&line(0.0), 1.0, 0.0, &INK, &INK);

        ui_outline_edged(&line(0.0), 1.0, 6.0, &INK, &INK);

        ui_meter(&line(0.0), 0.5, 1, &INK, &INK);

        ui_triangle(&[[x, y], [x + 9.0, y], [x, y + 9.0]], &INK);

        ui_ring(&[x + 20.0, y + 10.0, 8.0], 1.0, &INK);

        text("<b>Tag</b>", |words| {
            ui_label(&[x + 100.0, y, 0.5, 0.0], words, 4, 0.0, &INK, &INK, &mut seen.m_label);
        });

        for backing in 0..11 {
            ui_backing(&line(1.0), backing, &INK);
        }

        ui_pane(&line(1.0), 10.0, 1);

        ui_pane_room(&line(1.0), 10.0, &mut seen.m_head, &mut seen.m_body);

        ui_edges(&line(1.0), 5, 1.0);

        let tracks: [Track; 3] = [
            Track { m_least: 40.0, m_want: 40.0, m_grow: 1.0, m_rank: 0 },
            Track { m_least: 50.0, m_want: 50.0, m_grow: 0.0, m_rank: 1 },
            Track { m_least: 30.0, m_want: 30.0, m_grow: 0.0, m_rank: 0 },
        ];
        ui_fit(&[x, y, 100.0, 20.0], 0, 10.0, tracks.as_ptr(), 3, seen.m_cells.as_mut_ptr());

        ui_notice(&line(1.0), &INK, 1.0);

        let values: [f32; 6] = [1.0, 4.0, 2.0, 3.0, 0.0, 5.0];
        text("chart", |key| {
            text("one\u{1f}two", |names| {
                ui_plot_at(key, &[x, y, width, 90.0], names, values.as_ptr(), 3, 0);

                ui_plot_at(key, &[x, y, width, 90.0], names, values.as_ptr(), 0, 1);

                ui_bars_at(key, &[x, y, width, 90.0], names, values.as_ptr(), 2);

                ui_shares_at(key, &line(1.0), names, values.as_ptr(), 2);

                ui_bars_at(key, &[x, y, width, 90.0], names, std::ptr::null(), 2);
            });
        });

        let mut size: [f32; 2] = [0.0; 2];
        text("<b>Some</b> <color=#ff0000>words</color> in a row", |words| {
            ui_measure(words, 0, 0.0, &mut size);

            seen.m_width = size[0];

            ui_measure(words, 1 << 8, 0.0, &mut size);

            seen.m_plain = size[0];

            ui_measure(words, 0, 60.0, &mut size);

            seen.m_wrapped = size[1];
            seen.m_cut = ui_write(&[x, y, 40.0, 20.0], words, 0, 0.5, 0.5, 1, &INK, &INK);
        });

        text("Go", |label| {
            if ui_button_at(&line(2.0), label, NONE, 1, 1) & 2 != 0 {
                seen.m_button += 1;
            }
        });

        let typed: String = seen.m_typed.clone();
        let flags: i32 =
            text("field", |key| text(&typed, |value| ui_field_at(key, &line(3.0), value, NONE, NONE, 1, 0, 4)));
        if flags & 1 != 0 {
            seen.m_typed = read(ui_answer());
        }

        text("tick", |key| text("Tick", |label| ui_toggle_at(key, &line(4.0), &mut seen.m_on, label, NONE, 1)));
        text("tabs", |key| {
            text("One\u{1F}Two", |labels| {
                let picked: i32 = ui_strip_at(key, &line(5.0), labels, seen.m_tab);
                if picked >= 0 {
                    seen.m_tab = picked;
                }
            });
        });
        text("Tag", |label| ui_tag_at(&line(6.0), label, &INK));
        text("Tag", |label| ui_tag_size(label, &mut seen.m_tag));
        text("<color=#ff0000>Tag</color>", |label| ui_tag_size(label, &mut seen.m_tagged));
        text("Nothing", |title| {
            text("Here", |message| ui_empty_at(&[x, y + 210.0, width, 120.0], title, message, NONE))
        });

        text("pop", |key| {
            let anchor: [f32; 4] = [x, y + 430.0, 120.0, 20.0];
            text("More", |label| ui_popup_box(key, &anchor, label, NONE, 1));

            seen.m_popup = [0.0; 4];
            if ui_begin_popup(key, &anchor, 200.0, 60.0, &mut seen.m_popup) != 0 {
                let [left, top, _, _]: [f32; 4] = seen.m_popup;
                text("Inner", |label| {
                    if ui_button_at(&[left + 5.0, top + 5.0, 80.0, 20.0], label, NONE, 0, 1) & 2 != 0 {
                        seen.m_inner += 1;
                    }
                });

                ui_end();
            }
        });

        text("rows", |key| ui_touch(key, &[x, y + 460.0, width, 100.0]));

        seen.m_copies += ui_take_key('c' as i32, 2, 0);

        let view: [f32; 4] = [x, y + 340.0, width, 80.0];
        let reel: &mut Reel = seen.m_reel.get_or_insert_default();
        text("list", |key| ui_scroll_at(key, &view, 400.0, 1, reel));

        ui_begin_clip(&view);

        ui_begin_fade(0.5);

        ui_fill(&[x, y, width, 900.0], &INK);

        ui_end();
        ui_end();

        seen.m_under = ui_over(&line(2.0));

        if COVER.get() {
            ui_begin_layer(2, &line(2.0));

            ui_fill(&line(2.0), &INK);

            let mut pointer: Pointer = Pointer::default();
            ui_pointer_state(&mut pointer);

            seen.m_reaches = pointer.m_reaches;

            ui_end();
        }
    });
}

extern "C" fn block(_: i32) {}

extern "C" fn overlay() {
    SEEN.with_borrow_mut(|seen| {
        ui_begin_zoom(2.0);

        ui_screen(&mut seen.m_zoomed);
        text("Large", |label| {
            if ui_button_at(&[900.0, 500.0, 50.0, 20.0], label, NONE, 0, 1) & 2 != 0 {
                seen.m_large += 1;
            }
        });

        ui_end();

        ui_screen(&mut seen.m_after);
    });
}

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

    fn click(&mut self, x: f32, y: f32) {
        ui_pointer(self.0, x, y, 1);

        self.frames(2);

        ui_mouse(self.0, 0, 1);

        self.frames(1);

        ui_mouse(self.0, 0, 0);

        self.frames(2);
    }
}

#[test]
fn aHostPlacesAndReadsItsOwnPage() {
    let host: Host =
        Host { m_page: page, m_block: block, m_overlay: overlay, m_copy: copy, m_paste: paste, m_log: log };
    let session: *mut Session = text("MENU", |title| ui_open(&host, title, std::ptr::null(), 0, std::ptr::null(), 0));
    text("MAIN", |label| ui_menu_add(session, label, NONE, 1));

    ui_menu_open(session, 1);

    ui_focus(session, 1);

    let mut stage: Stage = Stage(session, 0.0);
    stage.frames(60);

    let [x, y, width, height]: [f32; 4] = SEEN.with_borrow(|seen| seen.m_room);
    assert!(width > 300.0 && height > 300.0);

    SEEN.with_borrow(|seen| {
        assert_eq!(seen.m_tag, seen.m_tagged);

        assert!(seen.m_head[3] > 0.0 && seen.m_body[1] >= seen.m_head[1] + seen.m_head[3]);
        assert!(seen.m_plain > seen.m_width * 2.0);

        let [left, top, _, _]: [f32; 4] = seen.m_room;
        assert_eq!(seen.m_cells, [[left, top, 60.0, 20.0], [0.0; 4], [left + 70.0, top, 30.0, 20.0]]);

        // half of the label lies left of its point
        let [left, _, width, height]: [f32; 4] = seen.m_label;
        assert!(width > 0.0 && height > 0.0 && (left + width * 0.5 - seen.m_room[0] - 100.0).abs() < 0.01);
        assert!(seen.m_width > 60.0 && seen.m_wrapped > 30.0 && seen.m_cut == 1);
    });

    let at = |row: f32| y + row * 30.0 + 14.0;
    stage.click(x + 20.0, at(2.0));

    SEEN.with_borrow(|seen| assert_eq!((seen.m_button, seen.m_under), (1, 1)));

    stage.click(x + 20.0, at(3.0));

    text("abcdef", |letters| ui_type(session, letters));

    stage.frames(2);

    SEEN.with_borrow(|seen| assert_eq!(seen.m_typed, "abcd"));

    stage.click(x + 10.0, at(4.0));

    SEEN.with_borrow(|seen| assert_eq!(seen.m_on, 1));

    stage.click(x + width - 20.0, at(5.0));

    SEEN.with_borrow(|seen| assert_eq!(seen.m_tab, 1));

    ui_pointer(session, x + 20.0, y + 360.0, 1);

    stage.frames(1);

    ui_wheel(session, 0.0, -2.0);

    stage.frames(30);
    SEEN.with_borrow(|seen| {
        let reel: Reel = seen.m_reel.unwrap();
        assert!(reel.m_offset > 30.0 && reel.m_offset == reel.m_target, "{reel:?}");
    });

    SEEN.with_borrow_mut(|seen| seen.m_reel.as_mut().unwrap().m_target = 0.0);

    stage.frames(30);

    SEEN.with_borrow(|seen| assert_eq!(seen.m_reel.unwrap().m_offset, 0.0));

    stage.click(x + 20.0, y + 440.0);

    let [left, top, wide, _]: [f32; 4] = SEEN.with_borrow(|seen| seen.m_popup);
    assert!(wide == 200.0 && top > y + 440.0);

    stage.frames(30);
    stage.click(left + 20.0, top + 15.0);

    SEEN.with_borrow(|seen| assert!(seen.m_inner == 1 && seen.m_popup[2] == 200.0));

    stage.click(x + 400.0, y + 600.0);

    SEEN.with_borrow(|seen| assert_eq!((seen.m_inner, seen.m_popup[2]), (1, 0.0)));

    // typing keeps the keys until a press on the rows
    stage.click(x + 20.0, at(3.0));

    ui_key(session, 306, 1, 0);
    ui_key(session, 'c' as i32, 1, 0);

    stage.frames(3);

    ui_key(session, 306, 0, 0);

    SEEN.with_borrow(|seen| assert_eq!(seen.m_copies, 0));

    ui_pointer(session, x + 20.0, y + 500.0, 1);

    stage.frames(1);

    ui_mouse(session, 0, 1);
    ui_mouse(session, 0, 0);

    stage.frames(2);

    ui_key(session, 306, 1, 0);
    ui_key(session, 'c' as i32, 1, 0);

    stage.frames(3);

    ui_key(session, 306, 0, 0);

    SEEN.with_borrow(|seen| assert_eq!(seen.m_copies, 1));

    // twice the size puts the button at twice its place
    stage.click(1850.0, 1020.0);

    SEEN.with_borrow(|seen| {
        assert_eq!(seen.m_large, 1);
        assert_eq!(seen.m_zoomed, [0.0, 0.0, 960.0, 540.0]);
        assert_eq!(seen.m_after, [0.0, 0.0, 1920.0, 1080.0]);
    });

    COVER.set(true);

    stage.frames(2);
    stage.click(x + 20.0, at(2.0));

    SEEN.with_borrow(|seen| assert_eq!((seen.m_button, seen.m_under, seen.m_reaches), (1, 0, 1)));

    LOGGED.with_borrow(|logged| assert!(logged.is_empty(), "{logged:?}"));

    ui_close(session);
}
