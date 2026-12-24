//! Every specimen in the catalog, in order.

use gpui::{AnyView, App, AppContext, Entity};

use crate::shared::Shared;
use crate::specimens::{self as specimen, Specimen};

/// The part of the library an entry shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Signals,
    Readouts,
    Helpers,
}

/// How many columns an entry takes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    One,
    Two,
    Full,
}

pub struct Entry {
    /// What `--screenshot` and links call it.
    pub id: &'static str,
    pub name: &'static str,
    pub stream: Stream,
    pub span: Span,
    pub build: fn(Entity<Shared>, &mut App) -> AnyView,
}

impl Entry {
    pub fn code(&self) -> String {
        self.id.to_uppercase()
    }

    pub fn find(id: &str) -> Option<&'static Self> {
        ENTRIES.iter().find(|entry| entry.id == id)
    }

    pub fn of(stream: Stream) -> impl Iterator<Item = &'static Self> {
        ENTRIES.iter().filter(move |entry| entry.stream == stream)
    }
}

const fn entry<S: Specimen>(
    id: &'static str,
    name: &'static str,
    stream: Stream,
    span: Span,
) -> Entry {
    Entry {
        id,
        name,
        stream,
        span,
        build: |shared, cx| cx.new(|cx| S::new(shared, cx)).into(),
    }
}

use Span::{Full, One, Two};
use Stream::{Helpers, Readouts, Signals};

