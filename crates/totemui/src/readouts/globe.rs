use std::rc::Rc;

use gpui::{
    AccessibleAction, AnyElement, App, CursorStyle, Div, ElementId, Entity, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::clock::Clock;
use crate::countries::{COUNTRIES, Country};
use crate::internal::art::GRIP;
use crate::internal::control::{Control, Ringed, is_plain};
use crate::internal::dial::{Dial, Top};
use crate::internal::frame::{Regions, Shell};
use crate::internal::motion::{Motion, sight};
use crate::internal::part::Part;
use crate::internal::pixels::{Pen, Turn, drawing};
use crate::internal::pointer::{Drag, Phase, drag_sheet};
use crate::internal::position::{PLOT_SIZE, Pixel, trace};
use crate::internal::range::{expect, pixels, require};
use crate::internal::sphere::{
    FLAT_SPAN, Ink, View, country_at, distance, ease, globe_radius, wrap,
};
use crate::internal::state::{Bindable, Handler, key};
use crate::internal::target::{Target, centered};
use crate::internal::text::Text;
use crate::internal::trace::round;
use crate::readouts::{BlipKind, Label, Treatment, Value};
use crate::theme::Theme;
use crate::types::{Face, LatLon, Point, Tone};

pub use crate::internal::sphere::GlobeProjection;

/// One mark on a [`Globe`].
#[derive(Clone, Debug, PartialEq)]
pub struct GlobeBlip {
    /// What the globe reports when this is picked, and what routes call it. Unique within a globe.
    pub id: SharedString,
    /// Where it is.
    pub place: LatLon,
    /// What it stands for.
    pub kind: BlipKind,
    /// Its color, if it is not the one of its kind.
    pub tone: Option<Tone>,
    /// The text on its tag.
    pub tag: Option<SharedString>,
    /// What assistive technology calls it. The tag or the id by default.
    pub label: Option<SharedString>,
}

impl GlobeBlip {
    /// A diamond at `place`, a latitude and a longitude.
    pub fn new(id: impl Into<SharedString>, place: impl Into<LatLon>) -> Self {
        Self {
            id: id.into(),
            place: place.into(),
            kind: BlipKind::Diamond,
            tone: None,
            tag: None,
            label: None,
        }
    }

    /// What it stands for.
    pub fn kind(mut self, kind: BlipKind) -> Self {
        self.kind = kind;
        self
    }

    /// The color.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The text on its tag. [`GlobeOm::tags`] shows the tags.
    pub fn tag(mut self, tag: impl Into<SharedString>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// What assistive technology calls it.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    fn name(&self) -> &SharedString {
        let named = self.label.as_ref().or(self.tag.as_ref());
        named.unwrap_or(&self.id)
    }
}

/// An end of a [`GlobeRoute`]: the id of a blip, or a place.
#[derive(Clone, Debug, PartialEq)]
pub enum GlobeStop {
    /// The blip with this id. A route to one that is not there is not drawn.
    Blip(SharedString),
    /// A place of its own.
    Place(LatLon),
}

impl From<&'static str> for GlobeStop {
    fn from(id: &'static str) -> Self {
        Self::Blip(id.into())
    }
}

impl From<SharedString> for GlobeStop {
    fn from(id: SharedString) -> Self {
        Self::Blip(id)
    }
}

impl From<LatLon> for GlobeStop {
    fn from(place: LatLon) -> Self {
        Self::Place(place)
    }
}

impl From<(f64, f64)> for GlobeStop {
    fn from(place: (f64, f64)) -> Self {
        Self::Place(place.into())
    }
}

/// The shortest way between two places on a [`Globe`].
#[derive(Clone, Debug, PartialEq)]
pub struct GlobeRoute {
    /// Where it starts.
    pub from: GlobeStop,
    /// Where it ends.
    pub to: GlobeStop,
    /// Its color.
    pub tone: Tone,
}

impl GlobeRoute {
    /// A green route between two blips or places.
    pub fn new(from: impl Into<GlobeStop>, to: impl Into<GlobeStop>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            tone: Tone::Green,
        }
    }

    /// The color.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// What a [`Globe`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct GlobeReading {
    /// How it shows the world.
    pub projection: GlobeProjection,
    /// The place in the middle of the plot right now, including while it turns.
    pub center: LatLon,
    /// Every mark.
    pub blips: Rc<[GlobeBlip]>,
    /// The id of the picked mark.
    pub selected: Option<SharedString>,
    /// The lit country.
    pub region: Option<&'static Country>,
}

/// The plot of a [`Globe`], for an overlay to draw on.
#[derive(Clone, Copy, Debug)]
pub struct GlobePlot(View);

