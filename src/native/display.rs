//! The CCD path array is the source of truth. DISPLAY1, DISPLAY2, etc. can be
//! reassigned when a device is unplugged, so never use them as stable keys.

use crate::layout::{Layout, Monitor};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{BTreeMap, HashSet},
    io,
    mem::size_of,
    ptr::null_mut,
};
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

pub(super) type Screens = BTreeMap<String, Monitor>;

fn key(path: &DISPLAYCONFIG_PATH_INFO) -> Result<String> {
    let target = path.targetInfo;
    let mut device = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
            adapterId: target.adapterId,
            id: target.id,
        },
        ..Default::default()
    };
    unsafe {
        check(DisplayConfigGetDeviceInfo(&mut device.header))?;
    }
    let words = &device.monitorDevicePath;
    let end = words.iter().position(|&n| n == 0).unwrap_or(words.len());
    ensure!(end > 0, "Windows did not return a stable target name");
    Ok(String::from_utf16_lossy(&words[..end]).to_ascii_lowercase())
}

pub(super) fn virtual_target(id: &str) -> bool {
    id.contains("#psccdd")
}

impl Topology {
    pub fn screens(&self) -> Result<Screens> {
        let mut screens = Screens::new();
        for (i, p) in self.paths.iter().enumerate() {
            let name = key(p)?;
            let info = self.monitor(p, format!("screen-{}", i + 1))?;
            ensure!(
                screens.insert(name, info).is_none(),
                "ambiguous display targets"
            );
        }
        Ok(screens)
    }

    fn submit(&self, mode: SET_DISPLAY_CONFIG_FLAGS) -> Result<()> {
        let flags = mode | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES;
        let code = unsafe {
            SetDisplayConfig(
                self.paths.len() as u32,
                self.paths.as_ptr(),
                self.modes.len() as u32,
                self.modes.as_ptr(),
                flags,
            )
        };
        check(code).context("Windows refused the display layout")
    }

    pub fn validate(&self) -> Result<()> {
        self.submit(SDC_VALIDATE)
    }

    pub fn apply(&self) -> Result<()> {
        // Keep this out of the persistent Windows display configuration.
        self.validate()?;
        self.submit(SDC_APPLY)
    }

    pub fn arrange(mut self, planned: &Screens) -> Result<()> {
        ensure!(
            planned.len() == self.paths.len(),
            "active display count changed during setup"
        );
        let mut used = HashSet::new();
        for p in &mut self.paths {
            let target = key(p)?;
            let desired = planned
                .get(&target)
                .context("display changed during setup")?;
            let index = unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize;
            ensure!(
                used.insert(index),
                "switch Windows from duplicate to extend before running a test"
            );
            let mode = self.modes.get_mut(index).context("missing display mode")?;
            ensure!(
                mode.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE,
                "bad Windows source mode"
            );
            let source = unsafe { &mut mode.Anonymous.sourceMode };
            source.position.x = desired.x;
            source.position.y = desired.y;
            if virtual_target(&target) {
                source.width = desired.width;
                source.height = desired.height;
                // Let Windows select compatible signal timings for the requested source.
                p.targetInfo.Anonymous.modeInfoIdx = u32::MAX;
                p.targetInfo.refreshRate = Default::default();
                p.targetInfo.scanLineOrdering = DISPLAYCONFIG_SCANLINE_ORDERING_UNSPECIFIED;
                p.targetInfo.scaling = DISPLAYCONFIG_SCALING_PREFERRED;
                p.targetInfo.rotation = if desired.height > desired.width {
                    DISPLAYCONFIG_ROTATION_ROTATE90
                } else {
                    DISPLAYCONFIG_ROTATION_IDENTITY
                };
            }
        }
        self.apply()
    }

    pub fn set_scale(&self, device: &str, percent: u32) -> Result<()> {
        ensure!(virtual_target(device), "only virtual screens can be scaled");
        let path = self
            .paths
            .iter()
            .find(|p| key(p).as_deref().ok() == Some(device))
            .context("virtual display disappeared while setting scale")?;
        if self.monitor(path, String::new())?.scale == percent {
            return Ok(());
        }
        dpi::set(path.sourceInfo, percent)
    }
}

// These two source packets are used by Windows display settings but are
// undocumented. Only send them to virtual sources and verify effective DPI
// separately. Unsupported builds fail the session instead of claiming success.
mod dpi {
    use super::*;
    const STEPS: [u32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];

    #[repr(C)]
    #[derive(Default)]
    struct Range {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        min: i32,
        current: i32,
        max: i32,
    }

    #[repr(C)]
    struct Request {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        relative: i32,
    }

    fn relative(min: i32, max: i32, percent: u32) -> Result<i32> {
        let step = STEPS
            .iter()
            .position(|v| *v == percent)
            .context("unsupported Windows scaling increment")? as i32;
        ensure!(
            (-11..=0).contains(&min) && (0..=11).contains(&max) && min + step <= max,
            "{percent}% is unavailable on this display"
        );
        Ok(min + step)
    }

    pub fn set(source: DISPLAYCONFIG_PATH_SOURCE_INFO, percent: u32) -> Result<()> {
        let mut range = Range {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: -3,
                size: size_of::<Range>() as u32,
                adapterId: source.adapterId,
                id: source.id,
            },
            ..Default::default()
        };
        unsafe {
            check(DisplayConfigGetDeviceInfo(&mut range.header))
                .context("cannot read virtual scale range")?;
        }
        let request = Request {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: -4,
                size: size_of::<Request>() as u32,
                ..range.header
            },
            relative: relative(range.min, range.max, percent)?,
        };
        unsafe {
            check(DisplayConfigSetDeviceInfo(&request.header))
                .context("cannot set virtual monitor scale")
        }
    }

    #[test]
    fn offsets_count_steps_from_recommended_scale() {
        assert_eq!(relative(-2, 3, 150).unwrap(), 0);
        assert_eq!(relative(-2, 3, 100).unwrap(), -2);
        assert!(relative(-1, 1, 175).is_err());
        assert!(relative(-1, 1, 120).is_err());
    }
}
