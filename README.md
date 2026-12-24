# TOTEMui for GPUI

Pixel-sharp instrument controls and readouts for native Rust apps, on [GPUI](https://gpui.rs).

![A fader with its scale, history, output meter and key bindings](docs/media/fader.png)

**[TOTEMui](https://github.com/iltimasd/totemui) is the work of Iltimas Doha**, who created the concept, design and components for Svelte 5. This is an unofficial community port, made from [TOTEMui for React](https://github.com/Mario-SO/totemui-react).

> **Status:** all 61 components are ported. The crate is not on crates.io yet, so depend on this repository.

## Quickstart

```toml
[dependencies]
gpui = "0.3"
gpui_platform = { version = "0.3", features = ["font-kit", "wayland", "x11"] }
totemui = { git = "https://github.com/Mario-SO/totemui-rs" }
```

Give a `Fader` and a `Meter` the same number. Drag the diamond, or focus it and use the arrow keys.

```rust,no_run
use gpui::{AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, WindowOptions, div, px};
use totemui::{Fader, FaderOm, Meter, Theme};

struct Channel {
    gain: f64,
}

impl Render for Channel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(16.0))
            .bg(Theme::of(cx).ink)
            .child(
                Fader::new("gain", "GAIN", self.gain)
                    .on_change(cx.listener(|channel, gain: &f64, _, cx| {
                        channel.gain = *gain;
                        cx.notify();
                    }))
                    .om(FaderOm::new().label(true).value(true).scale(true)),
            )
            .child(Meter::new(self.gain))
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        totemui::init(cx);
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Channel { gain: 70.0 }))
            .detach();
    });
}
```

The fader is a **signal**: it sends each edit to `on_change`. The meter is a **readout**: it draws whatever value you give it.

- **You own the value** when you pass `on_change`. The control shows what your next render passes in.
- **The control owns it** when you do not. It keeps its own edits, and follows the value whenever you change it.
- **`on_commit`** runs once per gesture, with the final value and whether it came from the pointer, the keyboard or the wheel.

## Optionally maximal

A component starts bare. Its `om(..)` settings add parts to it, and each part takes `true`, a tweak, or something of your own.

```rust
use totemui::{Fader, FaderOm, Label, Part, Tone, Value, ValueOm, prelude::*};

let send = Fader::new("send", "SEND", 50)
    .om(FaderOm::new()
        .label(true)
        .value(Part::with(|value: Value| value.om(ValueOm::new().unit("%"))))
        .scale(true))
    .below(|send, _, _| Label::new(if send.active { "ADJUSTING" } else { "READY" }).tone(Tone::Green));
```

`above`, `below`, `leading` and `trailing` place your own elements around any component. Each gets the component's live, typed reading.

Coming from React? [Porting](docs/PORTING.md) maps every idea to its Rust counterpart.

## The gallery

```sh
cargo gallery                      # the landing page
cargo gallery catalog              # the catalog
cargo gallery fader                # the catalog, at one component
cargo gallery template/synth       # one of the templates; add /source to read it
cargo shot fader fader.png --om    # draw a component to a file, with every part on
```

Building needs the latest stable Rust. On Linux, install the [libraries GPUI needs](https://gpui.rs/docs/platforms/linux/) first, and `libasound2-dev` (ALSA) for the sound of the synth template. `--no-default-features` builds the gallery without sound. Drawing to a file works on macOS and Linux.

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) has the recipe for adding a component, and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how the pieces fit.

## Credits and license

**Iltimas Doha** created the [original TOTEMui](https://github.com/iltimasd/totemui), including the design, components and Optionally Maximal concept. The code is [MIT licensed](LICENSE).

`Globe` draws its land and borders from [Natural Earth](https://www.naturalearthdata.com/), which is in the public domain, at one degree of detail.

The library embeds Departure Mono by Helena Zhang. The gallery also uses DotGothic16 by the DotGothic16 Project Authors and IBM Plex Mono by IBM. All three use the SIL Open Font License 1.1; each license is next to its font.