#[rustfmt::skip]
pub static ENTRIES: &[Entry] = &[
    entry::<specimen::ButtonSpecimen>("btn", "Button", Signals, One),
    entry::<specimen::SwitchSpecimen>("switch", "Switch", Signals, One),
    entry::<specimen::FaderSpecimen>("fader", "Fader", Signals, Full),
    entry::<specimen::EncoderSpecimen>("enc", "Encoder", Signals, One),
    entry::<specimen::XYPadSpecimen>("pad", "XYPad", Signals, One),
    entry::<specimen::TextInputSpecimen>("input", "TextInput", Signals, Two),
    entry::<specimen::SelectorSpecimen>("sel", "Selector", Signals, Two),
    entry::<specimen::TriggerPadSpecimen>("trig", "TriggerPad", Signals, One),
    entry::<specimen::StepperSpecimen>("step", "Stepper", Signals, One),
    entry::<specimen::OptionRowSpecimen>("opt", "OptionRow", Signals, One),
    entry::<specimen::ScrubberSpecimen>("scrub", "Scrubber", Signals, One),
    entry::<specimen::RangeSelectorSpecimen>("range", "RangeSelector", Signals, One),
    entry::<specimen::TransportSpecimen>("trans", "Transport", Signals, One),
    entry::<specimen::StepGridSpecimen>("steps", "StepGrid", Signals, Two),
    entry::<specimen::WheelSelectorSpecimen>("wsel", "WheelSelector", Signals, Two),
    entry::<specimen::DropdownSpecimen>("drop", "Dropdown", Signals, One),
    entry::<specimen::TabsSpecimen>("tabs", "Tabs", Signals, Two),
    entry::<specimen::TreeSpecimen>("tree", "Tree", Signals, One),
    entry::<specimen::EnvelopeSpecimen>("env", "Envelope", Signals, One),
    entry::<specimen::CommandMenuSpecimen>("cmd", "CommandMenu", Signals, Two),
    entry::<specimen::PianoSpecimen>("piano", "Piano", Signals, Two),
    entry::<specimen::LabelSpecimen>("label", "Label", Readouts, One),
    entry::<specimen::BindingSpecimen>("bind", "Binding", Readouts, One),
    entry::<specimen::ValueSpecimen>("value", "Value", Readouts, One),
    entry::<specimen::TimeSpecimen>("time", "Time", Readouts, One),
    entry::<specimen::StateLampSpecimen>("lamp", "StateLamp", Readouts, One),
    entry::<specimen::ScaleSpecimen>("scale", "Scale", Readouts, One),
    entry::<specimen::GridSpecimen>("grid", "Grid", Readouts, One),
    entry::<specimen::MeterSpecimen>("meter", "Meter", Readouts, One),
    entry::<specimen::SparklineSpecimen>("spark", "Sparkline", Readouts, One),
    entry::<specimen::MovementTrailSpecimen>("trail", "MovementTrail", Readouts, One),
    entry::<specimen::CounterSpecimen>("count", "Counter", Readouts, One),
    entry::<specimen::DeltaSpecimen>("delta", "Delta", Readouts, One),
    entry::<specimen::PanelSpecimen>("panel", "Panel", Readouts, One),
    entry::<specimen::HeaderSpecimen>("head", "Header", Readouts, Two),
    entry::<specimen::StatusSpecimen>("stat", "Status", Readouts, One),
    entry::<specimen::ChipSpecimen>("chip", "Chip", Readouts, One),
    entry::<specimen::FrequencyTagSpecimen>("ftag", "FrequencyTag", Readouts, One),
    entry::<specimen::MarkerSpecimen>("mark", "Marker", Readouts, One),
    entry::<specimen::EventLanesSpecimen>("lane", "EventLanes", Readouts, One),
    entry::<specimen::PlayheadSpecimen>("play", "Playhead", Readouts, One),
    entry::<specimen::TimeAxisSpecimen>("axis", "TimeAxis", Readouts, One),
    entry::<specimen::CalloutSpecimen>("call", "Callout", Readouts, One),
    entry::<specimen::LiveSpecimen>("live", "Live", Readouts, One),
    entry::<specimen::WheelSlotSpecimen>("wslot", "WheelSlot", Readouts, One),
    entry::<specimen::IdeaWheelSpecimen>("wheel", "IdeaWheel", Readouts, One),
    entry::<specimen::FaceKeysSpecimen>("face", "FaceKeys", Readouts, Two),
    entry::<specimen::ScopeSpecimen>("scope", "Scope", Readouts, One),
    entry::<specimen::GlobeSpecimen>("globe", "Globe", Readouts, Two),
    entry::<specimen::DataTagSpecimen>("dtag", "DataTag", Readouts, One),
    entry::<specimen::BlipSpecimen>("blip", "Blip", Readouts, One),
    entry::<specimen::ControlsSpecimen>("ctrl", "Controls", Readouts, Full),
    entry::<specimen::ChatOutputSpecimen>("chat", "ChatOutput", Readouts, Full),
    entry::<specimen::SpectrumSpecimen>("spec", "Spectrum", Readouts, One),
    entry::<specimen::LogSpecimen>("log", "Log", Readouts, Two),
    entry::<specimen::TableSpecimen>("table", "Table", Readouts, Two),
    entry::<specimen::ChartSpecimen>("chart", "Chart", Readouts, Two),
    entry::<specimen::WaveformSpecimen>("wave", "Waveform", Readouts, Two),
    entry::<specimen::HeatmapSpecimen>("heat", "Heatmap", Readouts, Two),
    entry::<specimen::AlertSpecimen>("alert", "Alert", Readouts, Two),
    entry::<specimen::DialogSpecimen>("dlg", "Dialog", Readouts, One),
    entry::<specimen::ParallaxContextSpecimen>("pctx", "ParallaxContext", Helpers, Two),
    entry::<specimen::LayerSpecimen>("layer", "Layer", Helpers, Two),
    entry::<specimen::ShortcutsSpecimen>("keys", "Bindings", Helpers, Two),
];

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use gpui::{
        Context, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext,
        Window, div,
    };

    use super::*;

    #[test]
    fn lists_every_component_once() {
        assert_eq!(Entry::of(Signals).count(), 21);
        assert_eq!(Entry::of(Readouts).count(), 40);
        assert_eq!(Entry::of(Helpers).count(), 3);
        let ids: HashSet<_> = ENTRIES.iter().map(|entry| entry.id).collect();
        assert_eq!(ids.len(), ENTRIES.len());
    }

    /// GPUI also checks that no two accessible nodes share an id once something is listening.
    #[gpui::test]
    fn every_specimen_draws_bare_and_with_every_part(cx: &mut TestAppContext) {
        cx.update(crate::prepare);
        for entry in ENTRIES {
            for maximal in [false, true] {
                let window = cx.add_window(|_, cx| Frame {
                    specimen: {
                        let shared = cx.new(|cx| Shared {
                            maximal,
                            ..Shared::new(cx)
                        });
                        (entry.build)(shared, cx)
                    },
                });
                let mut cx = VisualTestContext::from_window(window.into(), cx);
                cx.simulate_accessibility_activation();
                cx.run_until_parked();
            }
        }
    }

    struct Frame {
        specimen: AnyView,
    }

    impl Render for Frame {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(self.specimen.clone())
        }
    }
}
