//! Island notifications (spec NTF): the waiting line and the card shown.
//! One card draws every notification, whatever its sender (NTF AC10).

use std::collections::VecDeque;

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;

use super::list::{self, Brushes, Lines, Targets, Text};
use super::{Point, Response};

/// Card height in DIPs.
pub const CARD_HEIGHT: f32 = 44.0;

pub struct Notification {
    pub title: String,
    /// Shown on the right of the title; empty for none.
    pub note: String,
    pub text: String,
    /// What a click on the card does; `None`: nothing (NTF AC6).
    pub click: Option<Box<dyn Fn()>>,
}

/// Who sent a notification, so that its notifications can be dropped.
#[derive(Clone, Copy, PartialEq)]
pub enum Sender {
    /// The component in this slot.
    Component(usize),
    /// Debug builds: the simulation.
    #[cfg(debug_assertions)]
    Simulation,
    /// Notch itself: a new version (spec UPD).
    Updates,
}

/// The notification on screen and its drawing resources, created at its
/// first draw and released with it (NTF AC11).
struct Shown {
    sender: Sender,
    notification: Notification,
    text: Option<Text>,
    brushes: Option<Brushes>,
    card: Option<Lines>,
    layout_width: f32,
    targets: Targets<()>,
}

impl Shown {
    fn draw(&mut self, target: &ID2D1RenderTarget, body: &D2D_RECT_F, scale: f32) {
        let Self { notification, text, brushes, card, layout_width, targets, .. } = self;
        if text.is_none() {
            *text = Text::new(scale).ok();
        }
        if brushes.is_none() {
            *brushes = Brushes::new(target).ok();
        }
        let (Some(text), Some(brushes)) = (text.as_ref(), brushes.as_ref()) else { return };
        let rect = list::row(body, 0, CARD_HEIGHT, scale);
        let width = rect.right - rect.left;
        if card.is_none() || width != *layout_width {
            *layout_width = width;
            *card = text.lines(&notification.title, None, &notification.note, &notification.text, width).ok();
        }
        targets.clear();
        if notification.click.is_some() {
            targets.add(target, rect, (), scale, brushes);
        }
        if let Some(card) = card.as_ref() {
            text.draw_lines(target, card, &rect, brushes);
        }
    }
}

#[derive(Default)]
pub struct Notifications {
    /// In order of arrival (NTF AC5).
    waiting: VecDeque<(Sender, Notification)>,
    shown: Option<Shown>,
}

impl Notifications {
    /// Moves the notifications of a component's response to the waiting line.
    pub fn take(&mut self, sender: Sender, mut response: Response) -> Response {
        for notification in response.notifications.drain(..) {
            self.waiting.push_back((sender, notification));
        }
        response
    }

    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    /// Shows the first waiting notification in place of the current one.
    /// False when none waits.
    pub fn show_next(&mut self) -> bool {
        let Some((sender, notification)) = self.waiting.pop_front() else { return false };
        self.shown = Some(Shown {
            sender,
            notification,
            text: None,
            brushes: None,
            card: None,
            layout_width: 0.0,
            targets: Targets::new(),
        });
        true
    }

    /// Releases the notification shown. Returns true when there was one.
    pub fn end(&mut self) -> bool {
        self.shown.take().is_some()
    }

    /// Drops the notifications of a sender, waiting or shown: a disabled
    /// component (NTF AC7), or update checks turned off (NTF AC12).
    pub fn drop_sender(&mut self, dropped: Sender) {
        self.waiting.retain(|(sender, _)| *sender != dropped);
        if self.shown.as_ref().is_some_and(|shown| shown.sender == dropped) {
            self.shown = None;
        }
    }

    pub fn draw(&mut self, target: &ID2D1RenderTarget, body: &D2D_RECT_F, scale: f32) {
        if let Some(shown) = self.shown.as_mut() {
            shown.draw(target, body, scale);
        }
    }

    pub fn on_click(&self, point: Point) {
        if let Some(shown) = &self.shown
            && shown.targets.hit(point).is_some()
            && let Some(click) = &shown.notification.click
        {
            click();
        }
    }

