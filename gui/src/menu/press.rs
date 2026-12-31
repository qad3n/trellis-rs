use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::host::PointerButton;
use crate::layout::Align;
use crate::motion::Part;
use crate::paint::{Painter, grid};
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face as Font, TextStyle};
use crate::theme::shape::{RailLabel, RailText};
use crate::theme::style::SideStyle;
use crate::theme::{Control, Paint, Slot, Style, Theme};
use crate::widgets::{self, Look, lights};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

struct PressRow {
    m_control: Control,
    m_role: Role,
    m_style: fn(&Style) -> TextStyle,
    m_align: Align,
    m_slot: Slot,
    // room before and after text
    m_pads: fn(&Style) -> [f32; 2],
}

const ROWS: [PressRow; 6] = [
    PressRow {
        m_control: Control::Tab,
        m_role: Role::Tab,
        m_style: |skin| skin.side.text,
        m_align: Align::Start,
        m_slot: Slot::MutedText,
        m_pads: |skin| [skin.side.before, skin.side.after],
    },
    PressRow {
        m_control: Control::ActiveTab,
        m_role: Role::Tab,
        m_style: |skin| skin.side.open,
        m_align: Align::Start,
        m_slot: Slot::Text,
        m_pads: |skin| [skin.side.before, skin.side.after],
    },
    PressRow {
        m_control: Control::SubTab,
        m_role: Role::Tab,
        m_style: |skin| skin.subs.text,
        m_align: Align::Center,
        m_slot: Slot::MutedText,
        m_pads: |skin| [skin.subs.pad; 2],
    },
    PressRow {
        m_control: Control::ActiveSub,
        m_role: Role::Tab,
        m_style: |skin| skin.subs.open,
        m_align: Align::Center,
        m_slot: Slot::Text,
        m_pads: |skin| [skin.subs.pad; 2],
    },
    PressRow {
        m_control: Control::Button,
        m_role: Role::Button,
        m_style: |skin| skin.button.text,
        m_align: Align::Center,
        m_slot: Slot::Text,
        m_pads: |skin| [skin.button.pad; 2],
    },
    PressRow {
        m_control: Control::Primary,
        m_role: Role::Button,
        m_style: |_| TextStyle::Strong,
        m_align: Align::Center,
        m_slot: Slot::Text,
        m_pads: |skin| [skin.button.primary; 2],
    },
];

// sub tabs of joined strip, closed then open
const JOINED: [PressRow; 2] = [
    PressRow {
        m_control: Control::Tab,
        m_role: Role::Tab,
        m_style: |skin| skin.subs.text,
        m_align: Align::Center,
        m_slot: Slot::MutedText,
        m_pads: |skin| [skin.subs.pad; 2],
    },
    PressRow {
        m_control: Control::ActiveTab,
        m_role: Role::Tab,
        m_style: |skin| skin.subs.open,
        m_align: Align::Center,
        m_slot: Slot::Text,
        m_pads: |skin| [skin.subs.pad; 2],
    },
];

