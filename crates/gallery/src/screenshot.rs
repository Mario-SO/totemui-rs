//! Draw a view or one specimen to a file, without a window.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyView, AppContext, Bounds, Context, HeadlessAppContext, IntoElement, IsZero, ParentElement,
    Pixels, Render, Styled, Window, canvas, div, px, size,
};
use totemui::Theme;

use crate::app::{Gallery, Route};
use crate::registry::{Entry, Span};
use crate::shared::Shared;
use crate::views::block;

const SCALE: f32 = 2.0;

struct Options {
    name: String,
    path: String,
    maximal: bool,
    width: Option<f32>,
    height: Option<f32>,
}

impl Options {
    fn parse(arguments: &[String]) -> Result<Self, String> {
        let mut names = Vec::new();
        let (mut maximal, mut width, mut height) = (false, None, None);
        let mut arguments = arguments.iter();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--om" => maximal = true,
                "--width" | "--height" => {
                    let pixels = arguments.next().and_then(|pixels| pixels.parse().ok());
                    let pixels = pixels.ok_or(format!("{argument} needs a number of pixels"))?;
                    let side = if argument == "--width" {
                        &mut width
                    } else {
                        &mut height
                    };
                    *side = Some(pixels);
                }
                _ => names.push(argument.clone()),
            }
        }
        let [name, path] = names
            .try_into()
            .map_err(|_| "--screenshot needs a name and a file to write")?;
        Ok(Self {
            name,
            path,
            maximal,
            width,
            height,
        })
    }
}

/// One specimen on its own. It measures itself, so that the picture can be cut to size.
struct Stage {
    entry: &'static Entry,
    specimen: AnyView,
    width: Pixels,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let bounds = self.bounds.clone();
        let measure = canvas(move |area, _, _| bounds.set(area), |_, (), _, _| ());
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .bg(theme.ink)
            .text_color(theme.paper)
            .font_family(theme.font.clone())
            .text_size(px(11.0))
            .line_height(px(13.0))
            .child(
                block(self.entry, self.specimen.clone())
                    .flex_none()
                    .w(self.width)
                    .child(measure.absolute().inset_0()),
            )
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let options = Options::parse(arguments)?;
    let path = options.path.clone();
    capture(options)
        .map_err(|error| format!("Could not draw {path}: {error}"))?
        .save(&path)
        .map_err(|error| format!("Could not write {path}: {error}"))
}

fn capture(options: Options) -> Result<image::RgbaImage, Box<dyn std::error::Error>> {
    let text = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.update(crate::prepare);

    let bounds = Rc::new(Cell::new(Bounds::default()));
    let window = if let Some(entry) = Entry::find(&options.name) {
        let width = px(options.width.unwrap_or(match entry.span {
            Span::One => 220.0,
            Span::Two => 440.0,
            Span::Full => 880.0,
        }));
        let measured = bounds.clone();
        cx.open_window(size(width, px(1600.0)), move |_, cx| {
            let shared = cx.new(|cx| Shared {
                maximal: options.maximal,
                ..Shared::new(cx)
            });
            cx.new(|cx| Stage {
                entry,
                specimen: (entry.build)(shared, cx),
                width,
                bounds: measured,
            })
        })?
        .into()
    } else {
        let route = Route::parse(&options.name).ok_or("there is no such view or specimen")?;
        let width = options.width.unwrap_or(1144.0);
        let height = options.height.unwrap_or(900.0);
        cx.open_window(size(px(width), px(height)), move |window, cx| {
            cx.new(|cx| Gallery::new(route, window, cx))
        })?
        .into()
    };
    cx.simulate_window_scale_factor_change(window, SCALE);
    cx.run_until_parked();
    let mut picture = cx.capture_screenshot(window)?;

    let area = bounds.get().size;
    if !area.is_zero() {
        let pixels = |length: Pixels| (f32::from(length) * SCALE).ceil() as u32;
        let (width, height) = (pixels(area.width), pixels(area.height));
        picture = image::imageops::crop(&mut picture, 0, 0, width, height).to_image();
    }
    Ok(picture)
}
