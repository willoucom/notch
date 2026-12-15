//! The Clock domain: `specs-v2/domain/clock.md`.

use std::rc::Rc;

use design_system::{Color, typography::CAPTION};
use gpui_kit::{Context, IntoElement, ParentElement, Render, Styled, Task, Window, div};

use crate::system::{LocalTime, System};

pub struct Clock {
    system: Rc<dyn System>,
    time: LocalTime,
    _minutes: Task<()>,
}

impl Clock {
    pub fn new(system: Rc<dyn System>, cx: &mut Context<Self>) -> Self {
        let minutes = cx.spawn({
            let system = system.clone();
            async move |this, cx| {
                loop {
                    cx.update(|cx| system.minute_end(cx)).await;
                    if this.update(cx, Self::refresh).is_err() {
                        return;
                    }
                }
            }
        });
        Self {
            time: system.local_time(),
            system,
            _minutes: minutes,
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let time = self.system.local_time();
        if time != self.time {
            self.time = time;
            cx.notify();
        }
    }
}

impl Render for Clock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let color =
            Color::TextFillColorPrimary.resolve(self.system.theme(cx), &self.system.accent());
        CAPTION
            .apply(div())
            .w_full()
            .text_center()
            .text_color(color)
            .child(format!("{:02}:{:02}", self.time.hour, self.time.minute))
    }
}
