# Trellis

Immediate mode GUI framework for Rust desktop apps, drawn with wgpu. It has widgets, docking, menus and motion. It started as a port of my C# Trellis menu framework, which is archived in [`unity/`](unity/README.md).

Runs on Linux (Wayland and X11). It builds for Windows but has not been tested there.

![Settings menu with sub tabs and blocks packed into columns](docs/images/settings.png)

## Layouts

| | |
| --- | --- |
| ![List beside a details column](docs/images/library.png) | ![Charts, a table and progress rows](docs/images/stats.png) |
| List and details in pinned columns | Charts above a table |
| ![Question over a dimmed menu](docs/images/dialog.png) | ![Docked panels around a widget page](docs/images/gallery.png) |
| Question over the menu | Docked panels that move, tab and split |

![Small sign in window with its own title band](docs/images/panel.png)

A small window that draws its own title band. The first four come from the `showcase` example, the others from `gallery` and `panel`.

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
cargo run --example gallery    # every widget in docked panels
cargo run --example showcase   # the menu layouts above
cargo run --example menu       # smallest tabbed menu
cargo run --example panel      # small window with its own title band
```

`showcase`, `menu` and `panel` take `--out picture.png` to draw to a file without a window. Steps before it click through the interface, as in `click:STATS --scale 2 --out stats.png` for `showcase`.

## Style

There is one style, `skoot`: near black with a blue accent, a woven background and gradient controls. `Theme::default()` is all an app needs. Its values are in [`gui/styles/skoot.toml`](gui/styles/skoot.toml).

## Development

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
```

`bridge/build.sh` builds the C interface library for games on Linux and Windows. With `--quick` it rebuilds only changed code, for local runs. The plain build is the one to ship.

`core` holds math and motion, `render` the wgpu drawing, `gui` everything else, and `trellis` re-exports all three. `unity` is the archived C# version and cargo ignores it. The tests compare the math against numbers printed by the C# code, stored in `golden/trellis.txt`.

## License

MIT or Apache-2.0, except `unity/` which is LGPL-3.0. The fonts in `gui/fonts` keep their own licenses.
