# DisplayLab MCP server for Windows

Start the local server with `displaylab.exe mcp`. Your MCP client launches the executable and exchanges JSON over stdio. There is no port to open. When you run the command manually in a terminal it waits for an MCP client.

## Connect a client

For Codex, follow the [PowerShell setup](../README.md#connect-an-ai-agent). If your client uses an `mcpServers` file, change the example path to the executable you downloaded.

```json
{
  "mcpServers": {
    "displaylab": {
      "command": "C:\\Tools\\DisplayLab\\displaylab.exe",
      "args": ["mcp"]
    }
  }
}
```

Restart the client after editing its configuration. The default server exposes three tools.

| Tool | What the agent gets |
| --- | --- |
| `desktop_status` | Active Windows displays, driver availability, permission flags and any active session's remaining time |
| `list_layouts` | The complete `studio`, `dock` and `stack` presets |
| `preview_layout` | Validated geometry and, given a window, the percentage visible before and after a simulated disconnect |

## Replay a bug

The browser preview's **Copy MCP call** button produces the `params` object for an MCP `tools/call` request. It includes a full [layout](layouts.md) so you can reproduce edits. To use a built-in example, pass `preset` instead of `layout`.

```json
{
  "name": "preview_layout",
  "arguments": {
    "preset": "studio",
    "unplug": "right",
    "window": { "x": 2176, "y": 240, "width": 1152, "height": 720 }
  }
}
```

The result includes `"visible_percent": { "before": 100.0, "after": 33.33 }`. Try X = 1408 to confirm full recovery, then X = 1409 to see a single column go missing. These numbers assume a fixed window rectangle. To measure how an app reacts, use a live session.

## Grant additional tools

Pass flags when launching the server. Agents cannot select a new PID or grant themselves access through an MCP call.

| Launch arguments | Additional tools |
| --- | --- |
| `mcp --pid 1234` | `capture_window` returns the selected app window as a PNG. `desktop_status` also reports its bounds, DPI and visible percentage. |
| `mcp --live` | `start_session`, `unplug_monitor` and `end_session` can change the real Windows desktop. |
| `mcp --live --pid 1234` | All of the above plus `move_window`, which centers the selected app on a session display. |

Use the PID of a test process whose contents you are comfortable sharing with your client. The largest visible, non-minimized top-level window for that process can change during the run. The server stops targeting it when the process exits.

## Run a dock test

On a [prepared Windows test PC](live.md), start the server with `mcp --live --pid 1234 --seconds 60`. Substitute your app's PID. Ask the agent to follow these steps.

1. Check `desktop_status` and preview the `dock` preset.
2. Call `start_session` with `{"preset":"dock"}` and then `move_window` with `{"id":"dock"}`.
3. Record `desktop_status` and `capture_window`.
4. Call `unplug_monitor` with `{"id":"dock"}`. Read the window bounds and capture again after the app settles.
5. Call `end_session` even if a measurement fails. Compare the two observations and flag any lost window area or clipped controls.

Only monitors created for this session can be unplugged. A session expires after 90 seconds by default. Change that with `--seconds` (2–300). The timer starts after setup. Ending the client connection also triggers cleanup.
