use super::Slot;
use super::few::Few;
use super::pattern::{Pattern, SHADES};
use super::shape::{
    ArrowShape, Chosen, Columns, HeaderShape, KeyShape, LabelPlace, ListMark, PickMark, RailLabel, RailMark, RailText,
    Relief, TabMark, ThumbShape, TitlePlace, ValuePlace,
};
use super::tint::Tint;
use crate::error::GuiError;
use crate::text::TextStyle;
use serde::{Deserialize, Serialize};
use trellis_core::Vec2;
use trellis_core::math::Rect;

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

checked!(
    RailLabel,
    RailMark,
    RailText,
    ArrowShape,
    KeyShape,
    PickMark,
    Chosen,
    LabelPlace,
    ListMark,
    ValuePlace,
    TextStyle,
    Columns,
    HeaderShape,
    Pattern,
    Relief,
    TabMark,
    ThumbShape,
    Tint,
    TitlePlace,
    bool
);

impl<T: Checked> Checked for Option<T> {
    fn check(&self, name: &str) -> Result<(), GuiError> { self.as_ref().map_or(Ok(()), |value| value.check(name)) }
}

impl<T: Checked, const N: usize> Checked for Few<T, N> {
    fn check(&self, name: &str) -> Result<(), GuiError> { self.iter().try_for_each(|item| item.check(name)) }
}

mod legend {
    use super::Tint;

    pub const INK: Tint = Tint::Fixed([0x60, 0xA0, 0xDC, u8::MAX]);
    pub const EDGE: Tint = Tint::Fixed([0x60, 0x60, 0x60, u8::MAX]);
}

mod capacity {
    pub const RINGS: usize = 6;
    pub const CROWN: usize = 8;
    pub const TONES: usize = 8;
}

// one line of a window frame
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ring {
    pub color: Tint,
    pub width: f32,
}

impl Checked for Ring {
    fn check(&self, name: &str) -> Result<(), GuiError> { self.width.check(name) }
}

// colours of one icon layer
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tone {
    pub top: Tint,
    pub bottom: Tint,
}

