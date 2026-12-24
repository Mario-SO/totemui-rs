# Contributing

You need the latest stable Rust, and on Linux the [libraries GPUI needs](https://gpui.rs/docs/platforms/linux/) and `libasound2-dev`, which the gallery plays sound with.

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --package totemui --no-deps
```

CI runs the same four, and checks that the library builds alone and the gallery without its default features. Read [Architecture](docs/ARCHITECTURE.md) once before the first change.

## Port a component

The React package is the source of truth for behavior, sizes and names. This takes `Stepper` as the example. A new component also needs a line in `signals/mod.rs` or `readouts/mod.rs`, in `specimens/mod.rs` and in `registry.rs`.

1. **Read the original**: `src/lib/signals/Stepper.tsx` and its CSS, its specimen in `src/demo/`, and what `tests/` expects of it.
2. **Read a finished component like it**, and follow its order and wording:

   | For | Read |
   | --- | --- |
   | Something you press | `signals/button.rs`, `signals/switch.rs` |
   | A value you drag | `signals/fader.rs` |
   | A choice among several | `signals/selector.rs` |
   | Text and small parts | `readouts/value.rs` |
   | A plot | `readouts/sparkline.rs`, `readouts/scale.rs` |

3. **Write the component** in `crates/totemui/src/signals/stepper.rs`.
   - Name its types `Stepper`, `StepperOm` and `StepperReading`. Every name is exported from the crate root, so prefix any other public type too. A type from `internal` that becomes public is re-exported from the component's file.
   - Take from `internal/` what is there. If something you need is missing and a second component will want it, add it there.
   - Copy sizes from the CSS as whole pixels, and colors from the theme.
   - Give it a role, a label, its value and its actions. Every action has a key.
   - Document each public item in a sentence. Give the component an example, and a `# Panics` section if it can panic.
4. **Test it.** Arithmetic goes at the end of the file. What happens when it is used goes in `crates/totemui/tests/components/stepper.rs`, with a `mod stepper;` line in `main.rs` beside it. `support.rs` there has `mount`, `Log` and short names for pointer and keyboard input.
5. **Show it.** Write `StepperSpecimen` in `crates/gallery/src/specimens/stepper.rs`, with the same choices and switches as the original's specimen. `chrome.rs` has `Menu` for the optional parts, `choices` for named values, and `shared.rs` holds the values that specimens have in common.
6. **Compare it** with the original at twice its size, with and without its parts:

   ```sh
   cargo shot step step.png
   cargo shot step step.png --om
   ```

   Then use it in the window with `cargo gallery step`. Look at hover, press, keyboard focus and disabled.
7. **Tick it off** in the [checklist](docs/PORTING.md#checklist), and add it to the [changelog](CHANGELOG.md). Note any difference from the original in `docs/PORTING.md`.

A view works the same way: it lives in `crates/gallery/src/views/`, and takes the clock and the common values from `Shared`. The templates in `views/templates/` are there to be copied, so they use nothing of the gallery.

## Style

- Handlers receive references, so that `cx.listener` fits.
- Methods that switch something on take a `bool`, so callers need no `if`.
- Comments say why. The code says what.
- `unwrap` belongs in tests. Elsewhere, handle it or `expect` with the reason it holds.

## Language and library versions

The code targets Rust 1.100 and GPUI 0.3. Before you raise either, read [Rust's release notes](https://doc.rust-lang.org/stable/releases.html) and the [GPUI release notes and migration guide](https://github.com/zed-industries/gpui), then replace what they deprecate in the same change.
