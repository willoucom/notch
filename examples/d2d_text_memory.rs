//! Test bench of the memory software Direct2D keeps after drawing text (spec
//! SKL, design "Text rendering memory", D10). No window: a software DC render
//! target bound to a DIB, as `src/render.rs` makes them.
//!
//! ```text
//! cargo run --release --example d2d_text_memory -- [texts] [width] [height] [frames] [same] [flush]
//! ```
//!
//! - `texts`: text layouts drawn in each frame (150, about the GitLab board);
//! - `width`, `height`: the large surface, in pixels (964 × 1392);
//! - `frames`: frames drawn on the large surface, each with new layouts (1);
//! - `same`: `same` draws one text everywhere, anything else a text per row;
//! - `flush`: `Flush` after every this many texts (0: never).
//!
//! It prints the private memory and the working set after each step: the
//! target made, a small surface drawn, the large surface bound and cleared,
//! each frame of text, back to the small surface, then the render target, the
//! Direct2D factory and the DirectWrite factory released.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::core::{BOOL, Result, w};
use windows_numerics::Vector2;

/// `PROCESS_MEMORY_COUNTERS_EX`, declared here: its `windows` feature is not
/// enabled, and the bench needs nothing else from it.
#[repr(C)]
#[derive(Default)]
struct Counters {
    size: u32,
    page_faults: u32,
    peak_working_set: usize,
    working_set: usize,
    quota_peak_paged_pool: usize,
    quota_paged_pool: usize,
    quota_peak_non_paged_pool: usize,
    quota_non_paged_pool: usize,
    pagefile: usize,
    peak_pagefile: usize,
    private: usize,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn K32GetProcessMemoryInfo(process: HANDLE, counters: *mut Counters, size: u32) -> BOOL;
    fn GetCurrentProcess() -> HANDLE;
}

fn print_memory(step: &str) {
    let mut counters = Counters { size: size_of::<Counters>() as u32, ..Default::default() };
    unsafe {
        let _ = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.size);
    }
    let mb = |bytes: usize| bytes as f64 / 1_048_576.0;
    println!("{step:<44} private {:>6.2} MB   working set {:>6.2} MB", mb(counters.private), mb(counters.working_set));
}

fn dib(dc: HDC, width: i32, height: i32) -> Result<HBITMAP> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    unsafe { CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) }
}

/// Binds `target` to `bitmap`, selected in `dc`, and clears it.
fn bind(target: &ID2D1DCRenderTarget, dc: HDC, bitmap: HBITMAP, width: i32, height: i32) -> Result<()> {
    unsafe {
        SelectObject(dc, bitmap.into());
        target.BindDC(dc, &RECT { left: 0, top: 0, right: width, bottom: height })?;
        target.BeginDraw();
        target.Clear(None);
        target.EndDraw(None, None)
    }
}

fn main() -> Result<()> {
    let argument = |index: usize| std::env::args().nth(index);
    let number = |index: usize, default: usize| argument(index).and_then(|value| value.parse().ok()).unwrap_or(default);
    let texts = number(1, 150);
    let (width, height) = (number(2, 964) as i32, number(3, 1392) as i32);
    let frames = number(4, 1);
    let same = argument(5).as_deref() == Some("same");
    let flush = number(6, 0);
    let (small_width, small_height) = (420, 110);

    print_memory("start");
    unsafe {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let target = factory.CreateDCRenderTarget(&properties)?;
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let dc = CreateCompatibleDC(None);
        let previous = SelectObject(dc, HGDIOBJ::default());
        let writer: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
        let format = writer.CreateTextFormat(
            w!("Segoe UI Variable Text"),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            12.0,
            w!("en-us"),
        )?;
        let white = D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
        let brush = target.CreateSolidColorBrush(&white, None)?;
        print_memory("render target made");

        let small = dib(dc, small_width, small_height)?;
        bind(&target, dc, small, small_width, small_height)?;
        print_memory("small surface drawn");

        let large = dib(dc, width, height)?;
        bind(&target, dc, large, width, height)?;
        print_memory(&format!("{width} x {height} surface cleared"));

        for frame in 0..frames {
            target.BeginDraw();
            target.Clear(None);
            for index in 0..texts {
                let n = if same { 0 } else { index + frame * texts };
                let text: Vec<u16> = format!("!{} Merge request {n} with a title too long for its column", 1000 + n).encode_utf16().collect();
                let layout = writer.CreateTextLayout(&text, &format, 300.0, 18.0)?;
                let at = Vector2 { X: (index % 3) as f32 * 312.0, Y: ((index / 3) as f32 * 26.0) % height as f32 };
                target.DrawTextLayout(at, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
                if flush > 0 && (index + 1) % flush == 0 {
                    target.Flush(None, None)?;
                }
            }
            target.EndDraw(None, None)?;
            print_memory(&format!("frame {}: {texts} texts", frame + 1));
        }

        bind(&target, dc, small, small_width, small_height)?;
        let _ = DeleteObject(large.into());
        print_memory("small surface again, large one deleted");

        drop(brush);
        drop(target);
        print_memory("render target released");
        drop(factory);
        print_memory("Direct2D factory released");
        drop(format);
        drop(writer);
        print_memory("DirectWrite factory released");

        SelectObject(dc, previous);
        let _ = DeleteObject(small.into());
        let _ = DeleteDC(dc);
    }
    Ok(())
}