#[derive(Clone, Copy, Debug)]
pub(crate) enum Mark<'a> {
    Sprite(Sprite),
    // one character per layer
    Art(&'a str),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Face<'a> {
    pub(crate) m_label: &'a str,
    pub(crate) m_icon: Option<Mark<'a>>,
}

impl<'a> Face<'a> {
    pub(crate) const fn text(label: &'a str) -> Self { Self { m_label: label, m_icon: None } }
}

// draws a rail icon and returns the room left for its label
fn icon(ui: &mut Ui<'_>, mark: Mark<'_>, rect: Rect, ink: Color) -> Rect {
    let theme: Theme = *ui.theme();
    let look: SideStyle = theme.style.side;
    let size: f32 = match mark {
        Mark::Sprite(_) => look.icon,
        Mark::Art(_) => ui.painter().art(look.icon),
    };
    let side: Vec2 = Vec2::splat(size.min(rect.h));
    let (slot, rest): (Rect, Rect) = match look.label {
        RailLabel::Hidden => {
            // spare half pixel goes right and down
            let scale: f32 = ui.painter().scale();
            let spare: Vec2 = (rect.size() - side) * 0.5;
            let from: Vec2 = Vec2::new(grid::snapDown(spare.x, scale), grid::snapDown(spare.y, scale));
            (Rect::fromPosSize(rect.pos() + from, side), rect.splitLeft(0.0).0)
        }

        RailLabel::Beside => {
            let slot: Rect = Rect::new(rect.x, rect.center().y - side.y * 0.5, side.x, side.y);
            (slot, rect.splitLeft(side.x + theme.spacing.sm).1)
        }
    };
    let shade: Color = theme.style.relief.color.color(&theme.palette);
    let pixel: f32 = ui.painter().whole(1.0);
    let spots: Vec<Rect> =
        look.relief.offsets().iter().map(|offset| slot.translated(Vec2::from_array(*offset) * pixel)).collect();
    match mark {
        Mark::Sprite(sprite) => {
            for spot in spots {
                ui.painter().sprite(sprite, spot, shade);
            }
            ui.painter().sprite(sprite, slot, ink);
        }

        Mark::Art(layers) => {
            let mut buffer: [u8; 4] = [0; 4];
            for (layer, character) in layers.chars().enumerate() {
                let text: &str = character.encode_utf8(&mut buffer);
                if layer == 0 {
                    for spot in &spots {
                        stamp(ui, text, *spot, [shade; 2]);
                    }
                }

                stamp(ui, text, slot, tones(&theme, layer, ink));
            }
        }
    }
    rest
}

// opaque so lower layers stay hidden
fn tones(theme: &Theme, layer: usize, ink: Color) -> [Color; 2] {
    let Some(tone) = theme.style.side.tones.get(layer) else {
        return [ink; 2];
    };

    let back: Color = theme.palette.get(Slot::Window);
    [tone.top, tone.bottom].map(|tint| back.lerp(tint.color(&theme.palette), ink.m_a))
}

fn stamp(ui: &mut Ui<'_>, text: &str, slot: Rect, colors: [Color; 2]) {
    let extent: Vec2 = ui.fonts().extent(Font::Sans, slot.w, text);
    ui.painter().stamp(slot.center() - extent * 0.5, slot, text, colors);
}

pub(crate) fn press(ui: &mut Ui<'_>, id: Id, rect: Rect, face: Face<'_>, control: Control) -> bool {
    let row: &PressRow = ROWS.iter().find(|row| row.m_control == control).unwrap_or(&ROWS[0]);
    act(ui, id, rect, face, row)
}

// tab of joined strip
pub(crate) fn join(ui: &mut Ui<'_>, id: Id, rect: Rect, face: Face<'_>, opened: bool) -> bool {
    act(ui, id, rect, face, &JOINED[usize::from(opened)])
}

// act on pointer down
fn act(ui: &mut Ui<'_>, id: Id, rect: Rect, face: Face<'_>, row: &PressRow) -> bool {
    let label: &str = face.m_label;
    let theme: Theme = *ui.theme();
    let control: Control = row.m_control;
    let state: ItemState = ui.interact(id, rect, Sense::click().focusable());
    let held: bool = widgets::held(&state);
    let body: Paint = widgets::chrome(ui, &state, control);
    let pressed: f32 = ui.lightOf(Part::Press, id.with(lights::PRESS), held);
    let plain: Color = if control == Control::Primary {
        theme.onAccent()
    } else {
        theme.palette.get(row.m_slot)
    };
    let ink: Color = body.ink(plain);

    widgets::body(ui.painter(), &theme, rect, &body);

    let shift: f32 = widgets::sink(held, &theme.style);
    let [before, after]: [f32; 2] = (row.m_pads)(&theme.style);
    let mut room: Rect = Rect::new(rect.x + before, rect.y + shift, (rect.w - before - after).max(0.0), rect.h);
    if let Some(mark) = face.m_icon {
        let area: Rect = if theme.style.side.label == RailLabel::Hidden {
            Rect::new(rect.x, room.y, rect.w, room.h)
        } else {
            room
        };
        room = icon(ui, mark, area, body.ink(Color::WHITE));
    }
    let align: Align = match (row.m_align, theme.style.side.align) {
        (Align::Start, RailText::Center) => Align::Center,
        (align, _) => align,
    };
    ui.caption(room, label, (row.m_style)(&theme.style), align, ink);

    let veil: Color = theme.palette.get(Slot::Veil);
    let painter: &mut Painter = ui.painter();
    painter.rect(rect, veil.withAlpha(theme.style.touch.film * pressed));

    widgets::focusRing(ui, &state);

    let down: bool = state.m_pressed && ui.events().button(PointerButton::Primary).m_pressed;
    let picked: bool = down || state.m_clicked;
    let selected: bool = matches!(control, Control::ActiveTab | Control::ActiveSub);
    let response: Response<'_, '_> = ui.add(state, Look::None).note(row.m_role, label, selected);
    if face.m_icon.is_some() && theme.style.side.label == RailLabel::Hidden {
        response.tip(label);
    }
    picked
}