impl GlobePlot {
    /// The width of the plot in pixels.
    pub fn width(&self) -> f32 {
        self.0.width as f32
    }

    /// The height of the plot in pixels.
    pub fn height(&self) -> f32 {
        self.0.height as f32
    }

    /// Where a place is drawn, in pixels from the upper left corner of the plot. Nothing for a
    /// place out of sight.
    pub fn project(&self, place: impl Into<LatLon>) -> Option<gpui::Point<Pixels>> {
        let Pixel { x, y } = self.0.project(place.into())?;
        Some(gpui::point(px(x as f32), px(y as f32)))
    }
}

/// The optional parts of a [`Globe`]. It has a grid and a pin unless told otherwise.
pub struct GlobeOm {
    dial: bool,
    tags: bool,
    grid: bool,
    pin: bool,
    axis: bool,
    coordinates: Part<GlobeReading, Div>,
}

impl Default for GlobeOm {
    fn default() -> Self {
        Self {
            dial: false,
            tags: false,
            grid: true,
            pin: true,
            axis: false,
            coordinates: Part::default(),
        }
    }
}

impl GlobeOm {
    /// A grid and a pin.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().grid(false).pin(false)
    }

    /// Put country codes around the rim, to turn through and pick from. A flat map has none.
    pub fn dial(mut self, dial: bool) -> Self {
        self.dial = dial;
        self
    }

    /// Show the tags of the marks that have one.
    pub fn tags(mut self, tags: bool) -> Self {
        self.tags = tags;
        self
    }

    /// Draw dots behind the land, or meridians and parallels on a flat map.
    pub fn grid(mut self, grid: bool) -> Self {
        self.grid = grid;
        self
    }

    /// Mark the lit country. It keeps small ones findable.
    pub fn pin(mut self, pin: bool) -> Self {
        self.pin = pin;
        self
    }

    /// Write longitudes under a flat map.
    pub fn axis(mut self, axis: bool) -> Self {
        self.axis = axis;
        self
    }

    /// Show the position of the lit country, or of the center when there is none.
    /// [`Part::with`] receives the row they are in.
    pub fn coordinates(mut self, coordinates: impl Into<Part<GlobeReading, Div>>) -> Self {
        self.coordinates = coordinates.into();
        self
    }
}

type Overlay = Box<dyn FnOnce(&GlobePlot, &mut Window, &mut App) -> AnyElement>;

/// The world as a globe or a flat map, with marks, routes and a lit country.
///
/// The globe turns to face the country that is lit. It turns by the pointer and the arrow keys
/// with [`Globe::drag`]. A click picks the country under it once there is
/// [`Globe::on_region_change`] or a [dial](GlobeOm::dial). The dial goes from country to country
/// by the arrow keys, Page Up, Page Down, Home, End, and the first letters of a name.
///
/// It moves only while it is in view, and turns at once while the platform asks for reduced motion.
///
/// ```
/// use totemui::{Globe, GlobeBlip, GlobeOm, GlobeRoute, Tone};
///
/// let network = Globe::new("network")
///     .size(320.0)
///     .drag(true)
///     .blips([
///         GlobeBlip::new("mad", (40.4, -3.7)).tag("MAD").label("Madrid"),
///         GlobeBlip::new("gru", (-23.5, -46.6)).tag("GRU").label("São Paulo").tone(Tone::Red),
///     ])
///     .routes([GlobeRoute::new("mad", "gru")])
///     .region(Some("BRA"))
///     .om(GlobeOm::new().dial(true).tags(true).coordinates(true));
/// ```
///
/// # Panics
///
/// If the size, the height, the cell or a coordinate is not finite.
#[derive(IntoElement)]
pub struct Globe {
    id: ElementId,
    label: SharedString,
    projection: GlobeProjection,
    blips: Rc<[GlobeBlip]>,
    routes: Vec<GlobeRoute>,
    selected: Option<SharedString>,
    on_selected_change: Option<Handler<SharedString>>,
    region: Option<SharedString>,
    on_region_change: Option<Handler<SharedString>>,
    regions: Option<Vec<SharedString>>,
    center: Option<LatLon>,
    on_center_change: Option<Handler<LatLon>>,
    drag: bool,
    spin: bool,
    clock: Option<Clock>,
    size: f32,
    height: Option<f32>,
    cell: Option<f32>,
    tone: Face,
    overlay: Option<Overlay>,
    om: GlobeOm,
    shell: Shell<GlobeReading>,
}