impl Checked for Tone {
    fn check(&self, _name: &str) -> Result<(), GuiError> { Ok(()) }
}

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
                self.texture.agree()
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
        inset: f32 = 1.0,
    }
    banner: BannerStyle {
        title: TextStyle = TextStyle::Strong,
        detail: TextStyle = TextStyle::Compact,
        x: f32 = 10.0,
        y: f32 = 7.0,
        gap: f32 = 3.0,
        left: f32 = 10.0,
    }
    blocks: BlocksStyle {
        pad: f32 = 12.0,
        gap: f32 = 12.0,
        block: f32 = 340.0,
        widest: f32 = 520.0,
        unknown: f32 = 80.0,
        // room between stacked blocks in place of gap
        row_gap: Option<f32> = None,
        columns: Columns = Columns::Ragged,
    }
    button: ButtonStyle {
        pad: f32 = 8.0,
        primary: f32 = 12.0,
        gap: f32 = 8.0,
        text: TextStyle = TextStyle::Body,
        // how far label sits above middle
        lift: f32 = 0.0,
        relief: Relief = Relief::None,
        // only text dims while disabled
        solid: bool = false,
    }
    // content boxes such as cards and menu blocks
    card: CardStyle {
        title: TitlePlace = TitlePlace::Border,
        text: TextStyle = TextStyle::Small,
        ink: Option<Tint> = Some(legend::INK),
        fill: Option<Tint> = Some(Tint::Slot(Slot::Panel, u8::MAX)),
        edge: Option<Tint> = Some(legend::EDGE),
        relief: Relief = Relief::None,
        // title start from box edge
        left: f32 = 18.0,
        // break in border around title
        gap: f32 = 6.0,
        // room above box for border title
        lift: f32 = 7.0,
        // how far title sits below middle
        drop: f32 = 0.0,
        // and above it
        rise: f32 = 0.0,
        // title bar
        height: f32 = 30.0,
        bar: Option<Tint> = Some(Tint::Slot(Slot::Widget, u8::MAX)),
        // second line inside border
        line: Option<Tint> = None,
        // room around content in place of the usual pad
        pad_x: Option<f32> = None,
        pad_y: Option<f32> = Some(18.0),
    }
    chart: ChartStyle {
        line: f32 = 2.0,
        point: f32 = 3.0,
        bar: f32 = 0.7,
    }
    check: CheckStyle {
        edge: f32 = 1.0,
        below: f32 = 2.0,
        text: TextStyle = TextStyle::Strong,
        // room between box and label in place of the usual one
        gap: Option<f32> = None,
        // how far label sits above box middle
        lift: f32 = 0.0,
    }
    chip: ChipStyle {
        height: f32 = 18.0,
        pad: f32 = 14.0,
        shade: f32 = 0.62,
        border: f32 = 0.55,
        lift: f32 = 0.3,
        // step down to foot, a share of full
        bevel: f32 = 0.0,
        inner: Option<Tint> = None,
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
    // strip along top edge of a window
    crown: CrownStyle {
        // left to right
        colors: Few<Tint, { capacity::CROWN }> = Few::default(),
        height: f32 = 2.0,
        // room above strip and at both ends
        inset: f32 = 0.0,
        back: Option<Tint> = None,
        // rows at strip foot under a second colour
        foot: f32 = 0.0,
        // rows past strip under same colour
        under: f32 = 0.0,
        foot_color: Tint = Tint::default(),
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
        // text start of list rows from list edge
        row_left: f32 = 12.0,
        // room around open list
        pad: f32 = 4.0,
        mark: ListMark = ListMark::Chevron,
        // mark size and its room from right edge
        // room above open list beside usual popup gap
        spare: f32 = 0.0,
        mark_width: f32 = 8.0,
        mark_height: f32 = 4.0,
        mark_right: f32 = 10.0,
        mark_ink: Option<Tint> = None,
        // copy one line above triangle
        mark_shade: Option<Tint> = None,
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
        reveal: f32 = 60.0,
        apply: f32 = 72.0,
        roll: f32 = 44.0,
    }
    field: FieldStyle {
        inset: f32 = 3.0,
        caret: f32 = 1.0,
        selection: f32 = 0.35,
        blink: f32 = 0.53,
        // line under focused field in place of the usual one
        rule: Option<f32> = None,
        // third line inside edge
        well: Option<Tint> = None,
        // steady underscore after text in place of end caret
        tail: bool = false,
    }
    // line boxes around parts of a form
    fieldset: FieldsetStyle {
        text: TextStyle = TextStyle::Small,
        ink: Option<Tint> = Some(legend::INK),
        edge: Option<Tint> = Some(legend::EDGE),
        relief: Relief = Relief::None,
        // legend start from box edge
        left: f32 = 14.0,
        // break in line around legend
        gap: f32 = 4.0,
        // room above box for legend
        lift: f32 = 7.0,
        pad_x: f32 = 12.0,
        pad_y: f32 = 9.0,
    }
    // boxes over the page such as tips, notices, dialogs and floating windows
    float: FloatStyle {
        fill: Option<Tint> = None,
        edge: Option<Tint> = None,
        // second line inside edge
        line: Option<Tint> = None,
    }
    // lines around a window from outside in
    frame: FrameStyle {
        rings: Few<Ring, { capacity::RINGS }> = Few::default(),
    }
    glyph: GlyphStyle {
        span: f32 = 0.3,
        inset: f32 = 0.18,
        stroke: f32 = 2.0,
        arrow: ArrowShape = ArrowShape::Open,
    }
    info: InfoStyle {
        value: TextStyle = TextStyle::Compact,
        row: f32 = 22.0,
        gap: f32 = 2.0,
        ratio: f32 = 0.44,
        split: f32 = 8.0,
        stacked: f32 = 20.0,
        indent: f32 = 12.0,
        below: f32 = 6.0,
    }
    inline: InlineStyle {
        gap: f32 = 10.0,
        swatch: f32 = 22.0,
        text: TextStyle = TextStyle::Strong,
        pad: f32 = 4.0,
        // row height override
        height: Option<f32> = None,
    }
    item: ItemStyle {
        left: f32 = 10.0,
        right: f32 = 10.0,
        slack: f32 = 10.0,
        // row height override
        height: Option<f32> = None,
        chosen: Chosen = Chosen::Tick,
        // room above and below hover fill
        inset: f32 = 0.0,
        // fill of a picked row in place of the open sub tab
        plate: Option<Tint> = None,
    }
    keybind: KeybindStyle {
        shape: KeyShape = KeyShape::Box,
        // least width of mode menu
        menu: f32 = 0.0,
        // mode menu opens left of key
        aside: bool = false,
        // three letter key names in brackets
        short: bool = false,
        // text in brackets at rest and under pointer
        ink: Option<Tint> = None,
        lit: Option<Tint> = None,
        text: TextStyle = TextStyle::Compact,
        // text of boxed row beside bare keys
        boxed: Option<TextStyle> = None,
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
        // row height override
        row: Option<f32> = None,
        // text start override
        left: Option<f32> = None,
        // search field shares top edge
        joined: bool = false,
        // box around the rows of a list or table
        fill: Option<Tint> = None,
        edge: Option<Tint> = None,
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
        // zero hides title
        band: f32 = 32.0,
        // least height that moves window
        handle: f32 = 0.0,
        reach: f32 = 10.0,
        grip: f32 = 80.0,
        pad: f32 = 10.0,
        tabs: f32 = 88.0,
        margin: f32 = 12.0,
        dim: f32 = 0.72,
        title_pad: f32 = 10.0,
        title_left: f32 = 12.0,
        meta: f32 = 22.0,
        edge: f32 = 2.0,
        edge_taper: f32 = 44.0,
        // room around the page in place of margin
        left: Option<f32> = None,
        top: Option<f32> = None,
        right: Option<f32> = None,
        bottom: Option<f32> = None,
        // room kept beside the page for its scroll bar
        reserve: Option<f32> = None,
        panel: Option<Tint> = None,
        panel_edge: Option<Tint> = None,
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
        // name chosen options instead of count
        names: bool = false,
    }
    nav: NavStyle {
        height: f32 = 32.0,
        pad: f32 = 14.0,
        // closed entries then open one
        text: TextStyle = TextStyle::Compact,
        open: TextStyle = TextStyle::CompactStrong,
        // lines round a sidebar as a closed rail
        mark: RailMark = RailMark::Whole,
    }
    note: NoteStyle {
        size: f32 = 10.0,
        gap: f32 = 4.0,
    }
    notice: NoticeStyle {
        width: f32 = 360.0,
        pad: f32 = 20.0,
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
        mark: PickMark = PickMark::Cross,
        // side of a box mark
        mark_size: f32 = 4.0,
        mark_fill: Tint = Tint::Fixed([u8::MAX; 4]),
        fill: Option<Tint> = None,
        // line around each part
        edge: Option<Tint> = None,
        line: Option<Tint> = None,
        // open under swatch
        below: bool = false,
        // hue bar strength
        hue_saturation: f32 = 1.0,
        hue_value: f32 = 1.0,
    }
    popup: PopupStyle {
        gap: f32 = 2.0,
        beside: f32 = 6.0,
        // room above first row and below last
        pad: f32 = 0.0,
        // first and last row reach over edge
        lap: bool = false,
        fill: Option<Tint> = None,
        edge: Option<Tint> = None,
    }
    progress: ProgressStyle {
        busy: f32 = 0.3,
        // seconds there and back
        sweep: f32 = 1.8,
    }
    // dark edge behind text that asks for one
    relief: ReliefStyle {
        color: Tint = Tint::Fixed([0, 0, 0, u8::MAX]),
    }
    rows: RowsStyle {
        label: f32 = 125.0,
        name: TextStyle = TextStyle::Strong,
        place: LabelPlace = LabelPlace::Beside,
        // height of a label above its control
        above: f32 = 14.0,
        // how far that label sits above middle
        lift: f32 = 0.0,
        // spare room below that control
        below: f32 = 0.0,
        // height of a label with only a bare key or swatch
        bare: Option<f32> = None,
        // room left of rows for check boxes
        indent: f32 = 0.0,
        // widest size of rows with labels above
        width: Option<f32> = None,
        // room right of controls in menu blocks
        right: f32 = 0.0,
        // narrowest and widest control beside that room
        least: f32 = 0.0,
        most: Option<f32> = None,
    }
    scroll: ScrollStyle {
        least: f32 = 20.0,
        reach: f32 = 6.0,
        band: f32 = 32.0,
        taper: f32 = 12.0,
        gutter: f32 = 6.0,
        // same beside list rows
        rows: Option<f32> = None,
        rows_band: Option<f32> = None,
        // solid bar in place of the faint one
        track: Option<Tint> = None,
        thumb: Option<Tint> = None,
        // room between thumb and track sides
        inset: f32 = 0.0,
        // arrow at an end with more content past it
        arrow: Option<Tint> = None,
        // dark line behind arrow
        arrow_shade: Option<Tint> = None,
    }
    section: SectionStyle {
        header: HeaderShape = HeaderShape::Band,
        // reach of open box past outer rows
        reach: f32 = 6.0,
        ink: Option<Tint> = Some(Tint::Slot(Slot::Text, u8::MAX)),
        height: f32 = 20.0,
        caret: f32 = 10.0,
        pad: f32 = 10.0,
        trailing: f32 = 0.55,
        rule: f32 = 1.0,
        edge: f32 = 1.0,
        // room beside title and note on a band
        title: f32 = 12.0,
        // edge of the box behind an open section
        box_edge: Option<Tint> = None,
        // title line of a header, divider colour while unset
        line: Option<Tint> = None,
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
        // accent line at chosen part
        mark: TabMark = TabMark::Under,
        ink: Option<Tint> = None,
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
        panel: Option<Tint> = None,
        panel_edge: Option<Tint> = None,
    }
    side: SideStyle {
        before: f32 = 14.0,
        after: f32 = 4.0,
        top: f32 = 4.0,
        height: f32 = 32.0,
        gap: f32 = 2.0,
        mark: RailMark = RailMark::Whole,
        // closed tabs then open one
        text: TextStyle = TextStyle::Compact,
        open: TextStyle = TextStyle::CompactStrong,
        align: RailText = RailText::Start,
        // room above rail
        above: f32 = 0.0,
        // line at page side and a second one inside it
        edge: Option<Tint> = None,
        shade: Option<Tint> = None,
        icon: f32 = 20.0,
        label: RailLabel = RailLabel::Beside,
        // dark edge behind icons
        relief: Relief = Relief::None,
        // layers of icon font art, bottom first
        tones: Few<Tone, { capacity::TONES }> = Few::default(),
    }
    slider: SliderStyle {
        thumb: ThumbShape = ThumbShape::Square,
        // least room of the number
        value: f32 = 40.0,
        place: ValuePlace = ValuePlace::Beside,
        text: TextStyle = TextStyle::Compact,
        ink: Option<Tint> = None,
        relief: Relief = Relief::None,
        // how far a value on the fill hangs below the track middle
        drop: f32 = 0.0,
        // value hangs past track ends
        loose: bool = false,
        // step marks past track ends, zero hides
        ticks: f32 = 0.0,
        tick_gap: f32 = 0.0,
        tick_ink: Option<Tint> = None,
    }
    status: StatusStyle {
        tint: f32 = 0.1,
        edge: f32 = 0.55,
        // line along top instead of tint
        strip: f32 = 0.0,
        shade: f32 = 0.45,
    }
    subs: SubsStyle {
        pad: f32 = 12.0,
        height: f32 = 28.0,
        // unused when joined
        gap: f32 = 12.0,
        accent: f32 = 2.0,
        mark: RailMark = RailMark::Whole,
        // closed tabs then open one
        text: TextStyle = TextStyle::Compact,
        open: TextStyle = TextStyle::CompactStrong,
    }
    swatch: SwatchStyle {
        size: f32 = 22.0,
        // same as size while unset
        height: Option<f32> = None,
        // colour strength at foot
        fade: f32 = 1.0,
        // step up at top and down at foot, a share of full
        bevel: f32 = 0.0,
        edge: Option<Tint> = None,
        // squares behind clear colour
        checker: bool = true,
    }
    table: TableStyle {
        head: Option<Tint> = None,
        // same as head while unset
        head_foot: Option<Tint> = None,
        text: TextStyle = TextStyle::Compact,
        // line under head
        rule: Option<f32> = None,
    }
    tabs: TabsStyle {
        strip: RailMark = RailMark::Whole,
        mark: TabMark = TabMark::Under,
        // same as a title band while unset
        height: Option<f32> = None,
        // close cross box, same as an icon while unset
        cross: Option<f32> = None,
        stroke: Option<f32> = None,
    }
    // pattern repeated over window background
    texture: TextureStyle {
        rows: Pattern = Pattern::default(),
        // one per digit
        colors: Few<Tint, SHADES> = Few::default(),
        cell: f32 = 1.0,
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
        header_gap: f32 = 3.0,
        clearance: f32 = 24.0,
        shadow: f32 = 0.85,
        pluck: f32 = 0.9,
        halo: f32 = 0.4,
    }
    touch: TouchStyle {
        lift: f32 = 0.0,
        sink: f32 = 1.0,
        film: f32 = 0.25,
        // box edges keep strength while disabled
        solid: bool = false,
    }
    window: WindowStyle {
        reach: f32 = 5.0,
        corner: f32 = 2.0,
        // floating window edge
        edge: Option<Tint> = None,
    }
}

