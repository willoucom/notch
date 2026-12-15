//! Simulated mailboxes, debug builds only (spec SKL, AC30 to AC34): two
//! mailboxes with the display of spec MBX and a fixed scenario, so that the
//! display can be checked without an account. Not registered: no settings
//! entry, no option, no request.

use windows::Win32::Graphics::Direct2D::ID2D1RenderTarget;
use windows::Win32::System::SystemInformation::GetSystemTime;
use windows::core::Result;

use super::mailbox::{Click, Labels, Mail, Mailbox, Problem};
use super::{Component, Frame, Point, Response, SystemEvent};

/// Number of steps of the scenario.
pub const STEPS: u32 = 5;
/// Rows of the expanded list (spec MBX).
const LISTED: usize = 5;

const LABELS_A: Labels = Labels {
    glyph: 0xE715,
    empty: "No unread mail (Simulated A)",
    sign_in: "Sign in to see Simulated A",
    admin_approval: "Simulated A needs an administrator",
    open: print_click,
};
const LABELS_B: Labels = Labels {
    glyph: 0xE715,
    empty: "No unread mail (Simulated B)",
    sign_in: "Sign in to see Simulated B",
    admin_approval: "Simulated B needs an administrator",
    open: print_click,
};

/// Opens nothing: the console shows which message was clicked (spec SKL, AC32).
fn print_click(link: &str) {
    println!("Simulated click: {link}");
}

pub struct SimulatedMailbox {
    name: &'static str,
    mailbox: Mailbox,
    unread: u32,
    /// Newest first.
    latest: Vec<Mail>,
    /// Number of messages created so far, for their ids.
    created: u32,
}

impl SimulatedMailbox {
    /// "Simulated A" and "Simulated B".
    pub fn pair(scale: f32) -> Result<Vec<Self>> {
        Ok(vec![Self::new("A", LABELS_A, scale)?, Self::new("B", LABELS_B, scale)?])
    }

    fn new(name: &'static str, labels: Labels, scale: f32) -> Result<Self> {
        Ok(Self { name, mailbox: Mailbox::new(labels, scale, true)?, unread: 0, latest: Vec::new(), created: 0 })
    }

    /// `count` messages arrive now.
    fn receive(&mut self, count: u32) -> Response {
        let received = unsafe { GetSystemTime() };
        for _ in 0..count {
            self.created += 1;
            let index = self.created;
            self.latest.insert(
                0,
                Mail {
                    id: format!("{}/{index}", self.name),
                    sender: format!("Sender {index}"),
                    subject: format!("Simulated {} message {index}", self.name),
                    received,
                    link: format!("simulated:{}/{index}", self.name),
                },
            );
        }
        self.latest.truncate(LISTED);
        self.unread += count;
        self.mailbox.update(self.unread, self.latest.clone(), false)
    }

    fn read_all(&mut self) -> Response {
        self.unread = 0;
        self.latest.clear();
        self.mailbox.update(0, Vec::new(), false)
    }
}

/// Plays step `step` (1 to `STEPS`) of the scenario on the pair.
pub fn play(step: u32, pair: &mut [SimulatedMailbox]) -> Response {
    let [a, b] = pair else { return Response::NONE };
    let (response, text) = match step {
        1 => (a.receive(3).merge(b.receive(120)), "A has 3 unread messages, B has 120"),
        2 => (a.receive(1).merge(b.receive(2)), "A gets 1 new message and B gets 2"),
        3 => (a.receive(1), "A gets 1 new message"),
        4 => (a.read_all().merge(b.mailbox.problem(Problem::Unavailable)), "A has no unread message, B's network is cut"),
        5 => (b.mailbox.problem(Problem::NeedsSignIn), "B needs a sign-in"),
        _ => return Response::NONE,
    };
    println!("Simulation step {step}: {text}");
    response
}

impl Component for SimulatedMailbox {
    fn draw(&mut self, target: &ID2D1RenderTarget, frame: &Frame) {
        self.mailbox.draw(target, frame);
    }

    fn release_device_resources(&mut self) {
        self.mailbox.release_device_resources();
    }

    fn row_width(&self) -> f32 {
        self.mailbox.row_width()
    }

    fn body_height(&self) -> f32 {
        self.mailbox.body_height()
    }

    fn on_event(&mut self, event: SystemEvent) -> Response {
        match event {
            SystemEvent::ScaleChanged(scale) => self.mailbox.rescale(scale),
            SystemEvent::Resumed | SystemEvent::TimeChanged => Response::NONE,
        }
    }

    fn on_click(&mut self, point: Point) -> Response {
        match self.mailbox.on_click(point) {
            Click::Open(link) => print_click(&link),
            Click::SignIn(_) => println!("Simulated click: sign in (Simulated {})", self.name),
            Click::None => {}
        }
        Response::NONE
    }

    fn on_hover(&mut self, point: Option<Point>) -> Response {
        self.mailbox.on_hover(point)
    }
}
