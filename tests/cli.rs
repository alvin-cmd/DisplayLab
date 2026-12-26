use std::fs;
use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_displaylab"))
}

#[test]
fn reads_a_layout_from_disk() {
    let output = cli()
        .args(["preview", "layouts/dock.json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let layout: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(layout["monitors"][0]["id"], "laptop");
}

#[test]
fn accepts_a_utf8_bom_and_enforces_the_browser_import_limit() {
    let path = std::env::temp_dir().join(format!("displaylab-limit-{}.json", std::process::id()));
    let mut bytes = b"\xef\xbb\xbf".to_vec();
    bytes.extend_from_slice(include_bytes!("../layouts/dock.json"));
    bytes.resize(64 * 1024, b' ');
    fs::write(&path, &bytes).unwrap();
    let valid = cli().arg("preview").arg(&path).output().unwrap();
    bytes.push(b' ');
    fs::write(&path, bytes).unwrap();
    let oversized = cli().arg("preview").arg(&path).output().unwrap();
    fs::remove_file(path).unwrap();
    assert!(valid.status.success(), "{valid:?}");
    assert!(!oversized.status.success());
    assert!(String::from_utf8_lossy(&oversized.stderr).contains("64 KiB"));
}

#[cfg(windows)]
#[test]
#[ignore = "requires an interactive extended Windows desktop"]
fn inspect_round_trip() {
    let path = std::env::temp_dir().join(format!("displaylab-{}.json", std::process::id()));
    let status = cli()
        .args(["inspect", "--save"])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    let saved = fs::read(&path).unwrap();
    let output = cli().arg("preview").arg(&path).output().unwrap();
    fs::remove_file(path).unwrap();
    assert!(output.status.success());
    assert_eq!(saved, output.stdout);
}

#[cfg(windows)]
#[test]
#[ignore = "requires an interactive Windows desktop"]
fn probe_captures_an_offscreen_window_in_another_process() {
    use std::{ptr::null_mut, thread, time::Duration};
    use windows_sys::{Win32::UI::WindowsAndMessaging::*, core::w};

    // Keep the fixture out of the taskbar and never give it focus.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("DisplayLab capture test"),
            WS_POPUP | WS_VISIBLE,
            -13000,
            -15000,
            400,
            160,
            null_mut(),
            null_mut(),
            null_mut(),
            std::ptr::null(),
        )
    };
    assert!(!hwnd.is_null());
    let pid = std::process::id();
    let path = std::env::temp_dir().join(format!("displaylab-probe-{pid}.png"));
    let png = path.clone();
    let probe = thread::spawn(move || {
        cli()
            .args(["probe", &pid.to_string(), "--png"])
            .arg(png)
            .output()
    });
    // The executable asks this thread to paint the window synchronously.
    while !probe.is_finished() {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    unsafe {
        DestroyWindow(hwnd);
    }
    let out = probe.join().unwrap().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bytes = fs::read(&path).unwrap();
    fs::remove_file(path).unwrap();
    assert!(bytes.starts_with(b"\x89PNG"));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["pid"], pid);
    assert_eq!(report["visible_pixels"], 0);
    assert_eq!(
        report["window"]["width"],
        u32::from_be_bytes(bytes[16..20].try_into().unwrap())
    );
}
