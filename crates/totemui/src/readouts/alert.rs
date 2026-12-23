use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Regions, Shell};
use crate::internal::levels::LogLevel;
use crate::internal::paragraph::Paragraph;
use crate::internal::state::{Handler, key};
use crate::internal::text::Text;
use crate::signals::Button;
use crate::theme::Theme;

/// What an [`Alert`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertReading {
    /// What happened.
    pub title: SharedString,
    /// How serious it is.
    pub level: LogLevel,
}

/// A message that something happened.
///
/// Errors have the role of an alert, which interrupts a screen reader. The other levels have that
/// of a status, which waits its turn.
///
/// ```
/// use totemui::{Alert, Button, LogLevel};
///
/// let alert = Alert::new("crc", "CRC MISMATCH")
///     .level(LogLevel::Error)
///     .message("Packet 12 was dropped.")
///     .action(Button::new("retry", "RETRY"))
///     .on_dismiss(|_, _, _| println!("dismissed"));
/// ```
#[derive(IntoElement)]
pub struct Alert {
    id: ElementId,
    reading: AlertReading,
    message: Option<SharedString>,
    children: Vec<AnyElement>,
    action: Option<AnyElement>,
    on_dismiss: Option<Handler<ClickEvent>>,
    width: f32,
    shell: Shell<AlertReading>,
}

impl Alert {
    /// Say that `title` happened.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            reading: AlertReading {
                title: title.into(),
                level: LogLevel::Info,
            },
            message: None,
            children: Vec::new(),
            action: None,
            on_dismiss: None,
            width: 320.0,
            shell: Shell::default(),
        }
    }

    /// How serious it is.
    pub fn level(mut self, level: LogLevel) -> Self {
        self.reading.level = level;
        self
    }

    /// Say more below the title, in as many lines as it takes. Children follow it.
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Put a button or a link after the message.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    /// Show a button that closes the alert, and run this when it is pressed.
    pub fn on_dismiss(
        mut self,
        on_dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Rc::new(on_dismiss));
        self
    }

    /// The width in pixels. The default is 320. It shrinks to fit its container.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl ParentElement for Alert {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Regions for Alert {
    type Reading = AlertReading;

    fn shell(&mut self) -> &mut Shell<AlertReading> {
        &mut self.shell
    }
}

impl RenderOnce for Alert {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let reading = self.reading;
        let title = reading.title.clone();
        let tone = theme.tone(reading.level.tone());
        let role = match reading.level {
            LogLevel::Error => Role::Alert,
            LogLevel::Info | LogLevel::Good | LogLevel::Warn => Role::Status,
        };
        let dismiss = self.on_dismiss.map(|on_dismiss| {
            Button::new(key(&self.id, "dismiss"), "×")
                .aria_label(format!("Dismiss {title}"))
                .on_click(move |event, window, cx| on_dismiss(event, window, cx))
        });

        let level = div()
            .flex_none()
            .px(px(5.0))
            .pt(px(5.0))
            .pb(px(3.0))
            .bg(tone)
            .text_color(theme.ink)
            .child(Text::new(reading.level.word()));
        let has_content = self.message.is_some() || !self.children.is_empty();
        let message = div()
            .flex_1()
            .min_w_0()
            .px(px(8.0))
            .pt(px(5.0))
            .pb(px(3.0))
            .child(Paragraph::new(title.clone()))
            .when(has_content, |message| {
                message.child(
                    div()
                        .mt(px(2.0))
                        .text_color(theme.muted)
                        .children(self.message.clone().map(Paragraph::new))
                        .children(self.children),
                )
            });
        let core = div()
            .id(self.id)
            .role(role)
            .aria_label(title)
            .when_some(self.message, |core, message| core.aria_value(message))
            .flex()
            .w(px(self.width))
            .max_w_full()
            .border(px(1.0))
            .border_color(tone)
            .bg(theme.ink)
            .child(level)
            .child(message)
            .children(self.action.map(|action| div().flex_none().child(action)))
            .children(dismiss.map(|dismiss| div().flex_none().child(dismiss)));
        self.shell.wrap(&reading, core, window, cx)
    }
}
