#![cfg(windows)]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdout, Command, Stdio};

struct Client {
    child: Child,
    reader: BufReader<ChildStdout>,
    n: u64,
}

impl Client {
    fn new(args: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_displaylab"))
            .arg("mcp")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let reader = BufReader::new(child.stdout.take().unwrap());
        let mut client = Self {
            child,
            reader,
            n: 0,
        };
        let hello = client.request(
            "initialize",
            json!({
                "protocolVersion":"2025-11-25","capabilities":{},
                "clientInfo":{"name":"displaylab-tests","version":"1"}
            }),
        );
        assert_eq!(hello["result"]["serverInfo"]["name"], "displaylab");
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        client
    }

    fn send(&mut self, message: Value) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{message}").unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.n += 1;
        self.send(json!({"jsonrpc":"2.0","id":self.n,"method":method,"params":params}));
        loop {
            let mut line = String::new();
            assert!(
                self.reader.read_line(&mut line).unwrap() > 0,
                "server closed stdout"
            );
            let reply: Value = serde_json::from_str(&line).unwrap();
            if reply["id"] == self.n {
                return reply;
            }
        }
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        self.request("tools/call", json!({"name":name,"arguments":args}))
    }

    fn names(&mut self) -> Vec<String> {
        let reply = self.request("tools/list", json!({}));
        reply["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

#[test]
fn preview_has_no_mutating_routes() {
    let mut client = Client::new(&[]);
    let mut names = client.names();
    names.sort();
    assert_eq!(names, ["desktop_status", "list_layouts", "preview_layout"]);
    let denied = client.call("start_session", json!({"preset":"dock"}));
    assert!(
        denied.get("error").is_some() || denied["result"]["isError"] == true,
        "{denied}"
    );
    let out = client.call(
        "preview_layout",
        json!({
            "preset": "studio", "unplug": "left",
            "window": {"x": -200, "y": 500, "width": 800, "height": 600}
        }),
    );
    assert_eq!(
        out["result"]["structuredContent"]["visible_percent"]["after"], 75.0,
        "{out}"
    );
    let invalid = client.call(
        "preview_layout",
        json!({"preset":"stack","unplug":"missing"}),
    );
    assert_eq!(invalid["result"]["isError"], true, "{invalid}");
}

#[test]
fn replay_studio_disconnect_and_check_the_last_visible_column() {
    let mut client = Client::new(&[]);
    let layout: Value = serde_json::from_str(include_str!("../layouts/studio.json")).unwrap();
    // The test window starts half on each display. At x = 1280 its right
    // edge lies exactly on the boundary of the primary display.
    for (x, expected) in [(1920, 50.0), (1280, 100.0), (1281, 99.92)] {
        let res = client.call(
            "preview_layout",
            json!({
                "layout": layout,
                "unplug": "right",
                "window": {"x": x, "y": 360, "width": 1280, "height": 720}
            }),
        );
        assert_eq!(
            res["result"]["structuredContent"]["visible_percent"],
            json!({"before": 100.0, "after": expected}),
            "x = {x}: {res}"
        );
    }
}

#[test]
fn a_single_visible_pixel_survives_percentage_rounding() {
    let mut client = Client::new(&[]);
    let reply = client.call(
        "preview_layout",
        json!({
            "preset":"studio", "unplug":"right",
            "window":{"x":6399,"y":1439,"width":8192,"height":8192}
        }),
    );
    assert_eq!(
        reply["result"]["structuredContent"]["visible_pixels"],
        json!({"before":1,"after":0,"total":67108864})
    );
}

#[test]
fn malformed_previews_leave_the_server_ready_for_the_next_call() {
    let mut client = Client::new(&[]);
    let layout: Value = serde_json::from_str(include_str!("../layouts/dock.json")).unwrap();
    for args in [
        json!({"preset": "studio", "layout": layout}),
        json!({"preset": "missing"}),
        json!({"window": {"x": 0, "y": 0, "width": 0, "height": 720}}),
        json!({"window": {"x": 0, "y": 0, "width": 1, "height": -1}}),
        json!({"preset": "dock", "unexpected": true}),
    ] {
        let reply = client.call("preview_layout", args.clone());
        assert!(
            reply.get("error").is_some() || reply["result"]["isError"] == true,
            "accepted {args}: {reply}"
        );
    }
    let ok = client.call("preview_layout", json!({"preset":"dock"}));
    assert_eq!(ok["result"]["structuredContent"]["layout"], layout, "{ok}");
}

#[test]
fn live_mode_still_requires_a_target_for_screenshots() {
    let mut client = Client::new(&["--live"]);
    let names = client.names();
    assert!(names.iter().any(|name| name == "unplug_monitor"));
    assert!(
        !names
            .iter()
            .any(|name| name == "capture_window" || name == "move_window")
    );
    let unplug = client.call("unplug_monitor", json!({"id":"host"}));
    assert_eq!(unplug["result"]["isError"], true);
    let close = client.call("end_session", json!({}));
    assert_eq!(close["result"]["structuredContent"]["active"], false);
}
