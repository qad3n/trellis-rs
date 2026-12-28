use super::shape::{CheckMark, HeaderShape, TabMark, ThumbShape};
use crate::error::GuiError;
use crate::text::TextStyle;
use serde::{Deserialize, Serialize};

// largest measurement a style file may hold
const MOST: f32 = 4096.0;

trait Checked {
    fn check(&self, name: &str) -> Result<(), GuiError>;
}

impl Checked for f32 {
    fn check(&self, name: &str) -> Result<(), GuiError> { super::within(name, *self, 0.0, MOST) }
}

// closed sets hold no value to reject
macro_rules! checked {
    ($($kind:ty),*) => {
        $(impl Checked for $kind {
            fn check(&self, _name: &str) -> Result<(), GuiError> { Ok(()) }
        })*
    };
}

checked!(TextStyle, CheckMark, TabMark, HeaderShape, ThumbShape);

// one struct per widget with its trellis values
macro_rules! sections {
    ($($section:ident: $kind:ident { $($field:ident: $type:ty = $value:expr,)* })*) => {
        $(
            #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
            #[serde(default, deny_unknown_fields)]
            pub struct $kind {
                $(pub $field: $type,)*
            }

            impl Default for $kind {
                fn default() -> Self { Self { $($field: $value,)* } }
            }
        )*

        // every measurement and text style a widget draws with
        #[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct Style {
            $(pub $section: $kind,)*
        }

        impl Style {
            pub(super) fn validate(&self) -> Result<(), GuiError> {
                $($(self.$section.$field.check(concat!("style.", stringify!($section), ".", stringify!($field)))?;)*)*
                Ok(())
            }
        }
    };
}

