use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Toggled, Window, div, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, Ringed, claim_activation, click_source};
use crate::internal::frame::{Regions, Shell};
use crate::internal::part::Supplied;
use crate::internal::state::{Bindable, Handler};
use crate::internal::text::Text;
use crate::internal::trace::Plot;
use crate::readouts::{
    Binding, Label, LampState, Sparkline, StateLamp, StateLampOm, Treatment, Value,
};
use crate::theme::Theme;
use crate::types::{Edit, Tone};

/// What an [`OptionRow`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionRowReading {
    /// The option.
    pub name: SharedString,
    /// Whether it is picked.
    pub selected: bool,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// A fact about an option: what it is, and its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionMetadata {
    /// What it is.
    pub label: SharedString,
    /// Its value.
    pub value: SharedString,
}

impl<R, L: Into<SharedString>, V: Into<SharedString>> From<(L, V)> for Supplied<R, OptionMetadata> {
    fn from((label, value): (L, V)) -> Self {
        OptionMetadata {
            label: label.into(),
            value: value.into(),
        }
        .into()
    }
}

/// The optional parts of an [`OptionRow`]. All are off by default.
#[derive(Default)]
pub struct OptionRowOm {
    binding: Supplied<OptionRowReading, Binding>,
    metadata: Supplied<OptionRowReading, OptionMetadata>,
    confidence: Supplied<OptionRowReading, Value>,
    preview: Supplied<OptionRowReading, Sparkline>,
}

impl OptionRowOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Name the key that picks it.
    pub fn binding(mut self, binding: impl Into<Supplied<OptionRowReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }

    /// Add a fact below the row, such as `("BPM", "128")`.
    pub fn metadata(
        mut self,
        metadata: impl Into<Supplied<OptionRowReading, OptionMetadata>>,
    ) -> Self {
        self.metadata = metadata.into();
        self
    }

    /// Say how good a match it is, in percent.
    pub fn confidence(mut self, confidence: impl Into<Supplied<OptionRowReading, Value>>) -> Self {
        self.confidence = confidence.into();
        self
    }

    /// Plot what picking it would do.
    pub fn preview(mut self, preview: impl Into<Supplied<OptionRowReading, Sparkline>>) -> Self {
        self.preview = preview.into();
        self
    }
}

/// An option you can pick, as a row in a list.
///
/// ```
/// use totemui::{Binding, OptionRow, OptionRowOm};
///
/// let row = OptionRow::new("grain", "GRANULAR", true)
///     .om(OptionRowOm::new().binding(Binding::key("1")).metadata(("VOICES", "8")));
/// ```
#[derive(IntoElement)]
pub struct OptionRow {
    id: ElementId,
    name: SharedString,
    selected: bool,
    width: f32,
    on_change: Option<Handler<bool>>,
    on_commit: Option<Handler<Edit<bool>>>,
    disabled: bool,
    om: OptionRowOm,
    shell: Shell<OptionRowReading>,
}

impl OptionRow {
    /// A row for `name`, picked when `selected`.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, selected: bool) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            selected,
            width: 165.0,
            on_change: None,
            on_commit: None,
            disabled: false,
            om: OptionRowOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with each new one, and pass it back in `selected`.
    pub fn on_change(mut self, on_change: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this after it is picked or dropped.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<bool>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// The width in pixels. The default is 165.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: OptionRowOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for OptionRow {
    type Reading = OptionRowReading;

    fn shell(&mut self) -> &mut Shell<OptionRowReading> {
        &mut self.shell
    }
}

impl RenderOnce for OptionRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self { id, disabled, .. } = self;
        let control = Control::new(&id, disabled, window, cx);
        let value = Bindable::new(&id, self.selected, self.on_change, window, cx);
        let selected = value.get(cx);
        let reading = OptionRowReading {
            name: self.name,
            selected,
            disabled,
        };
        let om = self.om;

        let (hovered, pressed) = (control.hovered(), control.pressed());
        let focused = control.focus_visible(window) && !pressed;
        let color = if pressed {
            theme.blue
        } else if hovered || selected {
            theme.paper
        } else {
            theme.muted
        };
        let lamp = if selected {
            LampState::Selected
        } else {
            LampState::Off
        };
        let binding = om.binding.render(&reading, |binding| binding, window, cx);
        let row = div()
            .relative()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(8.0))
            .w(px(self.width))
            .h(px(30.0))
            .px(px(8.0))
            .py(px(4.0))
            .when(focused, |row| row.px(px(9.0)).py(px(5.0)))
            .when(hovered || pressed, |row| row.bg(theme.panel))
            // A pressed row moves in behind a bar.
            .when(pressed, |row| {
                let bar = div().absolute().left_0().top_0().bottom_0().w(px(2.0));
                row.pt(px(5.0)).pl(px(10.0)).child(bar.bg(theme.blue))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap(px(8.0))
                    .min_w_0()
                    .overflow_hidden()
                    .pt(px(4.0))
                    .child(StateLamp::new(lamp).om(StateLampOm::none()))
                    .child(
                        Text::new(reading.name.clone())
                            .lowered()
                            .truncate()
                            .color(color),
                    ),
            )
            .children(binding)
            .ringed(focused, theme.blue);
        let row = control
            .attach(row, cx)
            .role(Role::Button)
            .aria_label(reading.name.clone())
            .aria_toggled(if selected {
                Toggled::True
            } else {
                Toggled::False
            })
            .when(!disabled, |row| {
                let on_commit = self.on_commit;
                row.on_key_down(claim_activation)
                    .on_click(move |event, window, cx| {
                        let next = !value.get(cx);
                        value.set(next, window, cx);
                        if let Some(on_commit) = &on_commit {
                            let edit = Edit {
                                value: next,
                                source: click_source(event),
                            };
                            on_commit(&edit, window, cx);
                        }
                    })
            });

        let fact = |fact: OptionMetadata| {
            div()
                .flex()
                .gap(px(6.0))
                .child(Label::new(fact.label).tone(Tone::Muted))
                .child(Label::new(fact.value).tone(Tone::Green))
        };
        let metadata = om.metadata.render(&reading, fact, window, cx);
        let percent = |value: Value| {
            value
                .treatment_or(Treatment::Plain)
                .captioned("CONFIDENCE", Some("%".into()))
        };
        let confidence = om.confidence.render(&reading, percent, window, cx);
        let plot = |plot: Sparkline| plot.plot_or(Plot::Stepped).latest_or(false);
        let preview = om.preview.render(&reading, plot, window, cx);

        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.0))
            .child(row)
            .children(metadata)
            .children(confidence)
            .children(preview);
        self.shell.wrap(&reading, core, window, cx)
    }
}