impl BlocksStyle {
    pub(crate) fn below(&self) -> f32 { self.row_gap.unwrap_or(self.gap) }
}

impl CardStyle {
    pub(crate) fn pad(&self, usual: f32) -> Vec2 { Vec2::new(self.pad_x.unwrap_or(usual), self.pad_y.unwrap_or(usual)) }
}

impl ScrollStyle {
    pub(crate) fn beside(&self) -> f32 { self.rows.unwrap_or(self.gutter) }
}

impl CheckStyle {
    pub(crate) fn room(&self, usual: f32) -> f32 { self.gap.unwrap_or(usual) }
}

impl MenuStyle {
    pub(crate) fn page(&self, panel: Rect) -> Rect {
        let side = |side: Option<f32>| side.unwrap_or(self.margin);
        let (left, top): (f32, f32) = (side(self.left), side(self.top));
        let width: f32 = (panel.w - left - side(self.right)).max(0.0);
        Rect::new(panel.x + left, panel.y + top, width, (panel.h - top - side(self.bottom)).max(0.0))
    }
}

impl RowsStyle {
    // part of a row with labels above that holds label and control
    pub(crate) fn body(&self, row: Rect) -> Rect {
        if self.place == LabelPlace::Beside {
            return row;
        }

        Rect::new(row.x, row.y, self.width.map_or(row.w, |width| width.min(row.w)), row.h)
    }