impl Globe {
    /// A globe that shows the world and nothing else.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: "World".into(),
            projection: GlobeProjection::Globe,
            blips: Rc::default(),
            routes: Vec::new(),
            selected: None,
            on_selected_change: None,
            region: None,
            on_region_change: None,
            regions: None,
            center: None,
            on_center_change: None,
            drag: false,
            spin: false,
            clock: None,
            size: PLOT_SIZE as f32,
            height: None,
            cell: None,
            tone: Face::Pink,
            overlay: None,
            om: GlobeOm::new(),
            shell: Shell::default(),
        }
    }

    /// What assistive technology calls it. The default is World.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Show the world as a globe or as a flat map.
    pub fn projection(mut self, projection: GlobeProjection) -> Self {
        self.projection = projection;
        self
    }

    /// The marks on it.
    pub fn blips(mut self, blips: impl Into<Rc<[GlobeBlip]>>) -> Self {
        self.blips = blips.into();
        self
    }

    /// The routes between marks or places.
    pub fn routes(mut self, routes: impl IntoIterator<Item = GlobeRoute>) -> Self {
        self.routes = routes.into_iter().collect();
        self
    }

    /// The id of the picked mark.
    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.selected = id.map(|id| id.to_string().into());
        self
    }

    /// Turn every mark into a button, and run this with the id of the one that is pressed.
    pub fn on_selected_change(
        mut self,
        on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selected_change = Some(Rc::new(on_change));
        self
    }

    /// Light a country, by its ISO 3166-1 alpha-3 code. The globe turns to face it.
    pub fn region(mut self, id: Option<&str>) -> Self {
        self.region = id.map(|id| id.to_string().into());
        self
    }

    /// Let people pick a country, and take over which one is lit: run this with the code of each
    /// new one, and pass it back in `region`.
    pub fn on_region_change(
        mut self,
        on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_region_change = Some(Rc::new(on_change));
        self
    }

    /// The countries on offer, by code. All of [`COUNTRIES`] by default.
    pub fn regions<S: Into<SharedString>>(mut self, ids: impl IntoIterator<Item = S>) -> Self {
        self.regions = Some(ids.into_iter().map(Into::into).collect());
        self
    }

    /// The place to face. The lit country by default.
    pub fn center(mut self, center: impl Into<LatLon>) -> Self {
        self.center = Some(center.into());
        self
    }

    /// Run this with the place that the globe is turned to. With a `center`, pass it back there.
    pub fn on_center_change(
        mut self,
        on_change: impl Fn(&LatLon, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_center_change = Some(Rc::new(on_change));
        self
    }

    /// Let people turn it, by dragging or with the arrow keys.
    pub fn drag(mut self, drag: bool) -> Self {
        self.drag = drag;
        self
    }

    /// Turn slowly until a country is lit.
    pub fn spin(mut self, spin: bool) -> Self {
        self.spin = spin;
        self
    }

    /// Turn it by this clock. Without one it runs at 15 frames a second.
    pub fn clock(mut self, clock: &Clock) -> Self {
        self.clock = Some(clock.clone());
        self
    }

    /// The width of the plot in pixels. The default is 128. The globe is square, and the flat map
    /// is wider than it is tall.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Cut the plot off below this many pixels, to show a globe as a horizon.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// The side of a cell of land in pixels, including the gap of 1. The default is 3, or 4 from a
    /// size of 320.
    pub fn cell(mut self, cell: f32) -> Self {
        self.cell = Some(cell);
        self
    }

    /// The color of the lit country. The default is [`Face::Pink`].
    pub fn tone(mut self, tone: Face) -> Self {
        self.tone = tone;
        self
    }

    /// Draw over the world and under the marks. What this returns fills the plot. Place its parts
    /// with [`GlobePlot::project`].
    pub fn overlay<E: IntoElement>(
        mut self,
        draw: impl FnOnce(&GlobePlot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.overlay = Some(Box::new(|plot, window, cx| {
            draw(plot, window, cx).into_any_element()
        }));
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: GlobeOm) -> Self {
        self.om = om;
        self
    }
}

/// What a globe faces when nothing says otherwise.
const HOME: LatLon = LatLon::new(20.0, 0.0);

/// A move of more degrees than this turns. Smaller ones, such as a center driven by a clock, land
/// at once.
const FAR: f64 = 6.0;

/// Degrees in a millisecond, for a turn of sixteen seconds.
const SPIN: f64 = 0.0225;

/// How far the pointer moves before a press becomes a drag.
const SLOP: f64 = 4.0;

/// Face a country from nearer the equator, so that north stays up and the poles stay at the edge.
fn facing(country: &Country) -> LatLon {
    let LatLon { lat, lon } = country.place;
    LatLon {
        lat: lat * 0.6,
        lon,
    }
}

fn limit(lat: f64) -> f64 {
    lat.clamp(-80.0, 80.0)
}

/// A latitude and a longitude in print.
fn coordinates(LatLon { lat, lon }: LatLon) -> [String; 2] {
    let print = |n: f64, positive, negative| {
        // Halves round up, as in the original.
        let tenths = (n.abs() * 10.0).round() / 10.0;
        format!("{tenths:04.1}{}", if n < 0.0 { negative } else { positive })
    };
    [print(lat, 'N', 'S'), print(lon, 'E', 'W')]
}

/// The country whose longitude is nearest, for a dial with nothing chosen.
fn nearest(countries: &[&Country], lon: f64) -> usize {
    let away = |country: &Country| wrap(country.place.lon - lon).abs();
    let places = 0..countries.len();
    let best = places.min_by(|a, b| away(countries[*a]).total_cmp(&away(countries[*b])));
    best.unwrap_or_default()
}

/// Where the globe is on its way to what it faces.
struct Heading {
    target: LatLon,
    view: LatLon,
    turning: bool,
    spinning: bool,
}

impl Heading {
    fn advance(&mut self, ms: f64) {
        if self.turning {
            self.view = ease(self.view, self.target, ms);
            self.turning = self.view != self.target;
        } else if self.spinning {
            self.view.lon = wrap(self.view.lon - ms * SPIN);
        }
    }

    fn face(&mut self, target: LatLon, turns: bool) {
        if self.target != target {
            self.target = target;
            self.turning = turns && distance(self.view, target) > FAR;
            if !self.turning {
                self.view = target;
            }
        }
    }
}

/// A press on the plot, which may become a drag.
#[derive(Clone, Copy)]
struct Press {
    x: f64,
    y: f64,
    from: LatLon,
    moved: bool,
}

/// Everything the listeners need.
#[derive(Clone)]
struct Helm {
    motion: Entity<Motion<Heading>>,
    press: Entity<Option<Press>>,
    /// Where it was turned to. Without a `center`, it stays there.
    held: Bindable<Option<LatLon>>,
    region: Bindable<Option<SharedString>>,
    on_turn: Option<Handler<LatLon>>,
    offered: Rc<[&'static Country]>,
    /// The plot. Its center is as of this render.
    plot: View,
    drags: bool,
    picks: bool,
}

impl Helm {
    fn is_flat(&self) -> bool {
        self.plot.projection == GlobeProjection::Flat
    }

    fn view(&self, cx: &App) -> LatLon {
        self.motion.read(cx).value.view
    }

    fn turn(&self, next: LatLon, window: &mut Window, cx: &mut App) {
        self.held.set(Some(next), window, cx);
        if let Some(on_turn) = &self.on_turn {
            on_turn(&next, window, cx);
        }
    }

    /// Turn by some degrees. A flat map only turns around.
    fn turn_by(&self, from: LatLon, lat: f64, lon: f64, window: &mut Window, cx: &mut App) {
        let next = LatLon {
            lat: if self.is_flat() {
                from.lat
            } else {
                limit(from.lat + lat)
            },
            lon: wrap(from.lon + lon),
        };
        self.turn(next, window, cx);
    }

    fn pick(&self, id: SharedString, window: &mut Window, cx: &mut App) {
        self.region.set(Some(id), window, cx);
    }

    fn set_press(&self, next: Option<Press>, cx: &mut App) {
        self.press.update(cx, |press, cx| {
            *press = next;
            cx.notify();
        });
    }

    fn drag(&self, drag: &Drag, window: &mut Window, cx: &mut App) {
        let (x, y) = (drag.x, drag.y);
        if drag.phase == Phase::Start {
            let from = self.view(cx);
            let moved = false;
            return self.set_press(Some(Press { x, y, from, moved }), cx);
        }
        let Some(start) = *self.press.read(cx) else {
            return;
        };
        match drag.phase {
            Phase::Start => {}
            Phase::Lost => self.set_press(None, cx),
            Phase::Move => {
                let (dx, dy) = (x - start.x, y - start.y);
                if !start.moved {
                    if dx.hypot(dy) < SLOP {
                        return;
                    }
                    let moved = true;
                    self.set_press(Some(Press { moved, ..start }), cx);
                }
                if self.drags {
                    let rate = if self.is_flat() {
                        360.0 / f64::from(self.plot.width)
                    } else {
                        1.0_f64.to_degrees() / f64::from(globe_radius(self.plot.width))
                    };
                    self.turn_by(start.from, dy * rate, -dx * rate, window, cx);
                }
            }
            Phase::End => {
                self.set_press(None, cx);
                if start.moved || !self.picks {
                    return;
                }
                let center = self.view(cx);
                let place = View {
                    center,
                    ..self.plot
                }
                .unproject(Point { x, y });
                let country = place.and_then(|(place, _)| country_at(place));
                if let Some(country) = country
                    && self.offered.contains(&country)
                {
                    self.pick(country.id.into(), window, cx);
                }
            }
        }
    }

    fn press_key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let (lat, lon) = match event.keystroke.key.as_str() {
            "left" => (0.0, -5.0),
            "right" => (0.0, 5.0),
            "up" => (5.0, 0.0),
            "down" => (-5.0, 0.0),
            _ => return,
        };
        if is_plain(event) {
            self.turn_by(self.view(cx), lat, lon, window, cx);
            cx.stop_propagation();
        }
    }

    fn top(&self, cx: &App) -> Top {
        let lit = self.region.get(cx);
        let lit = lit.and_then(|id| self.offered.iter().position(|country| id == country.id));
        Top {
            index: lit.unwrap_or_else(|| nearest(&self.offered, self.view(cx).lon)),
            chosen: lit.is_some(),
        }
    }
}

/// The world and the routes on it.
struct Chart {
    view: View,
    cell: i32,
    grid: bool,
    /// The meridians of a flat map.
    meridians: Vec<(i32, i32)>,
    region: Option<&'static Country>,
    tone: Face,
    routes: Vec<(LatLon, LatLon, Tone)>,
}

impl Chart {
    fn draw(&self, pen: &mut Pen, theme: &Theme) {
        let View { width, height, .. } = self.view;
        if self.view.projection == GlobeProjection::Globe {
            let radius = globe_radius(width);
            let middle = width as f32 / 2.0;
            if self.grid {
                self.draw_sea(pen, middle, radius as f32 - 2.0, theme);
            }
            pen.circle(middle, middle, radius as f32, theme.line);
        } else if self.grid {
            for &(_, x) in &self.meridians {
                for y in (0..height).step_by(4) {
                    pen.rect(x as f32, y as f32, 1.0, 1.0, theme.line);
                }
            }
            for lat in [60.0, 30.0, 0.0, -30.0] {
                let lon = self.view.center.lon;
                if let Some(Pixel { y, .. }) = self.view.project(LatLon { lat, lon }) {
                    pen.dots(0.0, y as f32, width as f32, 4, theme.line);
                }
            }
        }
        let side = (self.cell - 1) as f32;
        let lit = theme.tone(self.tone.into());
        self.view.land(self.cell, self.region, |column, row, ink| {
            let color = match ink {
                Ink::Land => theme.muted,
                Ink::Region => lit,
                Ink::Rim if (column + row) % 2 == 0 => theme.muted,
                Ink::Rim => return,
            };
            let (x, y) = ((column * self.cell) as f32, (row * self.cell) as f32);
            pen.rect(x, y, side, side, color);
        });
        for &(from, to, tone) in &self.routes {
            let color = theme.tone(tone);
            for piece in self.view.route(from, to) {
                trace(&piece, |Pixel { x, y }, step| {
                    if step % 4 < 2 {
                        pen.rect(x as f32, y as f32, 1.0, 1.0, color);
                    }
                });
            }
        }
    }

    /// A dot at every fourth cell of the disk.
    fn draw_sea(&self, pen: &mut Pen, middle: f32, radius: f32, theme: &Theme) {
        let every = (self.cell * 4) as usize;
        for y in (0..self.view.height).step_by(every) {
            for x in (0..self.view.width).step_by(every) {
                let (x, y) = (x as f32, y as f32);
                if (x + 0.5 - middle).hypot(y + 0.5 - middle) <= radius {
                    pen.rect(x, y, 1.0, 1.0, theme.line);
                }
            }
        }
    }
}

/// Mark a place with the four corners of a grip around a dot.
fn draw_pin(pen: &mut Pen, Pixel { x, y }: Pixel, theme: &Theme) {
    pen.art(
        centered(x, 12.0),
        centered(y, 12.0),
        &GRIP,
        Turn::None,
        theme.paper,
    );
    let (x, y) = (x as f32, y as f32);
    pen.rect(x - 2.0, y - 2.0, 5.0, 5.0, theme.ink);
    pen.rect(x - 1.0, y - 1.0, 3.0, 3.0, theme.paper);
}

/// The longitudes under a flat map. One at the very edge would be cut in half.
fn axis(meridians: &[(i32, i32)], width: i32, theme: &Theme) -> Div {
    let labels = meridians
        .iter()
        .filter(|(_, x)| (17..width - 16).contains(x))
        .map(|&(lon, x)| {
            let side = match lon {
                -180 | 0 => "",
                _ if lon < 0 => "W",
                _ => "E",
            };
            let text = format!("{:03}{side}", lon.abs());
            let left = x as f32 - text.len() as f32 * 4.0;
            div().absolute().left(px(left)).child(Text::new(text))
        });
    div()
        .relative()
        .flex_none()
        .w(px(width as f32))
        .h(px(13.0))
        .text_color(theme.muted)
        .children(labels)
}

impl GlobeReading {
    fn describe(&self, label: &str) -> String {
        let kind = match self.projection {
            GlobeProjection::Globe => "globe",
            GlobeProjection::Flat => "map",
        };
        let region = self.region.map(|country| country.label);
        let names = self.blips.iter().map(|blip| blip.name().as_ref());
        let words = [label, kind].into_iter().chain(region).chain(names);
        let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
        words.join(", ")
    }

    fn row(&self) -> Div {
        let pair = |label: &'static str, value: Value| {
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(Label::new(label).tone(Tone::Muted))
                .child(value)
        };
        let accent = |text: String| Value::new(text).treatment(Treatment::Accent);
        let place = self.region.map_or(self.center, |country| country.place);
        let [lat, lon] = coordinates(place);
        let region = self.region.map(|country| country.id);
        div()
            .flex()
            .flex_wrap()
            .max_w_full()
            .gap_x(px(16.0))
            .gap_y(px(4.0))
            .children(region.map(|id| pair("REGION", Value::new(id))))
            .child(pair("LAT", accent(lat)))
            .child(pair("LON", accent(lon)))
    }
}

