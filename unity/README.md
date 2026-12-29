# Trellis

Archived. New work goes into the Rust version in the root of this repo.

IMGUI menu framework for Unity IL2CPP mods on BepInEx 6. It draws a themed window with tabs, widgets, popups and notifications.

`sample/` is a complete plugin to copy from.

## Setup

Add this repo as a submodule named `trellis` beside your plugin, then add the source to your plugin's `.csproj`:

```xml
<ItemGroup>
  <Using Include="Trellis" />
  <Compile Include="../trellis/unity/source/**/*.cs" Link="trellis/%(RecursiveDir)%(Filename)%(Extension)" />
</ItemGroup>
```

Bind the host once. Only the log sinks are required.

```csharp
Host.bind(new Host.Bindings
{
    m_debug = log.LogDebug,
    m_info = log.LogInfo,
    m_warn = log.LogWarning,
    m_trace = log.LogDebug,
    m_exception = (where, ex) => log.LogError($"{where}: {ex}")
});
```

Drive it from a MonoBehaviour:

```csharp
void Update()
{
    if (Input.GetKeyDown(KeyCode.F1))
        MenuHost.toggle();

    MenuHost.update(true);
}

void OnGUI()
{
    MenuHost.cacheInput();
    MenuHost.onGUI();
    Notifications.onGUI();
}
```

## A menu

```csharp
static bool m_enabled = true;
static float m_speed = 1f;

static readonly Page kMain = Ui.page(drawGeneral);

static void install()
{
    MenuHost.setTitle("My Mod", "v1.0");
    MenuHost.setTabs(new[] { new TabRow("MAIN", kMain.draw) });
}

static void drawGeneral()
{
    Ui.header("General");
    Ui.toggle(ref m_enabled, "Enabled");
    Ui.slider(ref m_speed, "Speed", 0f, 4f);
    Ui.button("Reset", reset);
}
```

Widgets take a field by `ref` and return true when it changes.

Rows that only show sometimes slide in and out:

```csharp
using (Ui.Reveal open = Ui.reveal(m_enabled))
{
    if (open)
        Ui.slider(ref m_speed, "Speed", 0f, 4f);
}
```

A box with its title set into the top line groups rows inside a block:

```csharp
using (Ui.fieldset("Limits"))
    Ui.slider(ref m_speed, "Speed", 0f, 4f);
```

Popups and notifications:

```csharp
MenuHost.showConfirm("Reset everything?", reset);
Notifications.push(level: 0, tag: "INFO", message: "Saved");
```

## Style

`ThemeConfig.Style` picks the look. `Skoot` is the default, `Trellis` is the flat look with a wider rail and round controls. `Theme.AccentColor` and the other `ThemeConfig` fields apply to both.

## License

LGPL-3.0, see [COPYING.LESSER](COPYING.LESSER).
