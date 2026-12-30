# Trellis

Immediate mode GUI framework for Rust desktop apps, drawn with wgpu. It has widgets, docking, menus, motion and themes in TOML. It started as a port of my C# Trellis menu framework, which is archived in [`unity/`](unity/README.md).

Runs on Linux (Wayland and X11). It builds for Windows but has not been tested there.

## Setup

```toml
[dependencies]
trellis = { git = "https://github.com/qad3n/trellis-rs" }
```

Needs Rust with edition 2024 and a Vulkan, Direct3D 12 or OpenGL driver. The repo is private, so set `CARGO_NET_GIT_FETCH_WITH_CLI=true` if cargo cannot log in.

## Example

```rust,no_run
use trellis::host::{self, App, Commands, Frame, WindowKey, WindowSpec};
use trellis::render::Gpu;
use trellis::{Gui, GuiError, Level, Theme, Unit};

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
        self.m_gui = Some(Gui::new(gpu, Theme::default())?);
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

The examples show the rest:

```sh
cargo run --example gallery   # every widget, with a live theme editor
cargo run --example menu      # tabbed settings menu
cargo run --example panel     # small window with its own title band
```

All three take `--style <name>` or `--style my-theme.toml`. `menu` and `panel` also take `--out picture.png` to draw to a file without a window.

## Themes

Pick a style to start from and list only what changes. A file without `base` starts from the default style. Unknown keys and values out of range are errors.

```toml
base = "site"

[palette]
accent = "#7cc4ff"

[rounding]
widget = 4.0

[style.check]
mark = "switch"

[controls.button]
hover = { top = "accent", bottom = "accent 50%" }
```

| Style | Look |
| --- | --- |
| `skoot` | Default, near black with a blue accent, woven background, gradient controls |
| `trellis` | Flat dark, same as the C# version's `Trellis` style |
| `site` | Warm greys, titled boxes, blue links |
| `paper` | Light, rounded |

A colour is `#rrggbb`, `#rrggbbaa` or a palette name with an optional strength. The files in `gui/styles` show the other sections, and the Theme page of the gallery saves a complete theme to copy keys from.

`Theme::load(path)` reads a theme and `gui.setTheme(theme)` applies it live. A theme for one project belongs in that project, not here.

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
```

`bridge/build.sh` builds the C interface library for games on Linux and Windows. With `--quick` it rebuilds only changed code, for local runs. The plain build is the one to ship.

`core` holds math and motion, `render` the wgpu drawing, `gui` everything else, and `trellis` re-exports all three. `unity` is the archived C# version and cargo ignores it. The tests compare the math against numbers printed by the C# code, stored in `golden/trellis.txt`.

## License

MIT or Apache-2.0, except `unity/` which is LGPL-3.0. The fonts in `gui/fonts` keep their own licenses.