/// Require every coordinate to be a number.
fn check(center: Option<LatLon>, blips: &[GlobeBlip], routes: &[GlobeRoute]) {
    let ends = routes.iter().flat_map(|route| [&route.from, &route.to]);
    let ends = ends.filter_map(|end| match end {
        GlobeStop::Blip(_) => None,
        GlobeStop::Place(place) => Some(*place),
    });
    let mut places = blips
        .iter()
        .map(|blip| blip.place)
        .chain(ends)
        .chain(center);
    let finite = places.all(|LatLon { lat, lon }| lat.is_finite() && lon.is_finite());
    require("Globe", finite, "Expected finite coordinates");
}

impl Regions for Globe {
    type Reading = GlobeReading;

    fn shell(&mut self) -> &mut Shell<GlobeReading> {
        &mut self.shell
    }
}

impl RenderOnce for Globe {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        check(self.center, &self.blips, &self.routes);
        let theme = Theme::of(cx);
        let Self { id, om, .. } = self;
        let flat = self.projection == GlobeProjection::Flat;
        let width = expect("Globe", pixels(self.size, 64.0)) as i32;
        let full = if flat {
            round(f64::from(width) * FLAT_SPAN / 360.0)
        } else {
            width
        };
        let height = self.height.map_or(full, |height| {
            full.min(expect("Globe", pixels(height, 24.0)) as i32)
        });
        let cell = self.cell.map_or(if width < 320 { 3 } else { 4 }, |cell| {
            expect("Globe", pixels(cell, 2.0)) as i32
        });
        let dial = !flat && om.dial;
        let picks = self.on_region_change.is_some() || dial;

