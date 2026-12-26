//! Access is scoped at startup to one process. Keep a process handle open
//! for the lifetime of the grant so a recycled PID cannot silently inherit it.
use crate::layout::{Layout, Monitor, Window};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    io,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT, WAIT_TIMEOUT},
    Graphics::Gdi::*,
    Storage::Xps::PrintWindow,
    System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

pub struct Target {
    pid: u32,
    process: OwnedHandle,
}

#[derive(Serialize)]
pub struct Observation {
    pub pid: u32,
    pub window: Window,
    pub dpi: u32,
    pub visible_percent: f64,
    pub visible_pixels: u64,
}

impl Target {
    pub fn open(pid: u32) -> Result<Self> {
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        if handle.is_null() {
            return Err(io::Error::last_os_error()).context("cannot open target process");
        }
        Ok(Self {
            pid,
            process: unsafe { OwnedHandle::from_raw_handle(handle) },
        })
    }

    fn find(&self) -> Result<(HWND, Window)> {
        let mut search = Search {
            pid: self.pid,
            best: None,
        };
        unsafe {
            EnumWindows(Some(visit), (&mut search as *mut Search) as LPARAM);
            ensure!(
                WaitForSingleObject(self.process.as_raw_handle(), 0) == WAIT_TIMEOUT,
                "the target process exited"
            );
        }
        search
            .best
            .context("no visible, non-minimized window belongs to the target")
    }

    pub fn observe(&self, layout: &Layout) -> Result<Observation> {
        let (hwnd, window) = self.find()?;
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        let coverage = window.coverage(layout, None)?;
        Ok(Observation {
            pid: self.pid,
            window,
            dpi,
            visible_percent: coverage.percent(coverage.before),
            visible_pixels: coverage.before,
        })
    }

    pub fn center_on(&self, display: &Monitor) -> Result<()> {
        let (hwnd, w) = self.find()?;
        let x = display.x + ((display.width as i32 - w.width as i32) / 2).max(0);
        let y = display.y + ((display.height as i32 - w.height as i32) / 2).max(0);
        unsafe {
            ensure!(IsZoomed(hwnd) == 0, "restore the maximized window first");
            ensure!(
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    x,
                    y,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS
                ) != 0,
                "move failed"
            );
        }
        Ok(())
    }

    pub fn capture(&self) -> Result<Vec<u8>> {
        let (hwnd, window) = self.find()?;
        capture(hwnd, window.width, window.height)
    }
}

struct Search {
    pid: u32,
    best: Option<(HWND, Window)>,
}

unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
    // EnumWindows calls back synchronously with our stack-allocated search.
    let search = unsafe { &mut *(data as *mut Search) };
    let mut pid = 0;
    let mut r = RECT::default();
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != search.pid
            || IsWindowVisible(hwnd) == 0
            || IsIconic(hwnd) != 0
            || GetWindowRect(hwnd, &mut r) == 0
        {
            return 1;
        }
    }
    let width = r.right.saturating_sub(r.left);
    let height = r.bottom.saturating_sub(r.top);
    if width > 0 && height > 0 {
        let w = Window {
            x: r.left,
            y: r.top,
            width: width as u32,
            height: height as u32,
        };
        if search
            .best
            .as_ref()
            .is_none_or(|(_, b)| w.area() > b.area())
        {
            search.best = Some((hwnd, w));
        }
    }
    1
}

fn capture(hwnd: HWND, width: u32, height: u32) -> Result<Vec<u8>> {
    ensure!(
        width > 0 && height > 0 && u64::from(width) * u64::from(height) <= 16_000_000,
        "capture is limited to 16 megapixels"
    );
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = null_mut();
    // Render just this HWND to a top-down DIB. Never fall back to copying
    // desktop pixels, which might include an unrelated window.
    let rgb = unsafe {
        let dc = CreateCompatibleDC(null_mut());
        ensure!(!dc.is_null(), "create capture context");
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
        if bitmap.is_null() {
            DeleteDC(dc);
            anyhow::bail!("could not allocate bitmap")
        }
        let previous = SelectObject(dc, bitmap);
        let len = (width * height * 4) as usize;
        // Full-content capture can succeed with an empty frame when the window
        // is entirely off screen. Let the app repaint via ordinary PrintWindow.
        let mut printed = !previous.is_null()
            && [PW_RENDERFULLCONTENT, 0].into_iter().any(|flags| {
                std::ptr::write_bytes(pixels.cast::<u8>(), 0, len);
                let ok = PrintWindow(hwnd, dc, flags) != 0;
                GdiFlush();
                ok && !is_blank(std::slice::from_raw_parts(pixels.cast::<u8>(), len))
            });
        if !previous.is_null() && !printed {
            printed = SendMessageTimeoutW(
                hwnd,
                WM_PRINT,
                dc as usize,
                (PRF_CLIENT | PRF_CHILDREN | PRF_NONCLIENT | PRF_ERASEBKGND) as isize,
                SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
                1000,
                null_mut(),
            ) != 0;
            GdiFlush();
        }
        let data = if printed {
            let rgba = std::slice::from_raw_parts(pixels.cast::<u8>(), len);
            rgba.as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[2], p[1], p[0]])
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        data
    };
    ensure!(!rgb.is_empty(), "the window did not render");
    ensure!(
        rgb.iter().any(|c| *c != 0),
        "the app returned a black frame, it may not support window capture"
    );
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.write_header()?.write_image_data(&rgb)?;
    Ok(out)
}

// The fourth byte of a BI_RGB pixel is reserved and may be non-zero.
fn is_blank(pixels: &[u8]) -> bool {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| p[..3] == [0, 0, 0])
}

#[test]
fn renders_a_private_test_window() {
    // The test window has no WS_VISIBLE style. No other application's content is read.
    use windows_sys::core::w;
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            w!("STATIC"),
            w!("DisplayLab"),
            WS_POPUP,
            0,
            0,
            180,
            64,
            null_mut(),
            null_mut(),
            null_mut(),
            std::ptr::null(),
        )
    };
    assert!(!hwnd.is_null());
    let bytes = capture(hwnd, 180, 64);
    unsafe {
        DestroyWindow(hwnd);
    }
    let bytes = bytes.unwrap();
    assert!(bytes.starts_with(b"\x89PNG"));
    assert_eq!(&bytes[16..20], &180u32.to_be_bytes());
}
