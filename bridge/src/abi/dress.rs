use super::at;
use crate::session::{Core, Session};
use crate::text::Text;
use std::cell::RefCell;
use std::sync::LazyLock;
use trellis_core::math::Color;
use trellis_gui::{Backdrop, Dress, Fit, Look, MenuMotion, Parts, Prefs, Preset, Slot, Theme};

// read once, a rainbow accent asks for them many times a second
static STYLES: LazyLock<[Theme; 2]> = LazyLock::new(|| [Preset::Skoot, Preset::Trellis].map(style));
thread_local! {
    // picture of the menu for overlays that show it too
    static BACKDROP: RefCell<Option<Backdrop>> = const { RefCell::new(None) };
}

pub(super) fn backdrop() -> Option<Backdrop> { BACKDROP.with_borrow(Clone::clone) }

const FITS: [Fit; 3] = [Fit::Cover, Fit::Contain, Fit::Stretch];

// host order, saved by number there
const SLOTS: [Slot; 26] = [
    Slot::Window,
    Slot::TitleBar,
    Slot::Panel,
    Slot::Container,
    Slot::Widget,
    Slot::WidgetHover,
    Slot::WidgetPressed,
    Slot::Border,
    Slot::WidgetBorder,
    Slot::ContainerBorder,
    Slot::PopupBorder,
    Slot::Text,
    Slot::MutedText,
    Slot::HeaderTitle,
    Slot::AccentHover,
    Slot::AccentPressed,
    Slot::TabActiveFill,
    Slot::SliderTrack,
    Slot::SliderThumb,
    Slot::CheckboxOn,
    Slot::ScrollThumb,
    Slot::EdgeHighlight,
    Slot::Positive,
    Slot::Warning,
    Slot::Danger,
    Slot::HoverText,
];

