use gpui::{App, IntoElement, RenderOnce, Role, Window};

use crate::internal::frame::{Announcement, LINE_HEIGHT, Readout, Regions, Shell};
use crate::internal::pixels::{Cells, Pen, drawing};
use crate::internal::text::shape_plain;
use crate::theme::Theme;

/// What a [`Playhead`] is drawn on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PlayheadTreatment {
    /// A stretch of timeline, with a checkered trail behind the cursor.
    #[default]
    Checker,
    /// A stretch of timeline, and the cursor alone.
    Solid,
    /// The cursor and its trail, to lay over something else.
    Overlay,
}

/// What a [`Playhead`] shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayheadReading {
    /// What it is drawn on.
    pub treatment: PlayheadTreatment,
}

/// The optional parts of a [`Playhead`]. It is flagged as now unless told otherwise.
#[derive(Clone, Copy, Debug)]
pub struct PlayheadOm {
    now: bool,
}

impl Default for PlayheadOm {
    fn default() -> Self {
        Self { now: true }
    }
}

impl PlayheadOm {
    /// The flag and nothing else.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().now(false)
    }

    /// Fly a flag that says NOW.
    pub fn now(mut self, now: bool) -> Self {
        self.now = now;
        self
    }
}

/// The present, on a timeline.
///
/// ```
/// use totemui::{Playhead, PlayheadOm, PlayheadTreatment};
///
/// let now = Playhead::new();
/// let cursor = Playhead::new()
///     .treatment(PlayheadTreatment::Overlay)
///     .om(PlayheadOm::none());
/// ```
#[derive(IntoElement)]
pub struct Playhead {
    treatment: PlayheadTreatment,
    height: f32,
    flipped: bool,
    om: PlayheadOm,
    shell: Shell<PlayheadReading>,
}

impl Default for Playhead {
    fn default() -> Self {
        Self::new()
    }
}

impl Playhead {
    /// A cursor on a stretch of timeline.
    pub fn new() -> Self {
        Self {
            treatment: PlayheadTreatment::default(),
            height: 80.0,
            flipped: false,
            om: PlayheadOm::new(),
            shell: Shell::default(),
        }
    }

    /// What it is drawn on.
    pub fn treatment(mut self, treatment: PlayheadTreatment) -> Self {
        self.treatment = treatment;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: PlayheadOm) -> Self {
        self.om = om;
        self
    }

    /// Lay it over something `height` pixels tall, with the flag on the left if `flipped`.
    pub(crate) fn over(mut self, height: f32, flipped: bool) -> Self {
        self.treatment = PlayheadTreatment::Overlay;
        self.height = height;
        self.flipped = flipped;
        self
    }

    /// Draw a cursor `height` pixels tall at `x`, and the trail behind it.
    pub(crate) fn cursor(pen: &mut Pen, x: f32, height: f32, trail: bool, theme: &Theme) {
        if trail {
            // The pattern starts with the trail, wherever that is.
            pen.move_by(x - TRAIL, 0.0);
            pen.dither(0.0, 0.0, TRAIL, height, 2.0, Cells::Odd, theme.line);
            pen.move_by(TRAIL - x, 0.0);
        }
        pen.rect(x, 0.0, 1.0, height, theme.paper);
        pen.rect(x - 2.0, 0.0, 5.0, 3.0, theme.paper);
    }
}

/// How far the trail reaches behind the cursor.
pub(crate) const TRAIL: f32 = 24.0;

impl Regions for Playhead {
    type Reading = PlayheadReading;

    fn shell(&mut self) -> &mut Shell<PlayheadReading> {
        &mut self.shell
    }
}

impl Readout for Playhead {}

impl RenderOnce for Playhead {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let treatment = self.treatment;
        let overlay = treatment == PlayheadTreatment::Overlay;
        let (width, height, at) = if overlay {
            (56.0, self.height, TRAIL)
        } else {
            (144.0, 56.0, 79.0)
        };
        let now = self.om.now.then(|| shape_plain("NOW", &theme, window));
        let flag = if self.flipped { at - 32.0 } else { at + 4.0 };

        let core = drawing(width, height, move |pen, _| {
            let trail = treatment != PlayheadTreatment::Solid;
            Self::cursor(pen, at, height, trail, &theme);
            if !overlay {
                pen.rect(0.0, height - 1.0, width, 1.0, theme.line);
            }
            if let Some(now) = now {
                pen.rect(flag, 2.0, 28.0, LINE_HEIGHT, theme.green);
                pen.text(&now, flag + 2.0, 2.0, theme.ink);
            }
        });
        let reading = PlayheadReading { treatment };
        let announcement = Announcement::new(Role::Image, "Playhead");
        self.shell
            .announce(&reading, announcement, core, window, cx)
    }
}
