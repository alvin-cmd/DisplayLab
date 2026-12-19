mod display;

use anyhow::Result;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

use crate::layout::Layout;

pub fn init() {
    // Must run before creating a window or querying virtualized coordinates.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn inspect() -> Result<Layout> {
    display::Topology::read()?.layout()
}