    // label then control
    pub(crate) fn split(&self, row: Rect) -> (Rect, Rect) {
        match self.place {
            LabelPlace::Beside => row.splitLeft(self.label),
            LabelPlace::Above => self.body(row).splitBottom(self.below).0.splitTop(self.above),
        }
    }

    pub(crate) fn height(&self, control: f32) -> f32 {
        match self.place {
            LabelPlace::Beside => control,
            LabelPlace::Above => control + self.above + self.below,
        }
    }

    // width of a control that leaves room at row end
    pub(crate) fn span(&self, width: f32) -> f32 {
        let room: f32 = (width - self.right).max(self.least);
        self.most.map_or(room, |most| room.min(most)).min(width)
    }
}

impl TabsStyle {
    pub(crate) fn band(&self, usual: f32) -> f32 { self.height.unwrap_or(usual) }
}

impl TextureStyle {
    fn agree(&self) -> Result<(), GuiError> {
        let (needed, given): (usize, usize) = (self.rows.shades(), self.colors.len());
        if needed <= given {
            return Ok(());
        }

        Err(GuiError::Theme(format!("style.texture.rows needs {needed} colors, it has {given}")))
    }
}

#[cfg(test)]
mod tests {
    use super::RowsStyle;
    use crate::theme::Theme;
    use trellis_core::Vec2;
    use trellis_core::math::Rect;

