use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::control::ring;
use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::text::{TIGHT, Text};
use crate::theme::Theme;

/// How [`Controls`] are arranged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ControlsLayout {
    /// One below the other, each in a box with its name.
    #[default]
    Panel,
    /// On one line, without names.
    Inline,
}

/// What [`Controls`] show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlsReading {
    /// The palette in use.
    pub palette: SharedString,
    /// The rate of what moves on screen.
    pub motion: SharedString,
    /// The variants in use.
    pub variants: SharedString,
    /// The arrangement.
    pub layout: ControlsLayout,
}

/// The settings an instrument is shown with.
///
/// ```
/// use totemui::{Controls, ControlsLayout};
///
/// let settings = Controls::new("GLACIER", "15 FPS", "PX 5").layout(ControlsLayout::Inline);
/// ```
#[derive(IntoElement)]
pub struct Controls {
    reading: ControlsReading,
    motion_control: Option<AnyElement>,
    shell: Shell<ControlsReading>,
}

impl Controls {
    /// Show these settings.
    pub fn new(
        palette: impl Into<SharedString>,
        motion: impl Into<SharedString>,
        variants: impl Into<SharedString>,
    ) -> Self {
        Self {
            reading: ControlsReading {
                palette: palette.into(),
                motion: motion.into(),
                variants: variants.into(),
                layout: ControlsLayout::Panel,
            },
            motion_control: None,
            shell: Shell::default(),
        }
    }

    /// Draw a control that changes the motion, in place of its text.
    pub fn motion_control(mut self, control: impl IntoElement) -> Self {
        self.motion_control = Some(control.into_any_element());
        self
    }

    /// The arrangement.
    pub fn layout(mut self, layout: ControlsLayout) -> Self {
        self.reading.layout = layout;
        self
    }
}

impl Regions for Controls {
    type Reading = ControlsReading;

    fn shell(&mut self) -> &mut Shell<ControlsReading> {
        &mut self.shell
    }
}

impl Readout for Controls {}

impl RenderOnce for Controls {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = self.reading;
        let ControlsReading {
            palette,
            motion,
            variants,
            layout,
        } = reading.clone();
        let announcement = Announcement::text(format!(
            "Palette {palette}, Motion {motion}, Variants {variants}"
        ));
        // A control in a line of text sits a pixel below its top.
        let control = self
            .motion_control
            .map(|control| div().flex().mt(px(1.0)).child(control));
        let tight = |text: SharedString| Text::new(text).tracking(TIGHT);

        let core = match layout {
            ControlsLayout::Inline => {
                let cell = |least: f32, text: Text| {
                    let width = text.boxed(0.0, &theme, window).max(px(least));
                    div().flex_none().w(width).child(text)
                };
                let palette = cell(59.0, tight(palette));
                let variants = cell(35.0, tight(variants));
                let motion = match control {
                    Some(control) => control.flex_none().min_w(px(48.0)),
                    None => cell(48.0, Text::new(motion)),
                };
                div()
                    .flex()
                    .gap(px(4.0))
                    .h(px(15.0))
                    .pt(px(1.0))
                    .child(palette)
                    .child(variants)
                    .child(motion)
            }
            ControlsLayout::Panel => {
                let motion = match control {
                    Some(control) => control.into_any_element(),
                    None => tight(motion).into_any_element(),
                };
                let settings = [
                    ("Palette", tight(palette).into_any_element()),
                    ("Motion", motion),
                    ("Variants", tight(variants).into_any_element()),
                ];
                let boxes = settings
                    .into_iter()
                    .enumerate()
                    .map(|(index, (name, value))| {
                        // The last box sits a pixel closer to the one above it.
                        let last = index == 2;
                        let name = tight(name.into());
                        let caption = div()
                            .absolute()
                            .left(px(5.0))
                            .top(px(if last { -6.0 } else { -7.0 }))
                            .w(name.boxed(4.0, &theme, window))
                            .h(px(13.0))
                            .px(px(2.0))
                            .bg(theme.ink)
                            .line_height(px(15.0))
                            .child(name);
                        div()
                            .relative()
                            .when(index > 0, |setting| {
                                setting.mt(px(if last { 10.0 } else { 11.0 }))
                            })
                            .px(px(5.0))
                            .pt(px(11.0))
                            .pb(px(6.0))
                            // The box goes under its name. GPUI would draw a border over it.
                            .child(ring(theme.line))
                            .child(value)
                            .child(caption)
                    });
                div()
                    .min_w(px(180.0))
                    .mb(px(1.0))
                    .p(px(4.0))
                    .border(px(1.0))
                    .border_color(theme.line)
                    .bg(theme.ink)
                    .child(
                        div()
                            .px(px(2.0))
                            .py(px(1.0))
                            .bg(theme.paper)
                            .text_color(theme.ink)
                            .line_height(px(11.0))
                            .child(tight("CTRL".into())),
                    )
                    .child(div().mt(px(11.0)).children(boxes))
            }
        };
        let core = core.text_color(theme.muted);
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
