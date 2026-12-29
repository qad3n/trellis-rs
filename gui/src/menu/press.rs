use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::host::PointerButton;
use crate::layout::Align;
use crate::paint::Painter;
use crate::response::{ItemState, Sense};
use crate::text::TextStyle;
use crate::theme::{Control, Paint, Slot, Style, Theme};
use crate::widgets::{self, Look, lights};
use trellis_core::math::{Color, Rect};

struct PressRow {
    m_control: Control,
    m_role: Role,
    m_style: TextStyle,
    m_align: Align,
    m_slot: Slot,
    // room before and after text
    m_pads: fn(&Style) -> [f32; 2],
}

const ROWS: [PressRow; 6] = [
    PressRow {
        m_control: Control::Tab,
        m_role: Role::Tab,
        m_style: TextStyle::Compact,
        m_align: Align::Start,
        m_slot: Slot::MutedText,
        m_pads: |skin| [skin.side.before, skin.side.after],
    },
    PressRow {
        m_control: Control::ActiveTab,
        m_role: Role::Tab,
        m_style: TextStyle::CompactStrong,
        m_align: Align::Start,
        m_slot: Slot::Text,
        m_pads: |skin| [skin.side.before, skin.side.after],
    },
    PressRow {
        m_control: Control::SubTab,
        m_role: Role::Tab,
        m_style: TextStyle::Compact,
        m_align: Align::Center,
        m_slot: Slot::MutedText,
        m_pads: |skin| [skin.subs.pad; 2],
    },
    PressRow {
        m_control: Control::ActiveSub,
        m_role: Role::Tab,
        m_style: TextStyle::CompactStrong,
        m_align: Align::Center,
        m_slot: Slot::Text,
        m_pads: |skin| [skin.subs.pad; 2],
    },
    PressRow {
        m_control: Control::Button,
        m_role: Role::Button,
        m_style: TextStyle::Body,
        m_align: Align::Center,
        m_slot: Slot::Text,
        m_pads: |skin| [skin.button.pad; 2],
    },
    PressRow {
        m_control: Control::Primary,
        m_role: Role::Button,
        m_style: TextStyle::Strong,
        m_align: Align::Center,
        m_slot: Slot::Text,
        m_pads: |skin| [skin.button.primary; 2],
    },
];

// act on pointer down
pub(crate) fn press(ui: &mut Ui<'_>, id: Id, rect: Rect, label: &str, control: Control) -> bool {
    let theme: Theme = *ui.theme();
    let row: &PressRow = ROWS.iter().find(|row| row.m_control == control).unwrap_or(&ROWS[0]);
    let state: ItemState = ui.interact(id, rect, Sense::click().focusable());
    let held: bool = widgets::held(&state);
    let body: Paint = widgets::chrome(ui, &state, control);
    let pressed: f32 = ui.light(id.with(lights::PRESS), held);
    let plain: Color = if control == Control::Primary {
        theme.onAccent()
    } else {
        theme.palette.get(row.m_slot)
    };
    let ink: Color = body.ink(plain);

    widgets::body(ui.painter(), &theme, rect, &body);

    let shift: f32 = widgets::sink(held, &theme.style);
    let [before, after]: [f32; 2] = (row.m_pads)(&theme.style);
    let room: Rect = Rect::new(rect.x + before, rect.y + shift, (rect.w - before - after).max(0.0), rect.h);
    ui.caption(room, label, row.m_style, row.m_align, ink);

    let veil: Color = theme.palette.get(Slot::Veil);
    let painter: &mut Painter = ui.painter();
    painter.roundRect(rect, theme.rounding.widget, veil.withAlpha(theme.style.touch.film * pressed));

    widgets::focusRing(ui, &state);

    let down: bool = state.m_pressed && ui.events().button(PointerButton::Primary).m_pressed;
    let picked: bool = down || state.m_clicked;
    let selected: bool = matches!(control, Control::ActiveTab | Control::ActiveSub);
    ui.add(state, Look::None).note(row.m_role, label, selected);
    picked
}