// colours are clear while unset
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DressInput {
    pub m_accent: [f32; 4],
    pub m_tint: [f32; 4],
    pub m_picks: [[f32; 4]; SLOTS.len()],
    pub m_style: i32,
    pub m_tactical: i32,
    pub m_surfaceTint: f32,
    pub m_contrast: f32,
    pub m_brightness: f32,
    pub m_borders: f32,
    pub m_intensity: f32,
    pub m_textBrightness: f32,
    pub m_menuOpacity: f32,
    pub m_panelOpacity: f32,
    pub m_blockOpacity: f32,
    pub m_borderWidth: f32,
    // zero keeps the corners of the style
    pub m_radius: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MotionInput {
    pub m_speed: f32,
    pub m_amount: f32,
    pub m_dim: f32,
    pub m_opening: i32,
    pub m_closing: i32,
    // bits in the order of the switches below
    pub m_switches: i32,
}

fn style(preset: Preset) -> Theme {
    preset.theme().unwrap_or_else(|error| {
        tracing::error!(%error, "style does not load");
        Theme::default()
    })
}

fn row<T: Copy + Default>(rows: &[T], index: i32) -> T {
    usize::try_from(index).ok().and_then(|index| rows.get(index).copied()).unwrap_or_default()
}

fn chosen([r, g, b, a]: [f32; 4]) -> Option<Color> { (a > 0.0).then(|| Color::rgba(r, g, b, a)) }

impl DressInput {
    fn dress(&self) -> Dress {
        Dress {
            m_look: Look {
                surface_tint: self.m_surfaceTint,
                surface_contrast: self.m_contrast,
                brightness: self.m_brightness,
                border_strength: self.m_borders,
                accent_intensity: self.m_intensity,
                text_brightness: self.m_textBrightness,
                menu_opacity: self.m_menuOpacity,
                panel_opacity: self.m_panelOpacity,
                block_opacity: self.m_blockOpacity,
                tactical_headers: self.m_tactical != 0,
                tint: chosen(self.m_tint),
            },
            m_accent: chosen(self.m_accent),
            m_picks: SLOTS.iter().zip(self.m_picks).filter_map(|(slot, pick)| Some((*slot, chosen(pick)?))).collect(),
        }
    }
}

fn painted(theme: &Theme) -> [[f32; 4]; SLOTS.len()] {
    SLOTS.map(|slot| {
        let color: Color = theme.palette.get(slot);
        [color.m_r, color.m_g, color.m_b, color.m_a]
    })
}

// one when the look was taken, colours of every slot go out in host order
#[unsafe(no_mangle)]
pub extern "C" fn ui_dress(
    session: *const Session,
    input: *const DressInput,
    out: *mut [[f32; 4]; SLOTS.len()],
) -> i32 {
    at("ui_dress", session, |session| {
        // SAFETY: host passes a filled struct
        let Some(input) = (unsafe { input.as_ref() }) else {
            return 0;
        };

        let mut theme: Theme = row(&*STYLES, input.m_style).dressed(&input.dress());
        theme.sizes.border *= input.m_borderWidth;
        if input.m_radius > 0.0 {
            theme.rounding.widget = input.m_radius;
            theme.rounding.panel = input.m_radius;
            theme.rounding.popup = input.m_radius;
        }

        // SAFETY: host passes room for every slot or null
        if let Some(out) = unsafe { out.as_mut() } {
            *out = painted(&theme);
        }

        session.setTheme(theme);
        1
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_motion(session: *const Session, input: *const MotionInput) {
    at("ui_motion", session, |session| {
        // SAFETY: host passes a filled struct
        let Some(input) = (unsafe { input.as_ref() }).copied() else {
            return;
        };

        let on = |bit: u32| input.m_switches >> bit & 1 != 0;
        let prefs: Prefs = Prefs {
            m_on: on(0),
            m_reduced: on(1),
            m_speed: input.m_speed,
            m_amount: input.m_amount,
            m_dim: input.m_dim,
            m_parts: Parts {
                m_hover: on(2),
                m_press: on(3),
                m_tabs: on(4),
                m_stagger: on(5),
                m_shuffle: on(6),
                m_popups: on(7),
                m_sections: on(8),
                m_scroll: on(9),
                m_window: on(10),
                m_tooltips: on(11),
                m_toasts: true,
            },
        };
        let motions: Vec<MenuMotion> = MenuMotion::all().collect();
        let (opening, closing): (MenuMotion, MenuMotion) =
            (row(&motions, input.m_opening), row(&motions, input.m_closing));
        session.ask(move |core: &mut Core| {
            core.m_gui.setPrefs(prefs);

            core.m_menu.setMotion(opening, closing);
        });
    });
}

// picture behind the window, an empty path takes it away
#[unsafe(no_mangle)]
pub extern "C" fn ui_backdrop(session: *const Session, path: Text, fit: i32, dim: f32, tint: *const [f32; 4]) {
    at("ui_backdrop", session, |session| {
        let path: String = path.read();
        // SAFETY: host passes four floats or null
        let tint: Color = unsafe { tint.as_ref() }.map_or(Color::WHITE, |[r, g, b, a]| Color::rgba(*r, *g, *b, *a));
        let backdrop: Option<Backdrop> =
            (!path.is_empty()).then(|| Backdrop::new(path).withFit(row(&FITS, fit)).withDim(dim).withTint(tint));
        session.ask(move |core: &mut Core| {
            BACKDROP.set(backdrop.clone());

            core.m_menu.setBackdrop(backdrop);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everySlotIsListedOnce() {
        for (index, slot) in SLOTS.iter().enumerate() {
            assert!(!SLOTS[..index].contains(slot), "{slot:?}");
        }
    }

    #[test]
    fn slotsGoOutInHostOrder() {
        let mut theme: Theme = Theme::default();
        theme.palette.set(Slot::Danger, Color::rgba(1.0, 0.5, 0.25, 1.0));

        let out: [[f32; 4]; SLOTS.len()] = painted(&theme);
        assert_eq!(out[24], [1.0, 0.5, 0.25, 1.0]);
    }

    #[test]
    fn clearColoursStayUnset() {
        assert_eq!(chosen([1.0, 1.0, 1.0, 0.0]), None);
        assert_eq!(chosen([1.0, 0.0, 0.0, 1.0]), Some(Color::rgba(1.0, 0.0, 0.0, 1.0)));
    }
}
