# Changelog

All notable changes to totemui are recorded here. Versions follow [Semantic Versioning](https://semver.org); while the crate is at 0.x, a minor bump may include breaking changes.

## Unreleased

### Added

- Signals: `Button`, `Switch`, `Fader`, `Selector`, `OptionRow`, `Encoder`, `TriggerPad`, `Scrubber`, `RangeSelector`, `TextInput`, `CommandMenu`, `StepGrid`, `XYPad`, `WheelSelector`, `Piano`, `Envelope`, `Stepper`, `Transport`, `Dropdown`, `Tabs` and `Tree`.
- Readouts: `Label`, `Binding`, `Value`, `Time`, `StateLamp`, `Scale`, `Meter`, `Sparkline`, `Delta`, `Marker`, `Live`, `Playhead`, `TimeAxis`, `EventLanes`, `Counter`, `Chip`, `Status`, `Panel`, `FaceKeys`, `Header`, `Controls`, `Grid`, `MovementTrail`, `Blip`, `Scope`, `IdeaWheel`, `WheelSlot`, `DataTag`, `FrequencyTag`, `Callout`, `ChatOutput`, `Log`, `Table`, `Alert`, `Heatmap`, `Waveform`, `Spectrum`, `Dialog` and `Chart`.
- `Globe`: a pixel globe or flat map with blips, great-circle routes, countries to pick and a dial to turn through them. `COUNTRIES` lists the ISO codes it knows, and `LatLon` is a place.
- A map of the edges in the gallery's service monitor.
- Helpers: `Clock`, `ParallaxContext`, `Layer`, `Bindings`, `Theme` and `ThemeScope`.
- `Button::aria_label` and `Button::aria_pressed`.
- `Panel::fill`, `PanelTitleStyle::Bar`, `Chip::min_width`, `Status::min_width`, `EventLanes::label_width` and `TriggerPad::width`.
- `Label::wrap`, `Value::scale` and `TextInput::on_submit`.
- The gallery, a catalog of every component as a native app. It opens on a landing page with an instrument panel and three consoles.
- Four templates in the gallery to copy: a service monitor, a synth with real sound, a coding agent and a launch control.