        let on_region = self.on_region_change.map(|on_change| -> Handler<_> {
            Rc::new(move |id: &Option<SharedString>, window, cx| {
                if let Some(id) = id {
                    on_change(id, window, cx);
                }
            })
        });
        let region = Bindable::new(&key(&id, "region"), self.region, on_region, window, cx);
        let region_id = region.get(cx);
        let find = |id: &SharedString| COUNTRIES.iter().find(|country| id == country.id);
        let lit = region_id.as_ref().and_then(find);
        let offered = COUNTRIES.iter().filter(|country| {
            let ids = self.regions.as_ref();
            ids.is_none_or(|ids| ids.iter().any(|id| id == country.id))
        });

        // With a center, the caller hears of a turn through it. Otherwise the globe keeps the
        // place, and only tells.
        let on_center = self.on_center_change;
        let (on_held, on_turn) = if self.center.is_some() {
            let on_held = on_center.map(|on_change| -> Handler<_> {
                Rc::new(move |center: &Option<LatLon>, window, cx| {
                    if let Some(center) = center {
                        on_change(center, window, cx);
                    }
                })
            });
            (on_held, None)
        } else {
            (None, on_center)
        };
        let held = Bindable::new(&key(&id, "center"), self.center, on_held, window, cx);
        let press = window.use_keyed_state(key(&id, "press"), cx, |_, _| None::<Press>);
        let pressed = *press.read(cx);
        let target = held
            .get(cx)
            .or(lit.filter(|_| !flat).map(facing))
            .unwrap_or(HOME);
        let clock = self.clock.as_ref();
        let motion = window.use_keyed_state(key(&id, "motion"), cx, |_, cx| {
            let heading = Heading {
                target,
                view: target,
                turning: false,
                spinning: false,
            };
            Motion::new(heading, Heading::advance, clock, cx)
        });
        let moves = pressed.is_none() && !cx.reduce_motion();
        motion.update(cx, |motion, cx| {
            motion.value.face(target, moves);
            motion.value.spinning = self.spin && lit.is_none() && moves;
            let running = motion.value.turning || motion.value.spinning;
            motion.follow(clock, running, cx);
        });
        let center = motion.read(cx).value.view;