sections! {
    accents: AccentsStyle {
        faint: f32 = 0.04,
        tab_hover: f32 = 0.06,
        dim: f32 = 0.08,
        acute: f32 = 0.15,
        hover: f32 = 0.3,
        glow: f32 = 0.5,
    }
    mixes: MixesStyle {
        press: f32 = 0.7,
        focus: f32 = 0.3,
        // lifts the active tab from a 14 to a 20 percent accent
        tab_lift: f32 = (0.2 - 0.14) / (1.0 - 0.14),
        capture: f32 = 0.35,
        capture_hover: f32 = 0.45,
        capture_held: f32 = 0.6,
        inset: f32 = 0.5,
    }
    banner: BannerStyle {
        title: TextStyle = TextStyle::Strong,
        detail: TextStyle = TextStyle::Compact,
        x: f32 = 10.0,
        y: f32 = 7.0,
        gap: f32 = 3.0,
        left: f32 = 13.0,
    }
    blocks: BlocksStyle {
        pad: f32 = 12.0,
        gap: f32 = 12.0,
        block: f32 = 340.0,
        widest: f32 = 520.0,
        unknown: f32 = 80.0,
    }
    button: ButtonStyle {
        pad: f32 = 8.0,
        primary: f32 = 12.0,
        gap: f32 = 8.0,
    }
    chart: ChartStyle {
        line: f32 = 2.0,
        point: f32 = 3.0,
        bar: f32 = 0.7,
    }
    check: CheckStyle {
        mark: CheckMark = CheckMark::Fill,
        // room between switch knob and its slot
        knob: f32 = 3.0,
        edge: f32 = 1.0,
        below: f32 = 2.0,
    }
    chip: ChipStyle {
        height: f32 = 18.0,
        pad: f32 = 14.0,
        shade: f32 = 0.62,
        border: f32 = 0.55,
        lift: f32 = 0.3,
        pulse: f32 = 1.2,
        pulse_low: f32 = 0.5,
        title: TextStyle = TextStyle::Heading,
        text: TextStyle = TextStyle::SmallStrong,
        gap: f32 = 6.0,
        line: f32 = 4.0,
        remove: f32 = 14.0,
        edge: f32 = 0.0,
    }
    count: CountStyle {
        number: TextStyle = TextStyle::Strong,
        text: TextStyle = TextStyle::Body,
        row: f32 = 20.0,
        gap: f32 = 8.0,
    }
    divider: DividerStyle {
        pad: f32 = 10.0,
        inset: f32 = 2.0,
        gap: f32 = 0.0,
    }
    drop: DropStyle {
        edge: f32 = 2.0,
        preview: f32 = 0.25,
        outline: f32 = 2.0,
    }
    dropdown: DropdownStyle {
        left: f32 = 10.0,
        right: f32 = 20.0,
    }
    empty: EmptyStyle {
        header: TextStyle = TextStyle::Heading,
        text: TextStyle = TextStyle::Compact,
        least: f32 = 240.0,
        most: f32 = 380.0,
        sides: f32 = 80.0,
        pad: f32 = 18.0,
        top: f32 = 16.0,
        bottom: f32 = 18.0,
        title: f32 = 24.0,
        gap: f32 = 6.0,
        stripe: f32 = 3.0,
        action_gap: f32 = 12.0,
        action_height: f32 = 28.0,
        action_width: f32 = 110.0,
    }
    entry: EntryStyle {
        gap: f32 = 4.0,
        reveal: f32 = 46.0,
        apply: f32 = 60.0,
        roll: f32 = 44.0,
    }
    field: FieldStyle {
        inset: f32 = 3.0,
        caret: f32 = 1.0,
        selection: f32 = 0.35,
        blink: f32 = 0.53,
    }
    glyph: GlyphStyle {
        span: f32 = 0.3,
        inset: f32 = 0.18,
        stroke: f32 = 2.0,
    }
    info: InfoStyle {
        value: TextStyle = TextStyle::Compact,
        row: f32 = 22.0,
        gap: f32 = 2.0,
        ratio: f32 = 0.44,
        split: f32 = 8.0,
        stacked: f32 = 20.0,
        indent: f32 = 12.0,
        below: f32 = 0.0,
    }
    inline: InlineStyle {
        gap: f32 = 10.0,
        swatch: f32 = 30.0,
        text: TextStyle = TextStyle::Strong,
        pad: f32 = 4.0,
    }
    item: ItemStyle {
        left: f32 = 10.0,
        right: f32 = 4.0,
        slack: f32 = 10.0,
    }
    keybind: KeybindStyle {
        text: TextStyle = TextStyle::Compact,
        pad: f32 = 42.0,
        least: f32 = 120.0,
        label: f32 = 48.0,
        gap: f32 = 8.0,
        left: f32 = 10.0,
        split: f32 = 10.0,
        drop: f32 = 1.0,
        capture: f32 = 0.16,
        clash: f32 = 0.22,
    }
    labelled: LabelledStyle {
        name: TextStyle = TextStyle::Strong,
        value: TextStyle = TextStyle::Body,
        label: f32 = 20.0,
        gap: f32 = 2.0,
        track: f32 = 20.0,
        edit: f32 = 22.0,
        edit_gap: f32 = 10.0,
        reset_height: f32 = 24.0,
        reset_width: f32 = 58.0,
        reset_gap: f32 = 6.0,
    }
    list: ListStyle {
        branch: f32 = 0.4,
        dot: f32 = 0.75,
    }
    loading: LoadingStyle {
        text: TextStyle = TextStyle::Body,
        row: f32 = 20.0,
        split: f32 = 8.0,
        dot_size: f32 = 5.0,
        dot_gap: f32 = 4.0,
        dot_alpha: f32 = 0.6,
    }
    menu: MenuStyle {
        start: f32 = 50.0,
        // least size as well as first
        width: f32 = 850.0,
        height: f32 = 750.0,
        band: f32 = 32.0,
        reach: f32 = 10.0,
        grip: f32 = 80.0,
        pad: f32 = 10.0,
        tabs: f32 = 88.0,
        margin: f32 = 12.0,
        dim: f32 = 0.72,
        title_pad: f32 = 10.0,
        title_left: f32 = 12.0,
        title_top: f32 = 5.0,
        meta: f32 = 22.0,
        edge: f32 = 2.0,
        edge_taper: f32 = 44.0,
    }
    modal: ModalStyle {
        scrim: f32 = 0.5,
        button_width: f32 = 90.0,
        button_height: f32 = 32.0,
        button_gap: f32 = 10.0,
    }
    multi: MultiStyle {
        button_text: TextStyle = TextStyle::Compact,
        button_pad: f32 = 30.0,
        button_least: f32 = 120.0,
        button_gap: f32 = 8.0,
        button_share: f32 = 0.5,
        text: TextStyle = TextStyle::Body,
        ticked: TextStyle = TextStyle::Compact,
        noted: TextStyle = TextStyle::Compact,
        height: f32 = 24.0,
        tick: f32 = 14.0,
        gap: f32 = 6.0,
        pad: f32 = 8.0,
        note: f32 = 10.0,
        state: f32 = 12.0,
        spare: f32 = 10.0,
        dim: f32 = 0.5,
    }
    nav: NavStyle {
        height: f32 = 32.0,
        pad: f32 = 14.0,
        bar: f32 = 3.0,
        inset: f32 = 4.0,
    }
    note: NoteStyle {
        size: f32 = 10.0,
        gap: f32 = 4.0,
    }
    notice: NoticeStyle {
        width: f32 = 360.0,
        pad: f32 = 20.0,
        button_width: f32 = 90.0,
        button_height: f32 = 32.0,
        button_gap: f32 = 10.0,
        scrim: f32 = 0.5,
    }
    overlay: OverlayStyle {
        pad: f32 = 18.0,
        margin: f32 = 24.0,
        scrim: f32 = 0.55,
    }
    picker: PickerStyle {
        pad: f32 = 12.0,
        square: f32 = 120.0,
        bar: f32 = 14.0,
        preview: f32 = 40.0,
        preview_gap: f32 = 14.0,
        gap: f32 = 8.0,
        hex: f32 = 20.0,
        rainbow: f32 = 22.0,
        check: f32 = 16.0,
        speed: f32 = 18.0,
        speed_gap: f32 = 6.0,
        speed_label: f32 = 56.0,
        speed_value: f32 = 48.0,
        track_gap: f32 = 4.0,
        cross_core: f32 = 1.0,
        cross_core_arm: f32 = 4.0,
        cross_halo_arm: f32 = 5.0,
        cross_bar: f32 = 2.0,
        cross_inset: f32 = 2.0,
    }
    popup: PopupStyle {
        gap: f32 = 2.0,
        beside: f32 = 6.0,
    }
    progress: ProgressStyle {
        busy: f32 = 0.3,
    }
    rows: RowsStyle {
        label: f32 = 125.0,
        name: TextStyle = TextStyle::Strong,
    }
    scroll: ScrollStyle {
        least: f32 = 20.0,
        reach: f32 = 6.0,
        band: f32 = 32.0,
        taper: f32 = 12.0,
        gutter: f32 = 6.0,
    }
    section: SectionStyle {
        header: HeaderShape = HeaderShape::Band,
        height: f32 = 20.0,
        caret: f32 = 10.0,
        pad: f32 = 10.0,
        trailing: f32 = 0.55,
        rule: f32 = 1.0,
        edge: f32 = 1.0,
        title: f32 = 20.0,
    }
    select: SelectStyle {
        inset: f32 = 4.0,
        header: TextStyle = TextStyle::Body,
        text: TextStyle = TextStyle::Compact,
        tall: f32 = 42.0,
        compact: f32 = 28.0,
        gap: f32 = 4.0,
        pad: f32 = 10.0,
        top: f32 = 4.0,
        title: f32 = 18.0,
        detail: f32 = 16.0,
        least: f32 = 80.0,
        split: f32 = 8.0,
        dim: f32 = 0.5,
    }
    segments: SegmentsStyle {
        gap: f32 = 12.0,
    }
    shade: ShadeStyle {
        line: f32 = 1.0,
        factor: f32 = 0.7,
    }
    shell: ShellStyle {
        pad: f32 = 10.0,
        title_inset: f32 = 12.0,
        margin: f32 = 12.0,
        footer: f32 = 24.0,
        stripe: f32 = 2.0,
        meta_size: f32 = 12.0,
    }
    side: SideStyle {
        before: f32 = 14.0,
        after: f32 = 4.0,
        top: f32 = 4.0,
        height: f32 = 32.0,
        gap: f32 = 2.0,
        accent: f32 = 3.0,
        inset: f32 = 4.0,
    }
    slider: SliderStyle {
        thumb: ThumbShape = ThumbShape::Round,
    }
    stripe: StripeStyle {
        tint: f32 = 0.12,
        stripe: f32 = 3.0,
        inset: f32 = 2.0,
        picked: f32 = 0.242,
    }
    subs: SubsStyle {
        pad: f32 = 12.0,
        height: f32 = 28.0,
        gap: f32 = 12.0,
        accent: f32 = 2.0,
    }
    swatch: SwatchStyle {
        size: f32 = 22.0,
    }
    tabs: TabsStyle {
        mark: TabMark = TabMark::Under,
    }
    tip: TipStyle {
        pad_x: f32 = 10.0,
        pad_y: f32 = 6.0,
        slack: f32 = 2.0,
        margin: f32 = 4.0,
    }
    toast: ToastStyle {
        margin: f32 = 16.0,
        gap: f32 = 6.0,
        pad_x: f32 = 12.0,
        pad_y: f32 = 10.0,
        bar: f32 = 3.0,
        header_gap: f32 = 3.0,
        clearance: f32 = 24.0,
        wash: f32 = 0.28,
        shadow: f32 = 0.85,
        pluck: f32 = 0.9,
        halo: f32 = 0.4,
    }
    touch: TouchStyle {
        lift: f32 = 1.0,
        reach: f32 = 5.0,
        sink: f32 = 1.0,
        film: f32 = 0.25,
    }
    window: WindowStyle {
        corner: f32 = 2.0,
    }
}
