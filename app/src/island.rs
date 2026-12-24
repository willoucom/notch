use std::{rc::Rc, time::Duration};

use slint::{ComponentHandle, PlatformError, Timer};
use windows::{
    Win32::{
        Foundation::SYSTEMTIME,
        Globalization::{GetTimeFormatEx, TIME_NOSECONDS},
    },
    core::{HSTRING, PCWSTR},
};

use crate::{IslandWindow, System, options};

/// Starts the application: displays the island, or returns `None` when
/// another instance runs.
pub fn start(system: Rc<dyn System>) -> Result<Option<IslandWindow>, PlatformError> {
    if !system.take_single_instance() {
        return Ok(None);
    }
    let island = IslandWindow::new()?;
    update_clock(&island, system.clone());
    options::start(&island, &*system);

    let weak = island.as_weak();
    let stopping = system.clone();
    island.on_quit(move || {
        let (weak, stopping) = (weak.clone(), stopping.clone());
        // Once the event of the context menu is over: Slint panics when a
        // window is hidden while its context menu calls back.
        Timer::single_shot(Duration::ZERO, move || {
            weak.unwrap().hide().expect("the island can be hidden");
            stopping.stop();
        });
    });

    let weak = island.as_weak();
    let displaying = system.clone();
    island.on_panel_displayed_changed(move |displayed| {
        displaying.set_region(&weak.unwrap(), displayed);
    });

    let weak = island.as_weak();
    let watching = system.clone();
    system.watch_foreground(Box::new(move || {
        if let Some(island) = weak.upgrade() {
            watching.bring_to_front(&island);
        }
    }));

    island.show()?;
    system.place(&island);
    Ok(Some(island))
}

/// Displays the local time, then again at each second: the clock also follows
/// a change of the time, of the time zone or of the short time format.
fn update_clock(island: &IslandWindow, system: Rc<dyn System>) {
    let time = system.local_time();
    island.set_clock(clock(&time, &system.short_time_format()).into());
    let weak = island.as_weak();
    let next_second = Duration::from_millis(1000 - u64::from(time.wMilliseconds));
    Timer::single_shot(next_second, move || {
        if let Some(island) = weak.upgrade() {
            update_clock(&island, system);
        }
    });
}

/// `time` in the short time format `format`, without its seconds.
fn clock(time: &SYSTEMTIME, format: &str) -> String {
    let mut text = [0u16; 128];
    let length = unsafe {
        GetTimeFormatEx(
            // The locale of the user, which names the time markers.
            PCWSTR::null(),
            TIME_NOSECONDS,
            Some(time),
            &HSTRING::from(format),
            Some(&mut text),
        )
    };
    assert!(length > 0, "Windows formats the time with {format:?}");
    String::from_utf16_lossy(&text[..length as usize - 1])
}
