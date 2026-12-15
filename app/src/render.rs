//! Software Direct2D rendering into a 32-bit DIB, then `UpdateLayeredWindow`.
//!
//! Frugality choice: the surfaces are tiny, so software rendering avoids
//! waking the GPU and reading its memory back on every frame. Nothing is
//! drawn outside of a shape change or a component update.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

pub struct Renderer {
    _factory: ID2D1Factory,
    target: ID2D1DCRenderTarget,
    dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
    bits: *mut u8,
    size: SIZE,
}

impl Renderer {
    pub fn new() -> Result<Self> {
        unsafe {
            let (factory, target) = create()?;
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err(E_FAIL.into());
            }

            Ok(Self {
                _factory: factory,
                target,
                dc,
                bitmap: HBITMAP::default(),
                old_bitmap: HGDIOBJ::default(),
                bits: std::ptr::null_mut(),
                size: SIZE::default(),
            })
        }
    }

    /// Releases the Direct2D factory and its render target, then creates them
    /// again, bound to the current DIB (spec SKL, design D10): software
    /// Direct2D gives back the memory kept for the text it drew only with its
    /// factory. Brushes made from the previous target must be released first:
    /// each one holds the previous factory.
    pub fn reset(&mut self) -> Result<()> {
        let (factory, target) = create()?;
        // Bound before it replaces the previous target: on failure, the
        // previous factory and target stay in use.
        if !self.bitmap.is_invalid() {
            let rect = RECT { left: 0, top: 0, right: self.size.cx, bottom: self.size.cy };
            unsafe { target.BindDC(self.dc, &rect)? };
        }
        self.target = target;
        self._factory = factory;
        Ok(())
    }

    /// The render target, to create device resources (brushes) bound to it.
    pub fn target(&self) -> &ID2D1RenderTarget {
        &self.target
    }

    /// (Re)creates the DIB when the surface size changes.
    pub fn resize(&mut self, size: SIZE) -> Result<()> {
        if size.cx == self.size.cx && size.cy == self.size.cy {
            return Ok(());
        }
        unsafe {
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size.cx,
                    biHeight: -size.cy, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(self.dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let previous = SelectObject(self.dc, bitmap.into());
            if self.bitmap.is_invalid() {
                self.old_bitmap = previous;
            } else {
                let _ = DeleteObject(self.bitmap.into());
            }
            self.bitmap = bitmap;
            self.bits = bits.cast();
            self.size = size;

            let rect = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
            self.target.BindDC(self.dc, &rect)?;
        }
        Ok(())
    }

    /// Clears the surface to transparent and runs `content` between
    /// `BeginDraw` and `EndDraw`.
    pub fn draw(&self, content: impl FnOnce(&ID2D1RenderTarget)) -> Result<()> {
        unsafe {
            self.target.BeginDraw();
            self.target.Clear(Some(&D2D1_COLOR_F::default()));
            content(&self.target);
            self.target.EndDraw(None, None)
        }
    }

    /// Premultiplied BGRA pixels of the surface, top-down.
    pub fn pixels(&self) -> &[u8] {
        if self.bits.is_null() {
            return &[];
        }
        let len = (self.size.cx * self.size.cy * 4) as usize;
        // SAFETY: the DIB holds `len` bytes and lives as long as `self.bitmap`.
        unsafe { std::slice::from_raw_parts(self.bits, len) }
    }

    /// Pushes the surface to the layered window at `origin`.
    /// Transparent pixels let the mouse through.
    pub fn present(&self, hwnd: HWND, origin: POINT) -> Result<()> {
        unsafe {
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let src = POINT::default();
            UpdateLayeredWindow(
                hwnd,
                None,
                Some(&origin),
                Some(&self.size),
                Some(self.dc),
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }
}

/// A Direct2D factory and its software DC render target.
fn create() -> Result<(ID2D1Factory, ID2D1DCRenderTarget)> {
    unsafe {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            // Work directly in physical pixels.
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let target = factory.CreateDCRenderTarget(&props)?;
        // ClearType needs an opaque background; the surface has per-pixel alpha.
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        Ok((factory, target))
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            if !self.bitmap.is_invalid() {
                SelectObject(self.dc, self.old_bitmap);
                let _ = DeleteObject(self.bitmap.into());
            }
            let _ = DeleteDC(self.dc);
        }
    }
}
