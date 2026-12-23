use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Toggled,
    Window, div, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, claim_activation, click_source, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::part::{Part, PartKind, Supplied};
use crate::internal::state::{Bindable, Handler, key};
use crate::internal::text::Text;
use crate::readouts::{Binding, Label, Sparkline, Treatment, Value};
use crate::theme::Theme;
use crate::types::{Edit, EditSource, Tone};

/// One option of a [`Selector`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectorOption {
    /// What the selector's value is when this is picked. Unique within a selector.
    pub id: SharedString,
    /// The text on the option.
    pub label: SharedString,
    /// A short code in front of the label.
    pub code: Option<SharedString>,
    /// What it does.
    pub description: Option<SharedString>,
    /// Whether it cannot be picked.
    pub disabled: bool,
}

impl SelectorOption {
    /// An option that says `label`.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            code: None,
            description: None,
            disabled: false,
        }
    }

    /// Put a short code in front of the label.
    pub fn code(mut self, code: impl Into<SharedString>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// Say what the option does.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Keep it from being picked.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// What a [`Selector`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectorReading {
    /// What it selects.
    pub label: SharedString,
    /// The id of the picked option.
    pub value: SharedString,
    /// The picked option, unless the value fits none.
    pub selected: Option<SelectorOption>,
    /// Every option.
    pub options: Rc<[SelectorOption]>,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`Selector`]. All are off by default.
#[derive(Default)]
pub struct SelectorOm {
    label: Part<SelectorReading, Label>,
    bindings: Supplied<SelectorReading, Vec<Binding>>,
    description: Part<SelectorReading, Label>,
    mode: Supplied<SelectorReading, Label>,
    preview: Supplied<SelectorReading, Value>,
    trend: Supplied<SelectorReading, Sparkline>,
    previous: Supplied<SelectorReading, Label>,
}

impl SelectorOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the label above the options.
    pub fn label(mut self, label: impl Into<Part<SelectorReading, Label>>) -> Self {
        self.label = label.into();
        self
    }

    /// Name the keys that pick each option.
    pub fn bindings(
        mut self,
        bindings: impl Into<Supplied<SelectorReading, Vec<Binding>>>,
    ) -> Self {
        self.bindings = bindings.into();
        self
    }

    /// Describe the picked option. `true` shows the option's own description.
    pub fn description(mut self, description: impl Into<Part<SelectorReading, Label>>) -> Self {
        self.description = description.into();
        self
    }

    /// Say which mode the choice belongs to.
    pub fn mode(mut self, mode: impl Into<Supplied<SelectorReading, Label>>) -> Self {
        self.mode = mode.into();
        self
    }

    /// Show the value a choice leads to.
    pub fn preview(mut self, preview: impl Into<Supplied<SelectorReading, Value>>) -> Self {
        self.preview = preview.into();
        self
    }

    /// Plot the history of what is being selected.
    pub fn trend(mut self, trend: impl Into<Supplied<SelectorReading, Sparkline>>) -> Self {
        self.trend = trend.into();
        self
    }

    /// Name the choice before this one.
    pub fn previous(mut self, previous: impl Into<Supplied<SelectorReading, Label>>) -> Self {
        self.previous = previous.into();
        self
    }
}

type Face = Rc<dyn Fn(&SelectorOption, bool, &mut Window, &mut App) -> AnyElement>;

/// One choice out of a few that are all in view.
///
/// The arrow keys, Home and End move the choice, and skip disabled options.
///
/// ```
/// use totemui::{Selector, SelectorOption, SelectorOm};
///
/// let wave = Selector::new("wave", "WAVE", "saw", [
///     SelectorOption::new("sine", "SINE"),
///     SelectorOption::new("saw", "SAW").description("Bright, with every harmonic"),
/// ])
/// .om(SelectorOm::new().label(true).description(true));
/// ```
#[derive(IntoElement)]
pub struct Selector {
    id: ElementId,
    label: SharedString,
    value: SharedString,
    options: Rc<[SelectorOption]>,
    columns: Option<u16>,
    wrap: bool,
    face: Option<Face>,
    on_change: Option<Handler<SharedString>>,
    on_commit: Option<Handler<Edit<SharedString>>>,
    disabled: bool,
    om: SelectorOm,
    shell: Shell<SelectorReading>,
}