        let reading = GlobeReading {
            projection: self.projection,
            center,
            blips: self.blips,
            selected: self.selected,
            region: lit,
        };
        let view = View {
            projection: self.projection,
            width,
            height,
            center: LatLon {
                lat: if flat { 0.0 } else { center.lat },
                lon: center.lon,
            },
        };
        let helm = Helm {
            motion: motion.clone(),
            press,
            held,
            region,
            on_turn,
            offered: offered.collect(),
            plot: view,
            drags: self.drag,
            picks,
        };
        // A new region takes over from wherever the globe was turned to.
        let seen = window.use_keyed_state(key(&id, "seen"), cx, |_, _| region_id.clone());
        if *seen.read(cx) != region_id {
            seen.update(cx, |seen, _| *seen = region_id);
            if let Some(lit) = lit.filter(|_| !flat) {
                let helm = helm.clone();
                window.defer(cx, move |window, cx| helm.turn(facing(lit), window, cx));
            }
        }

        let spacing = if width < 480 { 60 } else { 30 };
        let meridians: Vec<_> = (-180..180)
            .step_by(spacing)
            .filter(|_| flat)
            .filter_map(|lon| {
                let place = LatLon::new(0.0, f64::from(lon));
                Some((lon, view.project(place)?.x))
            })
            .collect();
        let longitudes = (flat && om.axis).then(|| axis(&meridians, width, &theme));
        let place = |end: &GlobeStop| match end {
            GlobeStop::Blip(id) => {
                let mut blips = reading.blips.iter();
                blips.find(|blip| blip.id == *id).map(|blip| blip.place)
            }
            GlobeStop::Place(place) => Some(*place),
        };
        let routes = self.routes.iter().filter_map(|route| {
            let (from, to) = (place(&route.from)?, place(&route.to)?);
            Some((from, to, route.tone))
        });
        let chart = Chart {
            view,
            cell,
            grid: om.grid,
            meridians,
            region: lit,
            tone: self.tone,
            routes: routes.collect(),
        };
        let (plot_width, plot_height) = (width as f32, height as f32);
        let world = drawing(plot_width, plot_height, {
            let theme = theme.clone();
            move |pen, _| chart.draw(pen, &theme)
        });
        let pin = lit.filter(|_| om.pin);
        let pin = pin.and_then(|country| view.project(country.place));
        let pin = pin.map(|at| {
            let theme = theme.clone();
            drawing(plot_width, plot_height, move |pen, _| {
                draw_pin(pen, at, &theme);
            })
        });

