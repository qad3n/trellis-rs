use super::at;
use crate::guard::guard;
use crate::session::{Session, Shown, TabSpec};
use crate::text::Text;
use crate::{array, live};
use trellis_core::math::Rect;
use trellis_gui::{Slot, TextStyle};

const SLOTS: [Slot; 9] = [
    Slot::Text,
    Slot::MutedText,
    Slot::Accent,
    Slot::HeaderTitle,
    Slot::Positive,
    Slot::Warning,
    Slot::Danger,
    Slot::DangerText,
    Slot::Border,
];

pub(crate) fn slot(index: i32) -> Slot { array::row(&SLOTS, index).unwrap_or(Slot::Text) }

#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_clear(session: *const Session) {
    at("ui_menu_clear", session, |session| session.ask(|core| core.m_tabs.clear()));
}

// one bit for each sub tab whose page scrolls itself, the first one without any
#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_add(session: *const Session, label: Text, subs: Text, ownScroll: i32) {
    at("ui_menu_add", session, |session| {
        let tab: TabSpec =
            TabSpec { m_label: label.read(), m_subs: subs.list(), m_ownScroll: ownScroll, m_icon: String::new() };
        session.ask(move |core| core.m_tabs.push(tab));
    });
}

// icon font characters stacked for the tab added last, bottom layer first
#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_icon(session: *const Session, icon: Text) {
    at("ui_menu_icon", session, |session| {
        let icon: String = icon.read();
        session.ask(move |core| {
            if let Some(tab) = core.m_tabs.last_mut() {
                tab.m_icon = icon;
            }
        });
    });
}

// title, small status after it and note at end
#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_title(session: *const Session, first: Text, second: Text, tint: i32, meta: Text) {
    at("ui_menu_title", session, |session| {
        let (first, second, meta): (String, String, String) = (first.read(), second.read(), meta.read());
        session.ask(move |core| {
            core.m_menu
                .setTitle(&[(&first, TextStyle::Heading, Slot::HeaderTitle), (&second, TextStyle::Small, slot(tint))]);
            core.m_menu.setMeta(&meta);
        });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_open(session: *const Session, opened: i32) {
    at("ui_menu_open", session, |session| session.ask(move |core| core.m_menu.setOpen(opened != 0)));
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_select(session: *const Session, tab: i32, sub: i32) {
    at("ui_menu_select", session, |session| {
        let Ok(tab) = usize::try_from(tab) else {
            return;
        };

        session.ask(move |core| match usize::try_from(sub) {
            Ok(sub) => core.m_menu.selectSub(tab, sub),
            Err(_) => core.m_menu.select(tab),
        });
    });
}

// tab in the low half and sub tab in the high half
#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_selected(session: *const Session) -> i32 {
    at("ui_menu_selected", session, |session| {
        let shown: Shown = session.m_shown.get();
        (shown.m_tab | shown.m_sub << 16) as i32
    })
}

// left, top, width and height before the scale
#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_rect(session: *const Session, out: *mut [f32; 4]) -> i32 {
    at("ui_menu_rect", session, |session| {
        // SAFETY: host passes room for four floats
        let (Some(rect), Some(out)) = (session.m_shown.get().m_rect, unsafe { out.as_mut() }) else {
            return 0;
        };

        *out = [rect.x, rect.y, rect.w, rect.h];
        1
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_place(session: *const Session, x: f32, y: f32, width: f32, height: f32) {
    at("ui_menu_place", session, |session| {
        session.ask(move |core| core.m_menu.setRect(Rect::new(x, y, width, height)));
    });
}

// a question whose yes comes back once through ui_menu_answer
#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_confirm(session: *const Session, key: u64, text: Text) {
    at("ui_menu_confirm", session, |session| {
        let text: String = text.read();
        session.ask(move |core| {
            core.m_asked.clear();
            core.m_asked.push(key);

            core.m_menu.confirm(key, &text);
        });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_info(session: *const Session, text: Text) {
    at("ui_menu_info", session, |session| {
        let text: String = text.read();
        session.ask(move |core| core.m_menu.info(&text));
    });
}

// key of a confirmed question, zero when there is none
#[unsafe(no_mangle)]
pub extern "C" fn ui_menu_answer(session: *const Session) -> u64 {
    at("ui_menu_answer", session, |session| session.m_answers.borrow_mut().pop().unwrap_or(0))
}

// blocks of a page by number, drawn through the block callback
#[unsafe(no_mangle)]
pub extern "C" fn ui_page(count: i32) {
    guard("ui_page", || {
        let keys: Vec<i32> = (0..count).collect();
        live::page(|ui, view, host| {
            view.page(ui, &keys, |ui, key| live::enter(ui, None, host, || (host.m_block)(key)));
        });
    });
}

// the same with the number of blocks each column holds
#[unsafe(no_mangle)]
pub extern "C" fn ui_columns(counts: *const i32, length: i32) {
    guard("ui_columns", || {
        let counts: &[i32] = array::view(counts, length);
        if counts.is_empty() {
            return;
        }

        let keys: Vec<i32> = (0..counts.iter().sum()).collect();
        let mut rest: &[i32] = &keys;
        let columns: Vec<&[i32]> = counts
            .iter()
            .map(|count| {
                let (column, after): (&[i32], &[i32]) = rest.split_at((*count).max(0) as usize);
                rest = after;
                column
            })
            .collect();
        live::page(|ui, view, host| {
            view.columns(ui, &columns, |ui, key| live::enter(ui, None, host, || (host.m_block)(key)));
        });
    });
}
