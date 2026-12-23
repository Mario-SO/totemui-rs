//! Values that reach everything drawn inside an element, like a React context.

use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Global, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Window,
};

struct Stack<T>(Rc<RefCell<Vec<T>>>);

impl<T: 'static> Global for Stack<T> {}

/// Reads the innermost value of a type. Only meaningful while an element renders.
pub(crate) struct Scope<T>(PhantomData<T>);

impl<T: Clone + 'static> Scope<T> {
    pub(crate) fn current(cx: &App) -> Option<T> {
        cx.try_global::<Stack<T>>()
            .and_then(|stack| stack.0.borrow().last().cloned())
    }

    fn stack(cx: &mut App) -> Rc<RefCell<Vec<T>>> {
        if !cx.has_global::<Stack<T>>() {
            cx.set_global(Stack::<T>(Rc::default()));
        }
        cx.global::<Stack<T>>().0.clone()
    }
}

/// Supplies a value to its child through every phase of drawing.
pub(crate) struct Scoped<T> {
    value: T,
    child: AnyElement,
}

impl<T: Clone + 'static> Scoped<T> {
    pub(crate) fn new(value: T, child: impl IntoElement) -> Self {
        Self {
            value,
            child: child.into_any_element(),
        }
    }

    fn enter<R>(
        &mut self,
        window: &mut Window,
        cx: &mut App,
        draw: impl FnOnce(&mut AnyElement, &mut Window, &mut App) -> R,
    ) -> R {
        let stack = Scope::stack(cx);
        stack.borrow_mut().push(self.value.clone());
        let result = draw(&mut self.child, window, cx);
        stack.borrow_mut().pop();
        result
    }
}

impl<T: Clone + 'static> Element for Scoped<T> {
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
        (self.enter(window, cx, AnyElement::request_layout), ())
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
        self.enter(window, cx, |child, window, cx| {
            child.prepaint(window, cx);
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
        self.enter(window, cx, AnyElement::paint);
    }
}