    /// Returns true when the card's hover changed.
    pub fn on_hover(&mut self, point: Option<Point>) -> bool {
        self.shown.as_mut().is_some_and(|shown| shown.targets.hover(point))
    }

    /// Releases the card's brushes, made again at the next frame (SKL design D10).
    pub fn release_device_resources(&mut self) {
        if let Some(shown) = self.shown.as_mut() {
            shown.brushes = None;
        }
    }

    pub fn rescale(&mut self, scale: f32) {
        if let Some(shown) = self.shown.as_mut()
            && let Some(text) = shown.text.as_mut()
        {
            text.rescale(scale);
            shown.card = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notification(title: &str) -> Notification {
        Notification { title: title.into(), note: String::new(), text: String::new(), click: None }
    }

    fn push(notifications: &mut Notifications, sender: Sender, title: &str) {
        let response = Response { notifications: vec![notification(title)], ..Response::NONE };
        notifications.take(sender, response);
    }

    fn shown_title(notifications: &Notifications) -> Option<&str> {
        notifications.shown.as_ref().map(|shown| shown.notification.title.as_str())
    }

    #[test]
    fn take_empties_the_response() {
        // NTF AC10: every sender's notification goes to the one waiting line.
        let mut notifications = Notifications::default();
        let response = Response { notifications: vec![notification("a")], ..Response::RELAYOUT };
        let response = notifications.take(Sender::Component(0), response);
        assert!(response.notifications.is_empty());
        assert!(response.relayout);
        assert_eq!(notifications.waiting.len(), 1);
    }

    #[test]
    fn shows_in_order_of_arrival() {
        // NTF AC5, AC11: one after the other, then nothing kept.
        let mut notifications = Notifications::default();
        push(&mut notifications, Sender::Component(0), "a");
        push(&mut notifications, Sender::Component(1), "b");
        push(&mut notifications, Sender::Updates, "c");
        for title in ["a", "b", "c"] {
            assert!(notifications.show_next());
            assert_eq!(shown_title(&notifications), Some(title));
        }
        assert!(!notifications.show_next());
        assert_eq!(shown_title(&notifications), Some("c"));
        assert!(notifications.end());
        assert!(!notifications.is_shown());
    }

    #[test]
    fn drop_sender_removes_waiting_ones() {
        // NTF AC7.
        let mut notifications = Notifications::default();
        push(&mut notifications, Sender::Component(0), "a");
        push(&mut notifications, Sender::Component(1), "b");
        push(&mut notifications, Sender::Component(0), "c");
        assert!(notifications.show_next());
        notifications.drop_sender(Sender::Component(1));
        assert_eq!(shown_title(&notifications), Some("a"));
        assert!(notifications.show_next());
        assert_eq!(shown_title(&notifications), Some("c"));
    }

    #[test]
    fn drop_sender_removes_the_shown_one() {
        // NTF AC7.
        let mut notifications = Notifications::default();
        push(&mut notifications, Sender::Component(0), "a");
        push(&mut notifications, Sender::Updates, "b");
        assert!(notifications.show_next());
        notifications.drop_sender(Sender::Component(0));
        assert!(!notifications.is_shown());
        assert!(notifications.show_next());
        assert_eq!(shown_title(&notifications), Some("b"));
    }

    #[test]
    fn update_notifications_are_dropped_waiting_and_shown() {
        // NTF AC12: unchecking "Check for updates" drops them, the others stay.
        let mut notifications = Notifications::default();
        push(&mut notifications, Sender::Updates, "a");
        push(&mut notifications, Sender::Component(0), "b");
        push(&mut notifications, Sender::Updates, "c");
        assert!(notifications.show_next());
        notifications.drop_sender(Sender::Updates);
        assert!(!notifications.is_shown());
        assert!(notifications.show_next());
        assert_eq!(shown_title(&notifications), Some("b"));
        assert!(!notifications.show_next());
    }
}
