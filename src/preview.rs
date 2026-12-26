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
    // Keep the large image out of the template passes. The layout is inserted
    // last so even names containing placeholders remain literal user data.
    let template = include_str!("../ui/preview.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace("<!--ICON-->", include_str!("../ui/icon.svg"))
        .replace("/*SCRIPT*/", include_str!("../ui/preview.js"));
    let (head, rest) = template
        .split_once("/*WALLPAPER*/")
        .expect("wallpaper slot");
    let (body, footer) = rest.split_once("/*DATA*/").expect("layout slot");
    let wallpaper = include_bytes!("../ui/dusk.webp");
    let mut html =
        String::with_capacity(template.len() + wallpaper.len().div_ceil(3) * 4 + safe.len());
    html.push_str(head);
    STANDARD.encode_string(wallpaper, &mut html);
    html.push_str(body);
    html.push_str(&safe);
    html.push_str(footer);
    Ok(html)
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

#[test]
fn layout_name_cannot_expand_template_markers() {
    let mut layout = Layout::preset("dock").unwrap();
    layout.name = "/*WALLPAPER*/ /*SCRIPT*/ /*DATA*/".into();
    let html = page(&layout, Some("dock")).unwrap();
    assert!(html.contains(&layout.name));
    assert_eq!(html.matches("data:image/webp;base64,").count(), 1);
}
