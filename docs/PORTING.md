# Porting

The React package is the source of truth: [totemui-react](https://github.com/Mario-SO/totemui-react). This crate has the same components, parts, sizes and behavior. It differs where Rust, GPUI or a native window has its own way of doing something. This page says where.

## From React to Rust

| React | Rust |
| --- | --- |
| `import 'totemui-react/theme.css'` | `totemui::init(cx)`, once, before opening a window |
| `<Fader label="GAIN" value={70} />` | `Fader::new("gain", "GAIN", 70)`. The first argument is a GPUI element id |
| Props | Methods: `.length(240.0)`, `.curve(Curve::Log)`, `.disabled(true)` |
| `min`, `max` | `.range(20, 20_000)` |
| `onValueChange`, `onCheckedChange`, `onSelectedChange` | `.on_change(…)`, which receives `&T`, so `cx.listener` fits |
| `onCommit(value, edit)` | `.on_commit(…)`, which receives `&Edit<T>` with `value` and `source` |
| `onClick` | `.on_click(…)`, which receives GPUI's `ClickEvent` |
| Controlled and uncontrolled | The same rule: with `on_change` the caller owns the value |
| `om={{ label: true }}` | `.om(FaderOm::new().label(true))` |
| `om={false}` | `.om(MeterOm::none())`, for components that have parts on by default |
| `om={{ value: { treatment: 'plain' } }}` | `Part::with(\|value: Value\| value.treatment(Treatment::Plain))` |
| `om={{ value: reading => … }}` | `Part::custom(\|reading: &FaderReading, window, cx\| …)` |
| `om={{ meter: { value: 64 } }}` | `.meter(Meter::new(64))`: a part only the caller can fill takes the readout itself |
| `on ? {…} : undefined` | `on.then(\|\| …)`: every part takes an `Option` |
| `above`, `below`, `leading`, `trailing` | The same names, on the `Regions` trait in `totemui::prelude` |
| String unions such as `tone="blue"` | Enums such as `Tone::Blue` |
| `--tt-ink` and the other tokens | Fields of `Theme`. `Theme { … }.set(cx)` changes them everywhere, `ThemeScope` inside one element |
| `createClock(15)`, `useClockFps(clock)` | `Clock::new(Fps::Fps15, cx)`, and `cx.observe(clock.entity(), …)` |
| `range` on a `Spectrum` or a `Chart` | `.span(…)`, because `.range(…)` is always `min` and `max` |
| `from` and `to` on a `Piano` | `.range(48, 72)` |
| `onNoteOn(note, edit)`, `onNoteOff(note)` | `.on_note_on(…)`, which receives a `&PianoNote` with all three, and `.on_note_off(…)` |
| `Track` in `EventLanes` | `LaneTrack` |
| `playhead: { at: 24, om }` on `EventLanes` | `.playhead(24.0)`, or `LanePlayhead::new(24.0).with(…)` to adjust it |
| `<Layer d={1}>` | `Layer::new(1.0, child)` |
| `useParallax()` | `totemui::parallax(cx)`, while rendering |
| `useBindings({ 'Shift+A': arm })` | `Bindings::new("app").whole_window().on("Shift+A", …)`, around the window |
| `useBindings({ … }, ref)` | The same without `whole_window`, around the part of the window |

## What the DOM did

| In the browser | Here |
| --- | --- |
| Class names, `style` and native attributes | None. Restyle through `Theme`, resize through the component's own methods, and place it with a `div` |
| `name`, `form` and form reset | None. Collect values in `on_commit`, send them from `on_submit` of a `TextInput`, and reset by passing the initial value |
| Server rendering, `'use client'` | Nothing to do |
| `prefers-reduced-motion` | GPUI's `cx.reduce_motion()`, which reads the platform setting |
| Forced colors | None. Set a `Theme` with the contrast you need |
| `aria-label` on a readout | `.id("level").aria_label("INPUT LEVEL")`. GPUI needs an id to describe an element, so a readout without one is silent |
| `aria-disabled` | GPUI 0.3 has no such state. A disabled control leaves the tab order and offers no actions |
| Text selection | Only in `TextInput` and `CommandMenu`. GPUI's text elements cannot be selected |
| A native text field | Drawn and edited by the library, with the platform's own keys, clipboard and input methods. There is no context menu, spell checker or autofill. Assistive technology reads the text, but GPUI 0.3 cannot tell it where the caret is or let it set the text |
| `zoom` on a `Value`, and text of several lines in a `Label` | `Value::scale(3)`, `Label::wrap(true)` |
| `placeholder`, `maxLength`, `autoFocus`, `onFocus`, `onBlur`, `onSelectionChange` on a `TextInput` | `.placeholder(…)`, `.max_length(…)`, `.auto_focus(true)`, `.on_focus_change(…)`, `.on_selection_change(…)`. A selection is a range of bytes |
| A shortcut without ⌘ or Ctrl while typing | The same: `Bindings` leaves such keys to the field |
| The list a `<select>` opens | Drawn by the library, below the field or above it when there is no room. Arrows, Home, End, typing, Escape and dragging to an option work as in a native one |
| `aria-live` on a `Stepper` | GPUI 0.3 has no such state. The value is there to read, but is not announced when it changes |
| `onSelectedChange`, `onExpandedChange` on a `Tree` | `.on_selected_change(…)`, `.on_expanded_change(…)` |
| `--tt-tree-width`, `--tt-command-width` | `.width(…)` |
| `--tt-dropdown-arrow` | A `ThemeScope` around the `Dropdown` that changes `blue` |
| The two hidden range inputs of an `XYPad` | Two sliders with nothing to see, one for each axis, over the whole pad |
| The hidden range inputs of a `RangeSelector` and an `Envelope` | Sliders with nothing to see, one for each end or stage |
| The `<table>` in a `Heatmap`, and the `title` of a cell | Table roles and a tooltip. Both need an `.id(…)`, like every description of a readout |
| `mix-blend-mode: difference` under the playhead of a `StepGrid` | GPUI has no blend modes. The library works out the color of each pixel |
| `--tt-waveform`, `--tt-spectrum` | `.tone(…)` |
| A mark centered on a contact of a `Scope` or a `Globe`, a code on the dial of a `Globe`, a slot on its place around a `WheelSelector`, or an icon in an `EventLanes` row | The same, rounded to a whole pixel where CSS leaves half of one |
| The clock a `Scope` turns by | `.clock(&clock)`. Without it the scope runs one of its own at 15 frames a second |
| `region` and `selected` of a `Globe` | `.region(Some("BRA"))`, `.selected(Some("mad"))`. Without `.on_region_change(…)` it keeps the region that people pick |
| `lat` and `lon` of a `GlobeBlip`, and the ends of a route | `GlobeBlip::new("mad", (40.4, -3.7))`, `GlobeRoute::new("mad", (0.0, 0.0))` |
| `countries` | `COUNTRIES` |
| The clock a `Globe` turns by | `.clock(&clock)`, as for a `Scope` |
| `src/lib/internal/world.ts` and `countries.ts` | `internal/world.rs` and `countries.rs`, the same data. Copy it again when it changes there |
| Scrollbars | None. GPUI does not draw them; the wheel, the trackpad and the keyboard scroll |
| `touch-action`, pointer capture | GPUI delivers a drag to the control it started on until the button comes up |
| `<dialog>` and `showModal()` | `Dialog` draws its own layer over the window, keeps Tab inside it, and returns focus. GPUI 0.3 cannot tell assistive technology that it is modal |
| The box of a `Dialog`, which shrinks to its content though the CSS wants it as wide as the dialog | As wide as `.width(…)` |
| `role="alert"`, `role="status"` and `role="log"` | The same roles. GPUI 0.3 has no setting for live regions, so the platform decides what it reads aloud |
| `autoFocus` in a `Dialog` | `.auto_focus(true)` on a `TextInput`. Otherwise the close button has focus |
| Text as a child of `Alert` or `Dialog` | `.message(…)`, which wraps. Other children come after it |
| A table's automatic column widths | The same for text and numbers. `TableCell::custom(width, …)` says how wide its drawing is |
| `PointerEvent.pressure` | GPUI does not report it with a press. `TriggerPadHit::pressure` is always `None` |
| `--tt-log-width` and the like | `.width(…)` on `Log`, `ChatOutput`, `Alert`, `Dialog` and `FaceKeys` |
| CSS that takes the box off a `<select>` | `Dropdown::flat(true)` |
| `aria-label` and `aria-pressed` on a `Button` | `.aria_label(…)` and `.aria_pressed(…)`. For another control, its label is that name; draw the one on screen with `.label(Part::with(\|_\| Label::new("GAIN")))` |
| `zoom: 2` | None. GPUI 0.3 scales a whole window and never a part of one, and offers an app no way to set that. A component draws in whole pixels with text at 11, so a larger rem changes nothing. Turn the display's scale up instead |
| A thrown `RangeError` | A panic that names the component. Each type lists its conditions under "Panics" |

Two more things follow from GPUI:

- It reports the key that was typed, and not its place on the keyboard. Chords such as `Shift+Digit3` therefore assume a US layout.
- It has no letter spacing, so the library places each glyph itself. See [Architecture](ARCHITECTURE.md#text).

## Checklist

### Signals

| | Component | Gallery id | Source | Port |
| --- | --- | --- | --- | --- |
| ✅ | `Button` | `btn` | `src/lib/signals/Button.tsx` | [`button.rs`](../crates/totemui/src/signals/button.rs) |
| ✅ | `Switch` | `switch` | `src/lib/signals/Switch.tsx` | [`switch.rs`](../crates/totemui/src/signals/switch.rs) |
| ✅ | `Fader` | `fader` | `src/lib/signals/Fader.tsx` | [`fader.rs`](../crates/totemui/src/signals/fader.rs) |
| ✅ | `Encoder` | `enc` | `src/lib/signals/Encoder.tsx` | [`encoder.rs`](../crates/totemui/src/signals/encoder.rs) |
| ✅ | `XYPad` | `pad` | `src/lib/signals/XYPad.tsx` | [`xy_pad.rs`](../crates/totemui/src/signals/xy_pad.rs) |
| ✅ | `TextInput` | `input` | `src/lib/signals/TextInput.tsx` | [`text_input.rs`](../crates/totemui/src/signals/text_input.rs) |
| ✅ | `Selector` | `sel` | `src/lib/signals/Selector.tsx` | [`selector.rs`](../crates/totemui/src/signals/selector.rs) |
| ✅ | `TriggerPad` | `trig` | `src/lib/signals/TriggerPad.tsx` | [`trigger_pad.rs`](../crates/totemui/src/signals/trigger_pad.rs) |
| ✅ | `Stepper` | `step` | `src/lib/signals/Stepper.tsx` | [`stepper.rs`](../crates/totemui/src/signals/stepper.rs) |
| ✅ | `OptionRow` | `opt` | `src/lib/signals/OptionRow.tsx` | [`option_row.rs`](../crates/totemui/src/signals/option_row.rs) |
| ✅ | `Scrubber` | `scrub` | `src/lib/signals/Scrubber.tsx` | [`scrubber.rs`](../crates/totemui/src/signals/scrubber.rs) |
| ✅ | `RangeSelector` | `range` | `src/lib/signals/RangeSelector.tsx` | [`range_selector.rs`](../crates/totemui/src/signals/range_selector.rs) |
| ✅ | `Transport` | `trans` | `src/lib/signals/Transport.tsx` | [`transport.rs`](../crates/totemui/src/signals/transport.rs) |
| ✅ | `StepGrid` | `steps` | `src/lib/signals/StepGrid.tsx` | [`step_grid.rs`](../crates/totemui/src/signals/step_grid.rs) |
| ✅ | `WheelSelector` | `wsel` | `src/lib/signals/WheelSelector.tsx` | [`wheel_selector.rs`](../crates/totemui/src/signals/wheel_selector.rs) |
| ✅ | `Dropdown` | `drop` | `src/lib/signals/Dropdown.tsx` | [`dropdown.rs`](../crates/totemui/src/signals/dropdown.rs) |
| ✅ | `Tabs` | `tabs` | `src/lib/signals/Tabs.tsx` | [`tabs.rs`](../crates/totemui/src/signals/tabs.rs) |
| ✅ | `Tree` | `tree` | `src/lib/signals/Tree.tsx` | [`tree.rs`](../crates/totemui/src/signals/tree.rs) |
| ✅ | `Envelope` | `env` | `src/lib/signals/Envelope.tsx` | [`envelope.rs`](../crates/totemui/src/signals/envelope.rs) |
| ✅ | `CommandMenu` | `cmd` | `src/lib/signals/CommandMenu.tsx` | [`command_menu.rs`](../crates/totemui/src/signals/command_menu.rs) |
| ✅ | `Piano` | `piano` | `src/lib/signals/Piano.tsx` | [`piano.rs`](../crates/totemui/src/signals/piano.rs) |

### Readouts

| | Component | Gallery id | Source | Port |
| --- | --- | --- | --- | --- |
| ✅ | `Label` | `label` | `src/lib/readouts/Label.tsx` | [`label.rs`](../crates/totemui/src/readouts/label.rs) |
| ✅ | `Binding` | `bind` | `src/lib/readouts/Binding.tsx` | [`binding.rs`](../crates/totemui/src/readouts/binding.rs) |
| ✅ | `Value` | `value` | `src/lib/readouts/Value.tsx` | [`value.rs`](../crates/totemui/src/readouts/value.rs) |
| ✅ | `Time` | `time` | `src/lib/readouts/Time.tsx` | [`time.rs`](../crates/totemui/src/readouts/time.rs) |
| ✅ | `StateLamp` | `lamp` | `src/lib/readouts/StateLamp.tsx` | [`state_lamp.rs`](../crates/totemui/src/readouts/state_lamp.rs) |
| ✅ | `Scale` | `scale` | `src/lib/readouts/Scale.tsx` | [`scale.rs`](../crates/totemui/src/readouts/scale.rs) |
| ✅ | `Grid` | `grid` | `src/lib/readouts/Grid.tsx` | [`grid.rs`](../crates/totemui/src/readouts/grid.rs) |
| ✅ | `Meter` | `meter` | `src/lib/readouts/Meter.tsx` | [`meter.rs`](../crates/totemui/src/readouts/meter.rs) |
| ✅ | `Sparkline` | `spark` | `src/lib/readouts/Sparkline.tsx` | [`sparkline.rs`](../crates/totemui/src/readouts/sparkline.rs) |
| ✅ | `MovementTrail` | `trail` | `src/lib/readouts/MovementTrail.tsx` | [`movement_trail.rs`](../crates/totemui/src/readouts/movement_trail.rs) |
| ✅ | `Counter` | `count` | `src/lib/readouts/Counter.tsx` | [`counter.rs`](../crates/totemui/src/readouts/counter.rs) |
| ✅ | `Delta` | `delta` | `src/lib/readouts/Delta.tsx` | [`delta.rs`](../crates/totemui/src/readouts/delta.rs) |
| ✅ | `Panel` | `panel` | `src/lib/readouts/Panel.tsx` | [`panel.rs`](../crates/totemui/src/readouts/panel.rs) |
| ✅ | `Header` | `head` | `src/lib/readouts/Header.tsx` | [`header.rs`](../crates/totemui/src/readouts/header.rs) |
| ✅ | `Status` | `stat` | `src/lib/readouts/Status.tsx` | [`status.rs`](../crates/totemui/src/readouts/status.rs) |
| ✅ | `Chip` | `chip` | `src/lib/readouts/Chip.tsx` | [`chip.rs`](../crates/totemui/src/readouts/chip.rs) |
| ✅ | `FrequencyTag` | `ftag` | `src/lib/readouts/FrequencyTag.tsx` | [`frequency_tag.rs`](../crates/totemui/src/readouts/frequency_tag.rs) |
| ✅ | `Marker` | `mark` | `src/lib/readouts/Marker.tsx` | [`marker.rs`](../crates/totemui/src/readouts/marker.rs) |
| ✅ | `EventLanes` | `lane` | `src/lib/readouts/EventLanes.tsx` | [`event_lanes.rs`](../crates/totemui/src/readouts/event_lanes.rs) |
| ✅ | `Playhead` | `play` | `src/lib/readouts/Playhead.tsx` | [`playhead.rs`](../crates/totemui/src/readouts/playhead.rs) |
| ✅ | `TimeAxis` | `axis` | `src/lib/readouts/TimeAxis.tsx` | [`time_axis.rs`](../crates/totemui/src/readouts/time_axis.rs) |
| ✅ | `Callout` | `call` | `src/lib/readouts/Callout.tsx` | [`callout.rs`](../crates/totemui/src/readouts/callout.rs) |
| ✅ | `Live` | `live` | `src/lib/readouts/Live.tsx` | [`live.rs`](../crates/totemui/src/readouts/live.rs) |
| ✅ | `WheelSlot` | `wslot` | `src/lib/readouts/WheelSlot.tsx` | [`wheel_slot.rs`](../crates/totemui/src/readouts/wheel_slot.rs) |
| ✅ | `IdeaWheel` | `wheel` | `src/lib/readouts/IdeaWheel.tsx` | [`idea_wheel.rs`](../crates/totemui/src/readouts/idea_wheel.rs) |
| ✅ | `FaceKeys` | `face` | `src/lib/readouts/FaceKeys.tsx` | [`face_keys.rs`](../crates/totemui/src/readouts/face_keys.rs) |
| ✅ | `Scope` | `scope` | `src/lib/readouts/Scope.tsx` | [`scope.rs`](../crates/totemui/src/readouts/scope.rs) |
| ✅ | `Globe` | `globe` | `src/lib/readouts/Globe.tsx` | [`globe.rs`](../crates/totemui/src/readouts/globe.rs) |
| ✅ | `DataTag` | `dtag` | `src/lib/readouts/DataTag.tsx` | [`data_tag.rs`](../crates/totemui/src/readouts/data_tag.rs) |
| ✅ | `Blip` | `blip` | `src/lib/readouts/Blip.tsx` | [`blip.rs`](../crates/totemui/src/readouts/blip.rs) |
| ✅ | `Controls` | `ctrl` | `src/lib/readouts/Controls.tsx` | [`controls.rs`](../crates/totemui/src/readouts/controls.rs) |
| ✅ | `ChatOutput` | `chat` | `src/lib/readouts/ChatOutput.tsx` | [`chat_output.rs`](../crates/totemui/src/readouts/chat_output.rs) |
| ✅ | `Spectrum` | `spec` | `src/lib/readouts/Spectrum.tsx` | [`spectrum.rs`](../crates/totemui/src/readouts/spectrum.rs) |
| ✅ | `Log` | `log` | `src/lib/readouts/Log.tsx` | [`log.rs`](../crates/totemui/src/readouts/log.rs) |
| ✅ | `Table` | `table` | `src/lib/readouts/Table.tsx` | [`table.rs`](../crates/totemui/src/readouts/table.rs) |
| ✅ | `Chart` | `chart` | `src/lib/readouts/Chart.tsx` | [`chart.rs`](../crates/totemui/src/readouts/chart.rs) |
| ✅ | `Waveform` | `wave` | `src/lib/readouts/Waveform.tsx` | [`waveform.rs`](../crates/totemui/src/readouts/waveform.rs) |
| ✅ | `Heatmap` | `heat` | `src/lib/readouts/Heatmap.tsx` | [`heatmap.rs`](../crates/totemui/src/readouts/heatmap.rs) |
| ✅ | `Alert` | `alert` | `src/lib/readouts/Alert.tsx` | [`alert.rs`](../crates/totemui/src/readouts/alert.rs) |
| ✅ | `Dialog` | `dlg` | `src/lib/readouts/Dialog.tsx` | [`dialog.rs`](../crates/totemui/src/readouts/dialog.rs) |

### Helpers

| | Helper | Gallery id | Source | Port |
| --- | --- | --- | --- | --- |
| ✅ | `ParallaxContext`, `ParallaxProvider` | `pctx` | `src/lib/parallax/ParallaxContext.tsx` | [`context.rs`](../crates/totemui/src/parallax/context.rs) |
| ✅ | `Layer` | `layer` | `src/lib/parallax/Layer.tsx` | [`layer.rs`](../crates/totemui/src/parallax/layer.rs) |
| ✅ | `useBindings` | `keys` | `src/lib/bindings.ts` | [`bindings.rs`](../crates/totemui/src/bindings.rs) |
| ✅ | `createClock` | | `src/lib/clock.ts` | [`clock.rs`](../crates/totemui/src/clock.rs) |

### Gallery views

| | View | Source | Port |
| --- | --- | --- | --- |
| ✅ | Home | `src/demo/landing/Landing.tsx`, `src/demo/landing/SpiralPad.tsx` | [`home/`](../crates/gallery/src/views/home) |
| ✅ | Catalog | `src/demo/Catalog.tsx` | [`catalog.rs`](../crates/gallery/src/views/catalog.rs) |
| ✅ | Recipes | `src/demo/Recipes.tsx`, `src/demo/recipes/` | [`recipes/`](../crates/gallery/src/views/recipes) |
| ✅ | Instrument | `src/demo/instrument/` | [`instrument/`](../crates/gallery/src/views/instrument) |
| ✅ | Consoles | `src/demo/landing/consoles/` | [`consoles/`](../crates/gallery/src/views/consoles) |
| ✅ | Parallax | `src/demo/ParallaxTrial.tsx` | [`parallax.rs`](../crates/gallery/src/views/parallax.rs) |
| ✅ | Templates | `src/demo/templates/` | [`templates/`](../crates/gallery/src/views/templates) |

The views differ from the demo in these ways:

- The catalog has no 2× button, and the instrument's board is always the half size that the demo has in a narrow window. Both need `zoom`, as explained above.
- The BOARD button opens a window of its own. `cargo gallery board` shows the board inside the gallery.
- `cargo gallery instrument` and `cargo gallery position` open the recipes at that row, like the demo's `#instrument` and `#position`.
- RESET builds a page anew, so it also scrolls back to where the page opened.
- TILT in the parallax trial keeps the layers level. A desktop window has no sensor to read.
- A hit on the performance pad leaves LAST PRESSURE at a dash, because GPUI does not report pressure with a press.
- The landing page leaves out what documents the package on the web: the article (`Readme.tsx`, `readme.md`), its code samples (`Code.tsx`, `highlight.ts`) and the npm install line. The README of this repository has their place.
- The landing page has no 1× and 2× buttons, for want of `zoom`. The sector cursor and the bearing scope of the consoles, which the demo enlarges with `zoom`, have a larger `.size(…)` instead, so the text on them keeps its size.
- The landing panel always has the layout that the demo has in a wide window. The demo rearranges it below 730 pixels, but it still fits at 720, the narrowest that the gallery's window gets.
- What moves by itself on the landing page and the consoles stops while it is scrolled out of view, and where motion is reduced. The landing panel then starts paused, and still plays when asked to.
- `cargo gallery consoles` shows the consoles on a page of their own. The demo only has them on the landing page.
- The templates have a SOURCE view for the CODE view, with the Rust files instead. `cargo gallery template/launch` opens one template, and `cargo gallery template/launch/source` its source.
- The shortcuts of the monitor and the keys of the synth work while focus is in the template or nowhere, because GPUI sends keys to what has focus. Picking a template with the mouse takes focus off its tab.
- The synth makes its sound in Rust ([`dsp.rs`](../crates/gallery/src/views/templates/synth/dsp.rs)) in place of the Web Audio graph. Its level is within a few percent of what Chromium makes of the same notes. Without an audio device, or without the `sound` feature, it plays in silence.
