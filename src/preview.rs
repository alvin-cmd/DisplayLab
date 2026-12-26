use crate::layout::{Layout, PRESETS};
use anyhow::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;

pub fn page(layout: &Layout, unplug: Option<&str>) -> Result<String> {
    layout.validate()?;
    if let Some(id) = unplug {
        layout.monitor(id)?;
    }
    let presets = PRESETS
        .iter()
        .map(|(name, _)| Layout::preset(name))
        .collect::<Result<Vec<_>>>()?;
    let data = json!({"initial":layout,"unplug":unplug,"presets":presets});
    // A user-supplied layout name must never close the script element.
    let safe = data.to_string().replace('<', r"\u003c");
    Ok(include_str!("../ui/preview.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace(
            "/*WALLPAPER*/",
            &STANDARD.encode(include_bytes!("../ui/dusk.webp")),
        )
        .replace("<!--ICON-->", include_str!("../ui/icon.svg"))
        .replace("/*SCRIPT*/", include_str!("../ui/preview.js"))
        .replace("/*DATA*/", &safe))
}

#[cfg(windows)]
pub fn open() -> Result<()> {
    use std::{
        io::Write,
        os::windows::ffi::OsStrExt,
        ptr::null_mut,
        time::{SystemTime, UNIX_EPOCH},
    };
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let path = std::env::temp_dir().join(format!("displaylab-{now}.html"));
    let html = page(&Layout::preset("studio")?, None)?;
    std::fs::File::create_new(&path)?.write_all(html.as_bytes())?;
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            std::ptr::null(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    anyhow::ensure!(
        (result as usize) > 32,
        "open {} in a browser",
        path.display()
    );
    Ok(())
}

#[test]
fn treats_layout_names_as_data() {
    let mut l = Layout::preset("dock").unwrap();
    l.name = "</script><script>unexpected()</script>".into();
    let html = page(&l, None).unwrap();
    assert!(!html.contains(&l.name));
    assert_eq!(html.matches("</script>").count(), 2);
}
