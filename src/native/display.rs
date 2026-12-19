//! The CCD path array is the source of truth. DISPLAY1, DISPLAY2, etc. can be
//! reassigned when a device is unplugged, so never use them as stable keys.

use crate::layout::{Layout, Monitor};
use anyhow::{Context, Result, bail, ensure};
use std::{io, ptr::null_mut};
use windows_sys::Win32::{
    Devices::Display::*,
    Foundation::{ERROR_INSUFFICIENT_BUFFER, POINT},
    Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint},
    UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
};

pub(super) struct Topology {
    paths: Vec<DISPLAYCONFIG_PATH_INFO>,
    modes: Vec<DISPLAYCONFIG_MODE_INFO>,
}

pub(super) fn check(code: i32) -> Result<()> {
    if code != 0 {
        return Err(io::Error::from_raw_os_error(code).into());
    }
    Ok(())
}

impl Topology {
    pub fn read() -> Result<Self> {
        // A monitor can arrive between the size query and the actual read.
        for _ in 0..5 {
            let (mut np, mut nm) = (0, 0);
            let flags = QDC_ONLY_ACTIVE_PATHS;
            unsafe {
                check(GetDisplayConfigBufferSizes(flags, &mut np, &mut nm) as i32)?;
            }
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
            let code = unsafe {
                QueryDisplayConfig(
                    flags,
                    &mut np,
                    paths.as_mut_ptr(),
                    &mut nm,
                    modes.as_mut_ptr(),
                    null_mut(),
                )
            };
            if code == ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            check(code as i32).context("read Windows display paths")?;
            ensure!(np > 0, "no active desktop in this Windows session");
            paths.truncate(np as usize);
            modes.truncate(nm as usize);
            return Ok(Self { paths, modes });
        }
        bail!("desktop changed during every query, try again when displays settle")
    }

    fn source(&self, path: &DISPLAYCONFIG_PATH_INFO) -> Result<&DISPLAYCONFIG_SOURCE_MODE> {
        // Without QDC_VIRTUAL_MODE_AWARE, modeInfoIdx occupies the whole union.
        let idx = unsafe { path.sourceInfo.Anonymous.modeInfoIdx } as usize;
        let mode = self.modes.get(idx).context("missing active source mode")?;
        ensure!(
            mode.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE,
            "expected a source mode"
        );
        Ok(unsafe { &mode.Anonymous.sourceMode })
    }

    fn monitor(&self, path: &DISPLAYCONFIG_PATH_INFO, id: String) -> Result<Monitor> {
        let s = self.source(path)?;
        let (x, y) = (s.position.x, s.position.y);
        let point = POINT {
            x: x + (s.width / 2) as i32,
            y: y + (s.height / 2) as i32,
        };
        let (mut dpi_x, mut dpi_y) = (0, 0);
        unsafe {
            let handle = MonitorFromPoint(point, MONITOR_DEFAULTTONULL);
            ensure!(!handle.is_null(), "no monitor at {x},{y}");
            ensure!(
                GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) >= 0,
                "cannot read DPI at {x},{y}"
            );
        }
        Ok(Monitor {
            id,
            x,
            y,
            width: s.width,
            height: s.height,
            scale: (dpi_x * 100 + 48) / 96,
        })
    }

    pub fn layout(&self) -> Result<Layout> {
        let monitors = self
            .paths
            .iter()
            .enumerate()
            .map(|(i, p)| self.monitor(p, format!("screen-{}", i + 1)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Layout {
            name: "Windows desktop".into(),
            monitors,
        })
    }
}
