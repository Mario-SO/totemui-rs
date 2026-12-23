//! One specimen for each component, with switches for its optional parts.

use gpui::{Context, Entity, IntoElement, Render, Window};
use totemui::{Label, Tone};

use crate::shared::Shared;

mod alert;
mod binding;
mod blip;
mod button;
mod callout;
mod chart;
mod chat_output;
mod chip;
mod command_menu;
mod controls;
mod counter;
mod data_tag;
mod delta;
mod dialog;
mod dropdown;
mod encoder;
mod envelope;
mod event_lanes;
mod face_keys;
mod fader;
mod frequency_tag;
mod grid;
mod header;
mod heatmap;
mod idea_wheel;
mod label;
mod layer;
mod live;
mod log;
mod marker;
mod meter;
mod movement_trail;
mod option_row;
mod panel;
mod parallax_context;
mod piano;
mod playhead;
mod range_selector;
mod scale;
mod scope;
mod scrubber;
mod selector;
mod shortcuts;
mod sparkline;
mod spectrum;
mod state_lamp;
mod status;
mod step_grid;
mod stepper;
mod switch;
mod table;
mod tabs;
mod text_input;
mod time;
mod time_axis;
mod transport;
mod tree;
mod trigger_pad;
mod value;
mod waveform;
mod wheel_selector;
mod wheel_slot;
mod xy_pad;

pub use alert::AlertSpecimen;
pub use binding::BindingSpecimen;
pub use blip::BlipSpecimen;
pub use button::ButtonSpecimen;
pub use callout::CalloutSpecimen;
pub use chart::ChartSpecimen;
pub use chat_output::ChatOutputSpecimen;
pub use chip::ChipSpecimen;
pub use command_menu::CommandMenuSpecimen;
pub use controls::ControlsSpecimen;
pub use counter::CounterSpecimen;
pub use data_tag::DataTagSpecimen;
pub use delta::DeltaSpecimen;
pub use dialog::DialogSpecimen;
pub use dropdown::DropdownSpecimen;
pub use encoder::EncoderSpecimen;
pub use envelope::EnvelopeSpecimen;
pub use event_lanes::EventLanesSpecimen;
pub use face_keys::FaceKeysSpecimen;
pub use fader::FaderSpecimen;
pub use frequency_tag::FrequencyTagSpecimen;
pub use grid::GridSpecimen;
pub use header::HeaderSpecimen;
pub use heatmap::HeatmapSpecimen;
pub use idea_wheel::IdeaWheelSpecimen;
pub use label::LabelSpecimen;
pub use layer::LayerSpecimen;
pub use live::LiveSpecimen;
pub use log::LogSpecimen;
pub use marker::MarkerSpecimen;
pub use meter::MeterSpecimen;
pub use movement_trail::MovementTrailSpecimen;
pub use option_row::OptionRowSpecimen;
pub use panel::PanelSpecimen;
pub use parallax_context::ParallaxContextSpecimen;
pub use piano::PianoSpecimen;
pub use playhead::PlayheadSpecimen;
pub use range_selector::RangeSelectorSpecimen;
pub use scale::ScaleSpecimen;
pub use scope::ScopeSpecimen;
pub use scrubber::ScrubberSpecimen;
pub use selector::SelectorSpecimen;
pub use shortcuts::ShortcutsSpecimen;
pub use sparkline::SparklineSpecimen;
pub use spectrum::SpectrumSpecimen;
pub use state_lamp::StateLampSpecimen;
pub use status::StatusSpecimen;
pub use step_grid::StepGridSpecimen;
pub use stepper::StepperSpecimen;
pub use switch::SwitchSpecimen;
pub use table::TableSpecimen;
pub use tabs::TabsSpecimen;
pub use text_input::TextInputSpecimen;
pub use time::TimeSpecimen;
pub use time_axis::TimeAxisSpecimen;
pub use transport::TransportSpecimen;
pub use tree::TreeSpecimen;
pub use trigger_pad::TriggerPadSpecimen;
pub use value::ValueSpecimen;
pub use waveform::WaveformSpecimen;
pub use wheel_selector::WheelSelectorSpecimen;
pub use wheel_slot::WheelSlotSpecimen;
pub use xy_pad::XYPadSpecimen;

/// A view in the catalog. Resetting an entry builds a new one.
pub trait Specimen: Render + Sized + 'static {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self;
}

/// Stands in for a specimen whose component is not ported yet.
pub struct Pending;

impl Specimen for Pending {
    fn new(_: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for Pending {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Label::new("NOT PORTED YET").tone(Tone::Muted)
    }
}