        let surface = (self.drag || picks).then(|| {
            let sheet = drag_sheet(&key(&id, "surface"), true, window, cx, {
                let helm = helm.clone();
                move |drag: &Drag, window: &mut Window, cx: &mut App| helm.drag(drag, window, cx)
            });
            let cursor = match pressed {
                _ if !self.drag => CursorStyle::PointingHand,
                Some(Press { moved: true, .. }) => CursorStyle::ClosedHand,
                _ => CursorStyle::OpenHand,
            };
            let sheets = div()
                .absolute()
                .inset_0()
                .child(sheet)
                .child(div().absolute().inset_0().cursor(cursor));
            if !self.drag {
                return sheets.into_any_element();
            }
            let control = Control::new(&key(&id, "position"), false, window, cx);
            let focused = control.focus_visible(window);
            let turn = |by: f64| {
                let helm = helm.clone();
                move |window: &mut Window, cx: &mut App| {
                    helm.turn_by(helm.view(cx), 0.0, by, window, cx);
                }
            };
            let (more, less) = (turn(5.0), turn(-5.0));
            let helm = helm.clone();
            control
                .attach(sheets.ringed(focused, theme.blue), cx)
                .role(Role::Slider)
                .aria_label(format!("{} position", self.label))
                .aria_value(coordinates(center).join(" "))
                .aria_numeric_value(f64::from(round(center.lon)))
                .aria_min_numeric_value(-180.0)
                .aria_max_numeric_value(180.0)
                .on_key_down(move |event, window, cx| helm.press_key(event, window, cx))
                .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                    more(window, cx);
                })
                .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                    less(window, cx);
                })
                .into_any_element()
        });
        let overlay = self.overlay.map(|draw| draw(&GlobePlot(view), window, cx));
        let mut marks = Vec::new();
        for blip in reading.blips.iter() {
            if let Some(at) = view.project(blip.place) {
                let target = Target {
                    id: &blip.id,
                    kind: blip.kind,
                    tone: blip.tone,
                    tag: blip.tag.as_ref(),
                    label: blip.label.as_ref(),
                    at,
                    plot: (plot_width, plot_height),
                    tagged: om.tags,
                    selected: reading.selected.as_ref() == Some(&blip.id),
                };
                let on_select = self.on_selected_change.clone();
                marks.push(target.render(&id, on_select, window, cx));
            }
        }

        // The dial reaches past the plot by this much.
        let radius = globe_radius(width);
        let past = |far: i32| {
            if dial {
                ((radius + far) as f32 - plot_width / 2.0).max(0.0)
            } else {
                0.0
            }
        };
        let (above, beside) = (past(40), past(45));
        let turner = picks.then(|| {
            let on_pick = {
                let helm = helm.clone();
                Rc::new(
                    move |id: &SharedString, window: &mut Window, cx: &mut App| {
                        helm.pick(id.clone(), window, cx);
                    },
                )
            };
            let dial = Dial {
                label: format!("{} region", self.label),
                countries: helm.offered.clone(),
                top: helm.top(cx),
                radius,
                center: (beside + plot_width / 2.0, above + plot_width / 2.0),
                stage: (plot_width + 2.0 * beside, plot_height + above),
                above,
                show: dial,
                on_pick,
            };
            let helm = helm.clone();
            dial.render(&key(&id, "dial"), move |cx| helm.top(cx), window, cx)
        });

        let interactive = self.on_selected_change.is_some() || self.drag || picks;
        let role = if interactive {
            Role::Group
        } else {
            Role::Image
        };
        let layer = || div().absolute().inset_0();
        let description = reading.describe(&self.label);
        let plot = div()
            .id(id)
            .role(role)
            .aria_label(description)
            .relative()
            .flex_none()
            .w(px(plot_width))
            .h(px(plot_height))
            .overflow_hidden()
            .child(sight(motion))
            .child(world.absolute().inset_0())
            .children(surface)
            .children(pin.map(|pin| pin.absolute().inset_0()))
            .children(overlay.map(|overlay| layer().child(overlay)))
            .children(marks);
        let stage = div()
            .relative()
            .flex_none()
            .pt(px(above))
            .px(px(beside))
            .child(plot)
            .children(turner);
        let row = || reading.row();
        let coordinates = om.coordinates.render(&reading, row, window, cx);
        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .max_w_full()
            .gap(px(6.0))
            .child(stage)
            .children(longitudes)
            .children(coordinates);
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_coordinates_with_their_side() {
        let print = |lat, lon| coordinates(LatLon { lat, lon }).join(" ");
        assert_eq!(print(15.72, 29.4), "15.7N 29.4E");
        assert_eq!(print(-3.0, -103.8), "03.0S 103.8W");
        assert_eq!(print(0.25, 0.0), "00.3N 00.0E");
    }

    #[test]
    fn finds_the_nearest_country_across_the_date_line() {
        let list: Vec<&Country> = COUNTRIES.iter().collect();
        assert_eq!(list[nearest(&list, 179.9)].id, "TUV");
        assert_eq!(list[nearest(&list, -178.3)].id, "WLF");
        assert_eq!(nearest(&[], 0.0), 0);
    }

    #[test]
    fn describes_what_is_on_it() {
        let reading = GlobeReading {
            projection: GlobeProjection::Flat,
            center: HOME,
            blips: [GlobeBlip::new("mad", (40.4, -3.7)).tag("MAD")].into(),
            selected: None,
            region: COUNTRIES.iter().find(|country| country.id == "BRA"),
        };
        assert_eq!(reading.describe("World"), "World, map, Brazil, MAD");
    }
}