    fn refused(text: &str, field: &str) {
        let error: String = Theme::parse(text).unwrap_err().to_string();
        assert!(error.contains(field), "{error}");
    }

    fn kept(text: &str) -> Theme {
        let theme: Theme = Theme::parse(text).unwrap();
        assert_eq!(Theme::parse(&theme.toToml().unwrap()).unwrap(), theme);

        assert_ne!(theme, Theme::default());
        theme
    }

    #[test]
    fn aTextureNeedsAColourForEveryDigit() {
        kept("[style.texture]\nrows = [\"01\", \"10\"]\ncolors = [\"#000000\", \"accent 5%\"]\n");

        refused("[style.texture]\nrows = [\"02\"]\ncolors = [\"#000000\"]\n", "style.texture.rows");
        refused("[style.texture]\ncell = -1.0\n", "style.texture.cell");
    }

    #[test]
    fn aFrameChecksEveryRing() {
        let theme: Theme = kept("[style.frame]\nrings = [{ color = \"border\", width = 2.0 }]\n");
        assert_eq!(theme.style.frame.rings.len(), 1);

        refused("[style.frame]\nrings = [{ color = \"border\", width = -2.0 }]\n", "style.frame.rings");
        refused("[style.frame]\nrings = [{ color = \"rim\", width = 2.0 }]\n", "rim");
    }

