# Trellis

Immediate mode GUI framework for Rust desktop apps, drawn with wgpu. Port of the C# Trellis menu framework, with the same widgets, look, motion and math. The library supplies the widgets and layout. A theme file decides how they look.

Runs on Linux (Wayland and X11). It also builds for Windows, which has not been tested on a real machine.

## Crates

| Crate | Holds |
| --- | --- |
| `trellis` | Everything below under one name, the one to depend on |
| `trellis_gui` | Widgets, layout, menu, docking, theme, windows |
| `trellis_render` | wgpu drawing |
| `trellis_core` | Math, colour, easing, springs, hashing, safe file writes |

## Setup

```toml
[dependencies]
trellis = { git = "https://github.com/qad3n/trellis-rs" }
```

The repository is private, so cargo needs git access to it. If cargo cannot log in, set `CARGO_NET_GIT_FETCH_WITH_CLI=true` to use the git login.

Requires a Rust toolchain with edition 2024 and a Vulkan, Direct3D 12 or OpenGL driver.

## A small app

```rust,no_run
use trellis::host::{self, App, Commands, Frame, WindowKey, WindowSpec};
use trellis::render::Gpu;
use trellis::{Gui, GuiError, Level, Preset, Unit};

#[derive(Default)]
struct Hello {
    m_gui: Option<Gui>,
    m_name: String,
    m_volume: f32,
}

impl App for Hello {
    fn start(&mut self, commands: &mut Commands) {
        commands.open(WindowSpec { m_title: "Hello".to_string(), ..WindowSpec::default() });
    }

    fn load(&mut self, gpu: &mut Gpu) -> Result<(), GuiError> {
        self.m_gui = Some(Gui::new(gpu, Preset::Trellis.theme()?)?);
        Ok(())
    }

    fn frame(&mut self, window: WindowKey, frame: &mut Frame<'_>) {
        let Some(mut gui) = self.m_gui.take() else {
            return;
        };

        gui.frame(window, frame, |ui| {
            ui.header("Profile");
            ui.input(&mut self.m_name, "Type a name");
            ui.sliderRow("Volume", &mut self.m_volume, 0.0..=1.0, Unit::Percent);
            if ui.button("Save").primary().clicked() {
                ui.toast(Level::Success, "Saved");
            }
        });
        self.m_gui = Some(gui);
    }
}

fn main() -> Result<(), GuiError> { host::run(Hello::default()) }
```

## Samples

```sh
cargo run --example gallery
cargo run --example menu
cargo run --example panel
```

`gallery` shows every widget and edits the live theme, `menu` is the tabbed menu window and `panel` is a small window with its own title band and footer. All three take `--style <name>` or `--style my-theme.toml`. `shot`, `menu` and `panel` draw to a file without a window when given `--out picture.png`.

## Theme

`Theme::load(path)` reads a TOML file, `Theme::save(path)` writes one and `gui.setTheme(theme)` applies it live. Name a style to start from and list only what changes:

```toml
base = "site"

[palette]
accent = "#7cc4ff"

[rounding]
widget = 4.0

[style.check]
mark = "switch"

[style.tabs]
mark = "over"
```

| Section | Sets |
| --- | --- |
| `look` | Accent, tint and opacity the other colours follow |
| `palette` | Each colour by name |
| `spacing`, `sizes`, `fonts` | Shared measurements |
| `rounding` | Corners, all square by default |
| `motion` | Animation profile and length |
| `style.<widget>` | Measurements and shapes of one widget |
| `controls.<control>` | Edge, text colour and top to bottom fill of one control per state |

Styles that ship, by `Preset` or `base` name:

| Name | Look |
|---|---|
| `trellis` | Default, same as C# |
| `site` | Warm greys, titled boxes, blue links |
| `paper` | Light, rounded |
| `skoot` | Near black, woven background, striped frame, gradient controls |

A style can change more than sizes and colours. All of these are off by default:

| Section | Sets |
|---|---|
| `style.texture` | Small pattern repeated over the window background |
| `style.frame`, `style.crown` | Lines around a window, strip along its top |
| `style.card`, `style.blocks` | Box titles above, in the border or in a bar, inner line, columns that fill the page |
| `style.side`, `style.menu` | Tab rail that joins the open page, room around the page, hidden title |
| `style.rows`, `style.check`, `style.slider`, `style.dropdown`, `style.item`, `style.popup`, `style.swatch` | Label place, value on the slider fill, list mark, chosen row, swatch shape |
| `style.table`, `style.link` | Head, rule, row and link colours |
| `style.relief` | Shadow or outline colour behind text that asks for one |

A colour is `"#rrggbb"`, `"#rrggbbaa"`, a palette name or one with a strength such as `"accent 50%"`:

```toml
[controls.button]
edge = "#0a0a0a"
normal = { top = "#242424", bottom = "#1f1f1f" }
hover = { top = "accent", bottom = "accent 50%" }
```

Unknown keys and values out of range are errors. The Theme page of the gallery edits colours, text sizes and rounding and saves the whole theme.

For a project with its own brand, keep one theme file in the project and pass it to `Gui::new`. Nothing about a brand belongs in this repository.

## What is inside

- **Text and buttons**: labels, headings, links, bullets, rich text, buttons with tones, button rows, icon buttons, badges, chips, tags
- **Input**: text, password, text area, number, slider, range, vector, checkbox, toggle, radio, segmented, dropdown, multi select, state cycle, key binding, colour picker, file picker
- **Labelled rows**: slider, password, action, apply, roll, key, multi select and cycle rows, info, count, note and status lines
- **Containers**: rows, columns, grids, forms, panels, sections, headers, tabs, scroll areas, splitters, sidebars, docks, floating windows, dialogs, menus, tooltips, toasts
- **Data**: lists with marks, pictures and nesting, tables, trees, selection lists, logs, boards that pan and zoom
- **Whole windows**: `Menu` for a tabbed settings menu, `Shell` for a small window with its own title band
- **Motion**: one setting for the whole interface with reveals, page slides, row moves and ripples

## Differences from C#

- Widgets act when the mouse is released, C# acts when it is pressed. Tabs and dialog buttons of `Menu` act on press as in C#.
- Text fields have no length limit unless one is set.
- Dropdowns gain a search box on long lists, arrow keys and a maximum height.
- Text fields gain undo, shift click, double click and input methods, and Tab reaches every widget.
- Sliders move freely unless given a step, C# derives one from the range. A typed value past the range offers Reset with no warning first.
- Toasts have a fixed scale, reading time and count, and do not colour `[id]` text.
- Dialog width comes from the theme, C# picks one of two widths.
- Markup works in `ui.rich` only and has no italics, gradients or links.
- Characters missing from the theme's fonts come from the fonts installed on the machine.
- Rows animate in and out through `ui.present`.
- Unity hooks such as cursor locking and game input blocking are left out.

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
```

`golden/trellis.txt` holds numbers printed by the C# code, and the tests compare this port against them.

## License

MIT or Apache-2.0. The fonts in `gui/fonts` keep their own licenses.
