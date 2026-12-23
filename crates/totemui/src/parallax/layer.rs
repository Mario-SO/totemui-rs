use gpui::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Size, Window, point, px,
};

use super::{ParallaxHandle, parallax};

/// Shifts its child with the surrounding [`ParallaxContext`](super::ParallaxContext).
///
/// A layer is decoration unless you say otherwise: the pointer passes through it. Do not give its
/// contents ids, or assistive technology will read them. Mark a layer that holds a control as
/// [`interactive`](Layer::interactive). Outside a context a layer draws its child in place.
pub struct Layer {
    depth: f64,
    interactive: bool,
    child: AnyElement,
    source: Option<ParallaxHandle>,
}

impl Layer {
    /// A layer from -1, which moves against the pointer, to 1, which moves with it. Zero is still.
    pub fn new(depth: f64, child: impl IntoElement) -> Self {
        Self {
            depth,
            interactive: false,
            child: child.into_any_element(),
            source: None,
        }
    }

    /// Let the pointer reach what is on the layer.
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }
}

impl Element for Layer {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        self.source = parallax(cx);
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(source) = &self.source else {
            self.child.prepaint(window, cx);
            return;
        };
        let (x, y) = source.offset(self.depth, cx);
        // Hitboxes made under an empty mask never see the pointer. Painting has its own mask.
        let mask = (!self.interactive).then(|| ContentMask {
            bounds: Bounds::new(gpui::Point::default(), Size::default()),
        });
        window.with_element_offset(point(px(x as f32), px(y as f32)), |window| {
            window.with_content_mask(mask, |window| {
                self.child.prepaint(window, cx);
            });
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