impl Selector {
    /// A selector for `label`, on the option whose id is `value`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        options: impl Into<Rc<[SelectorOption]>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            options: options.into(),
            columns: None,
            wrap: false,
            face: None,
            on_change: None,
            on_commit: None,
            disabled: false,
            om: SelectorOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with each new one, and pass it back in `value`.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Run this after another option is picked.
    pub fn on_commit(
        mut self,
        on_commit: impl Fn(&Edit<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_commit = Some(Rc::new(on_commit));
        self
    }

    /// Options per row. Without it they all share one.
    pub fn columns(mut self, columns: u16) -> Self {
        self.columns = Some(columns);
        self
    }

    /// Let the options flow over as many rows as the space needs, in place of equal columns.
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// Draw the inside of each option yourself, knowing whether it is picked.
    pub fn option<E: IntoElement>(
        mut self,
        draw: impl Fn(&SelectorOption, bool, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.face = Some(Rc::new(move |option, checked, window, cx| {
            draw(option, checked, window, cx).into_any_element()
        }));
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: SelectorOm) -> Self {
        self.om = om;
        self
    }
}

/// The hover group around the options.
const GROUP: &str = "totemui-selector";

/// Picks options and reports them.
#[derive(Clone)]
struct Choice {
    value: Bindable<SharedString>,
    on_commit: Option<Handler<Edit<SharedString>>>,
}

impl Choice {
    fn pick(&self, id: &SharedString, source: EditSource, window: &mut Window, cx: &mut App) {
        if *id == self.value.get(cx) {
            return;
        }
        self.value.set(id.clone(), window, cx);
        if let Some(on_commit) = &self.on_commit {
            let value = id.clone();
            on_commit(&Edit { value, source }, window, cx);
        }
    }
}

/// Where a key moves the choice, as an index among `count` options.
fn destination(key: &str, index: usize, count: usize) -> Option<usize> {
    Some(match key {
        "home" => 0,
        "end" => count - 1,
        "left" | "up" => (index + count - 1) % count,
        "right" | "down" => (index + 1) % count,
        _ => return None,
    })
}

impl Regions for Selector {
    type Reading = SelectorReading;

    fn shell(&mut self) -> &mut Shell<SelectorReading> {
        &mut self.shell
    }
}

impl Selector {
    fn render_option(
        &self,
        option: &SelectorOption,
        checked: bool,
        control: &Control,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = Theme::of(cx);
        let pressed = control.pressed();
        let focused = control.focus_visible(window) && !pressed;
        // The face is a filled box inside the border, two pixels in.
        let (outer, edge) = match (pressed, focused, checked) {
            (true, _, _) => (theme.blue, theme.blue),
            (_, true, _) => (theme.ink, theme.blue),
            (_, _, true) => (theme.blue, theme.blue),
            _ => (theme.ink, theme.line),
        };
        let (fill, text) = match (pressed, checked) {
            (true, _) => (Some(theme.ink), theme.blue),
            (_, true) => (Some(theme.blue), theme.ink),
            _ => (None, theme.paper),
        };
        let (code_fill, code_text) = match (pressed, checked) {
            (true, _) => (Some(theme.blue), theme.ink),
            (_, true) => (Some(theme.ink), theme.blue),
            _ => (None, theme.muted),
        };

        let face = div()
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .p(px(4.0))
            .text_color(text)
            .when_some(fill, |face, fill| face.bg(fill));
        let face = if let Some(draw) = &self.face {
            face.child(draw(option, checked, window, cx))
        } else {
            face.when_some(option.code.clone(), |face, code| {
                let code = div()
                    .flex_none()
                    .px(px(4.0))
                    .pt(px(3.0))
                    .pb(px(1.0))
                    .when_some(code_fill, |code, fill| code.bg(fill))
                    .child(Text::new(code).color(code_text));
                face.min_w(px(74.0)).p(px(6.0)).child(code)
            })
            .child(Text::new(option.label.clone()).lowered())
        };
        let button = div()
            .flex()
            .p(px(2.0))
            .border(px(1.0))
            .border_color(edge)
            .bg(outer)
            .when(
                checked && !pressed && !focused && !self.disabled,
                |button| button.group_hover(GROUP, |style| style.border_color(theme.paper)),
            )
            .child(face);
        control
            .attach(button, cx)
            .role(Role::RadioButton)
            .aria_label(option.label.clone())
            .when_some(option.description.clone(), |button, description| {
                button.aria_description(description)
            })
            .aria_toggled(if checked {
                Toggled::True
            } else {
                Toggled::False
            })
    }
}

impl RenderOnce for Selector {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled;
        let options = self.options.clone();
        let value = Bindable::new(
            &self.id,
            self.value.clone(),
            self.on_change.take(),
            window,
            cx,
        );
        let current = value.get(cx);
        let choice = Choice {
            value,
            on_commit: self.on_commit.take(),
        };

        let enabled = |option: &SelectorOption| !disabled && !option.disabled;
        let selected = options.iter().find(|option| option.id == current).cloned();
        // Tab stops once: at the choice, or at the first option if the choice cannot take it.
        let entry = selected
            .iter()
            .chain(options.iter())
            .find(|option| enabled(option))
            .map(|option| option.id.clone());
        let controls: Vec<Control> = options
            .iter()
            .map(|option| {
                let id = (key(&self.id, "option"), option.id.clone()).into();
                let control = Control::new(&id, !enabled(option), window, cx);
                control.tab_stop(entry.as_ref() == Some(&option.id), cx);
                control
            })
            .collect();
        let stops: Rc<[(SharedString, FocusHandle)]> = options
            .iter()
            .zip(&controls)
            .filter(|(option, _)| enabled(option))
            .map(|(option, control)| (option.id.clone(), control.focus_handle(cx)))
            .collect();

        let mut buttons = Vec::new();
        for (option, control) in options.iter().zip(&controls) {
            let checked = option.id == current;
            let button = self.render_option(option, checked, control, window, cx);
            buttons.push(button.when(enabled(option), |button| {
                let (id, choice) = (option.id.clone(), choice.clone());
                button
                    .on_key_down(claim_activation)
                    .on_click(move |event, window, cx| {
                        choice.pick(&id, click_source(event), window, cx);
                    })
            }));
        }
        let navigate = move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            let index = stops.iter().position(|(_, focus)| focus.is_focused(window));
            if let Some(index) = index
                && is_plain(event)
                && let Some(next) = destination(&event.keystroke.key, index, stops.len())
            {
                cx.stop_propagation();
                let (id, focus) = &stops[next];
                window.focus(focus, cx);
                choice.pick(id, EditSource::Keyboard, window, cx);
            }
        };
        let columns = self.columns.unwrap_or(options.len() as u16).max(1);
        let group = div()
            .id(self.id.clone())
            .group(GROUP)
            .role(Role::RadioGroup)
            .aria_label(self.label.clone())
            .map(|group| {
                if self.wrap {
                    group.flex().flex_wrap().max_w_full()
                } else {
                    group.grid().grid_cols_max_content(columns)
                }
            })
            .gap(px(4.0))
            .on_key_down(navigate)
            .children(buttons);

        let reading = SelectorReading {
            label: self.label,
            value: current,
            selected,
            options,
            disabled,
        };
        let om = self.om;
        let muted = |label: Label| label.tone_or(Tone::Muted);
        let text = reading.label.clone();
        let label = om
            .label
            .render_with(&reading, || Label::new(text), muted, window, cx);
        let row = || div().flex().gap(px(6.0));
        let keys = |bindings: Vec<Binding>| row().children(bindings);
        let bindings = om.bindings.render(&reading, keys, window, cx);
        let words = reading
            .selected
            .as_ref()
            .and_then(|option| option.description.clone());
        // An option without a description of its own has nothing to say.
        let description = match om.description {
            Part(PartKind::On) if words.is_none() => Part::default(),
            description => description,
        };
        let words = || Label::new(words.unwrap_or_default());
        let description = description.render_with(&reading, words, muted, window, cx);
        let mode = |mode: Label| {
            row()
                .child(Label::new("MODE").tone(Tone::Muted))
                .child(mode.tone_or(Tone::Green))
        };
        let mode = om.mode.render(&reading, mode, window, cx);
        let plain = |value: Value| value.treatment_or(Treatment::Plain);
        let preview = om.preview.render(&reading, plain, window, cx);
        let plot = |plot: Sparkline| plot.latest_or(false);
        let trend = om.trend.render(&reading, plot, window, cx);
        let previous = |previous: Label| {
            row()
                .child(Label::new("PREV").tone(Tone::Muted))
                .child(previous.tone_or(Tone::Pink))
        };
        let previous = om.previous.render(&reading, previous, window, cx);

        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .min_w_0()
            .gap(Theme::of(cx).gap)
            .children(label)
            .child(group)
            .children(bindings)
            .children(description)
            .children(mode)
            .children(preview)
            .children(trend)
            .children(previous);
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_wrap_around() {
        assert_eq!(destination("right", 2, 3), Some(0));
        assert_eq!(destination("up", 0, 3), Some(2));
        assert_eq!(destination("home", 2, 3), Some(0));
        assert_eq!(destination("end", 0, 3), Some(2));
        assert_eq!(destination("a", 0, 3), None);
    }
}
