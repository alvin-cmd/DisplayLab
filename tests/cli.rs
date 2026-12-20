#[cfg(windows)]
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