    #[test]
    fn aCrownKeepsItsColours() {
        kept("[style.crown]\ncolors = [\"accent\"]\nheight = 3.0\nfoot = 1.0\nfoot_color = \"#000000\"\n");

        let many: String = ["\"accent\""; 9].join(", ");
        refused(&format!("[style.crown]\ncolors = [{many}]\n"), "the most is 8");
    }

    #[test]
    fn tablesAndTabsTakeTheirOwnLook() {
        kept("[style.table]\nhead = \"#353534\"\nrule = 2.0\ntext = \"small\"\n");
        kept("[style.side]\ntext = \"strong\"\nopen = \"strong\"\n[style.nav]\ntext = \"strong\"\nopen = \"strong\"\n");
        kept("[style.button]\ntext = \"compact\"\n[style.field]\nrule = 0.0\n");

        refused("[style.table]\nrule = -1.0\n", "style.table.rule");
        refused("[style.table]\nhead = \"blue\"\n", "blue");
    }

    #[test]
    fn aBoxTakesItsTitleAndLines() {
        let theme: Theme = kept(
            "[style.card]\ntitle = \"border\"\nrelief = \"shadow\"\nline = \"#303030\"\ndrop = 1.0\npad_y = 6.0\n",
        );
        assert_eq!(theme.style.card.pad(12.0), Vec2::new(22.0, 6.0));

        refused("[style.card]\ntitle = \"below\"\n", "below");
        refused("[style.card]\nlift = -1.0\n", "style.card.lift");
    }

    #[test]
    fn stackedBlocksUseTheirOwnGapWhenSet() {
        assert_eq!(kept("[style.blocks]\ncolumns = \"filled\"\nrow_gap = 4.0\n").style.blocks.below(), 4.0);

        assert_eq!(Theme::default().style.blocks.below(), 12.0);
    }

    #[test]
    fn labelsAboveSplitTheirRow() {
        let row: Rect = Rect::new(10.0, 10.0, 300.0, 35.0);
        let beside: RowsStyle = RowsStyle::default();
        assert_eq!(beside.split(row), row.splitLeft(125.0));
        assert_eq!(beside.height(21.0), 21.0);

        let above: RowsStyle =
            kept("[style.rows]\nplace = \"above\"\nabove = 14.0\nindent = 20.0\nwidth = 158.0\n").style.rows;
        let (label, control): (Rect, Rect) = above.split(row);
        assert_eq!(label, Rect::new(10.0, 10.0, 158.0, 14.0));
        assert_eq!(control, Rect::new(10.0, 24.0, 158.0, 21.0));
        assert_eq!(above.height(21.0), 35.0);
    }

    #[test]
    fn controlsTakeTheirShapes() {
        kept("[style.slider]\nthumb = \"none\"\nplace = \"end\"\nrelief = \"outline\"\nink = \"text\"\n");
        kept("[style.dropdown]\nmark = \"triangle\"\nmark_ink = \"#a2a2a2\"\nmark_shade = \"#000000\"\n");
        kept("[style.item]\nchosen = \"ink\"\nheight = 14.0\n");
        kept("[style.swatch]\nheight = 8.0\nfade = 0.6\nedge = \"#0a0a0a\"\n");
        kept("[style.check]\ntext = \"body\"\ngap = 12.0\nlift = 1.0\n");
        kept("[style.popup]\npad = 1.5\nfill = \"#232323\"\nedge = \"border\"\n");

        refused("[style.slider]\nplace = \"over\"\n", "over");
        refused("[style.item]\nheight = -4.0\n", "style.item.height");
    }

    #[test]
    fn theMenuRailTakesItsLook() {
        kept("[style.side]\nmark = \"join\"\nlabel = \"hidden\"\nrelief = \"shadow\"\nedge = \"#303030\"\n");
        kept("[style.menu]\nleft = 18.0\nreserve = 16.0\npanel = \"#00000000\"\npanel_edge = \"#00000000\"\n");

        let theme: Theme = kept("[style.side]\ntones = [{ top = \"text\", bottom = \"text -60\" }]\n");
        assert_eq!(theme.style.side.tones.len(), 1);

        refused("[style.side]\ntones = [{ top = \"shine\", bottom = \"text\" }]\n", "shine");
        refused("[style.side]\nicon = -1.0\n", "style.side.icon");
        refused("[style.menu]\nreserve = -1.0\n", "style.menu.reserve");
    }
}
