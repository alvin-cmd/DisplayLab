# Test monitor hot-plugging on Windows

A preview computes visible area at a fixed window position. A live run adds virtual monitors to the active Windows desktop, so Windows and the application can respond to real display changes.

> <img src="labels/warning.svg" height="22" alt="Warning">
>
> Live mode is experimental. The Parsec driver path has not yet been verified end to end. Save your work and use a test PC. Displays may blink, and Windows may reposition applications.

## Before the first run

Use an interactive, extended Windows desktop with the [Parsec Virtual Display Driver](https://github.com/nomi-san/parsec-vdd#picking-a-driver) installed separately. Close any active Parsec virtual screens. DisplayLab does not install a driver or require the Parsec app to run alongside it.

```powershell
.\displaylab.exe doctor
.\displaylab.exe inspect --save before.json
```

`doctor` asks Windows to validate the current display configuration and looks for the driver interface. A detected interface does not guarantee that the driver will accept a particular resolution or scale. If the driver is missing, [offline previews](layouts.md), desktop inspection and window capture still work.

> <img src="labels/tip.svg" height="22" alt="Tip">
>
> Save a snapshot with `inspect --save` before and after each run. You can compare the two files or import them into the [layout preview](layouts.md).

## Reproduce an undock

Restore the test window if it is minimized or maximized. Find the process ID in Task Manager's **Details** tab and substitute it for `1234`.

```powershell
.\displaylab.exe probe 1234 --png before.png
.\displaylab.exe run dock --live --pid 1234 --unplug dock --seconds 30
.\displaylab.exe probe 1234 --png after.png
.\displaylab.exe inspect --save after.json
```

DisplayLab adds both monitors from [dock.json](../layouts/dock.json) to the right of the existing desktop. Your physical screens stay connected.

| Time | What to check |
| --- | --- |
| Start | The test window moves to the virtual dock. |
| 15 seconds | The dock disconnects. Compare the two JSON observations, one just before and one about 400 ms after the disconnect. |
| 30 seconds | The remaining virtual display is removed. Compare `before.json` and `after.json`. |

Look for changes in `window`, `dpi` and `visible_percent`. If the window is still partly off screen, record the affected coordinates.

Use `--primary` with `--live` to temporarily put the virtual primary at (0, 0). This can move the taskbar and other windows. By default the host stays primary. To capture the app while the monitors are still attached, use [MCP](mcp.md#run-a-dock-test) or run `probe` in another terminal.

## Cleanup and limits

- **Ctrl+C** requests early cleanup. The CLI defaults to 30 seconds. Only one DisplayLab session can own the adapter at a time.
- DisplayLab removes its remaining virtual monitors and checks the original desktop. If the host device list changed, it skips replaying the old configuration. Confirm the layout in **Settings → System → Display** if restoration fails. It does not restore individual application windows.
- Live scaling uses undocumented Windows per-source DPI requests on virtual screens. Unsupported scale steps and mode mismatches fail setup. Windows can remember scaling on a virtual connector after removal.
- Window measurements use screen rectangles, including the frame, and ignore occlusion. DPI follows the app's DPI awareness. Window capture uses `PrintWindow` or `WM_PRINT` with a 16-megapixel limit. Protected or GPU-rendered content can appear blank, and a hung app can delay capture.

## Implementation references

DisplayLab uses [Windows SetDisplayConfig](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setdisplayconfig) to validate and apply layouts without requesting a persistent configuration change. The Rust adapter follows [Nguyen Duy's Parsec VDD protocol reference](https://github.com/nomi-san/parsec-vdd/blob/main/docs/VDD_LIBRARY_USAGE.md). See the [DPI sample](https://github.com/lihas/windows-DPI-scaling-sample) for background on relative scaling steps and the [third-party notice](../THIRD_PARTY_NOTICES.md) for attribution.
