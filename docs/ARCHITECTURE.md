# Architecture

```text
crates/totemui      the library, which depends on gpui and, to find letters and words, unicode-segmentation
  src/lib.rs        exports, and init(cx)
  src/theme.rs      the tokens everything is drawn from
  src/types.rs      types that several components share
  src/countries.rs  the countries a globe knows; generated
  src/clock.rs      the shared clock
  src/bindings.rs   keyboard shortcuts
  src/parallax/     ParallaxContext and Layer
  src/signals/      one file per component that takes input
  src/readouts/     one file per component that shows something
  src/internal/     what components are built from; private
  tests/components/ one file per component, in a test window
crates/gallery      the catalog app
  src/registry.rs   the list of specimens
  src/specimens/    one file per component
  src/views/        the catalog, and compositions of components
```

## A component

A component is a struct with builder methods that implements GPUI's `RenderOnce`. It lives for one frame. Anything it has to remember goes in keyed state under its element id, through the helpers below. So two components in one place need two ids, as everywhere in GPUI.

A component file has the same order throughout: the reading, the `Om` settings, the component and its methods, its drawing, `Regions`, `RenderOnce`, unit tests.

- **The reading** (`FaderReading`) is a plain struct of what the component shows right now. Custom parts and regions receive it.
- **The settings** (`FaderOm`) hold the optional parts. `Part` is for one the component can draw by itself, and so takes `true`. `Supplied` is for one that needs the caller's data.
- **Regions**: the `Shell` field stores them, `Shell::wrap` lays them out around the core, and `Shell::announce` also describes a readout to assistive technology.

A component inside another needs different defaults, such as a muted label. Those are crate-private methods ending in `_or`, for example `Label::tone_or`. They apply only where the caller chose nothing.

## Values and gestures

`internal/state.rs` has `Bindable`, which implements the rule about who owns a value. `internal/gesture.rs` has `Editing`, which adds a gesture to it: whatever moves the value, it commits once at the end, and Escape or becoming disabled puts it back. A control that changes in one step uses `Bindable` alone, one that is dragged uses `Editing`.

Listeners outlive the render that made them. They read the value through the bindable, and never from a captured copy. A timer or a subscription outlives several renders, so it also takes its handler from keyed state, where each render puts the current one.

## Mistakes

Impossible input, such as an empty range, is a bug in the calling code. Internal functions return `Result<_, RangeError>`, and a component unwraps it with `range::expect("Fader", …)`, which panics and names the component. `range::require` does the same for a plain condition. List every such condition under `# Panics`. Input that comes from people goes through types that return errors, such as `Chord`.

## Drawing

All artwork sits on whole logical pixels. `drawing(width, height, |pen, cx| …)` makes an element of a fixed size, and the `Pen` snaps its corner to the device grid once. Use `div`s for boxes and layout, and the pen for everything finer. Colors come from the `Theme`, never from literals. Read it while rendering and pass it on: a deferred layer is painted, and a tooltip rendered, after the `ThemeScope` around it has closed.

A control picks its looks in one place, from `Control::{hovered, pressed, focus_visible}`. This replaces the CSS selectors of the original.

### Text

Departure Mono is 7 pixels wide per glyph at size 11, and the design puts 1 pixel between glyphs. GPUI has no letter spacing, so `Text` places the glyphs of one line itself, and `Paragraph` those of wrapped text. Do not pass a plain string to a `div` in the library: it comes out narrower, and off the grid.

## Internal modules

| Module | Reach for it to |
| --- | --- |
| `art` | Draw a piece of pixel art shared by components |
| `choice` | Move among several choices with the keyboard |
| `control` | Give a control focus, hover, press and disabled states, a focus ring, and keys for activation |
| `dial` | Turn through countries around a globe |
| `editor` | Let people edit a line of text: caret, selection, clipboard, undo and input methods |
| `frame` | Lay out regions, and announce a readout |
| `gesture` | Edit a value by a gesture that commits once. `Travel` handles fine dragging |
| `keycap` | Draw a key |
| `levels` | Classify levels |
| `motion` | Move something by a clock, only while it is in view |
| `number` | Print numbers as the original does, and round off floating point error |
| `paragraph` | Show text over several lines |
| `part` | Declare the optional parts of a component |
| `pixels` | Draw rectangles, outlines, dithers, dots, text and art on whole pixels |
| `pointer` | Follow a drag that may leave the control |
| `position` | Place a point on a pad's axes |
| `range` | Clamp and step a value, and convert it to a place on a travel |
| `scope` | Pass a value to everything inside an element, like a React context |
| `sphere` | Project places on Earth to a globe or a flat map, and back |
| `state` | Bind a value, key state to a component, and notice when focus leaves |
| `target` | Draw a blip with its tag on a plot, as a button if it can be picked |
| `text` | Show one line of text, or shape one to draw with a pen |
| `timeline` | Place times on an axis |
| `trace` | Plot samples |
| `wheel` | Edit a value by scrolling, in steps |
| `world` | The land and borders behind `sphere`; generated |

## Time

Nothing animates by itself. A component that moves takes a `Clock`, which ticks its motion channel at a chosen rate and its readout channel four times a second. It stops when nothing listens, and sleeps while every window is hidden. It wakes at once when one of them shows. GPUI does not announce new windows, so it also looks for one every second. The time asleep does not count. Subscribe from keyed state, and drop the subscription to stop.

## Tests

Arithmetic is tested at the end of the file it is in. `tests/components/` puts components in a test window, uses them, and checks what they report through callbacks and to assistive technology. A test in the gallery's registry draws every specimen, bare and with every part. Looks are compared by eye with `cargo shot`.
