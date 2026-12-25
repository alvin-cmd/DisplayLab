# Reproduce a Windows monitor layout

Use the [interactive preview](../README.md#get-started) to find a failing window position. Save the monitor arrangement with **Export JSON**, then use **Copy MCP call** to keep the exact test case.

| Preset | What it exercises |
| --- | --- |
| [studio](../layouts/studio.json) | A window spanning 125% and 150% screens, with a shorter 100% display on the left |
| [dock](../layouts/dock.json) | A laptop to the left of a 4K primary display that may disappear when undocking |
| [stack](../layouts/stack.json) | Negative Y coordinates and a gap above the left edge of the lower display |

## Measure a specific failure

In the default studio layout, the right monitor starts at X = 2560. A window starting at X = 2176 with width 1152 has 384 columns of pixels on the center screen. When the right display disappears, just one third of the window remains. At X = 1408 the right edge is flush with the center display.

<p align="center">
  <img src="images/disconnect.png" width="900" alt="Moving the window 15 pixels farther right leaves 32.03% on screen after disconnecting display three.">
  <br><sub>Drag 15 pixels farther right to X = 2191 and only 369 columns remain.</sub>
</p>

The chart sweeps the window from left to right at the current Y position. The dashed line includes every display. The solid line omits the selected one. At each position, DisplayLab adds up the pixels inside each connected screen. Empty space above a smaller display counts as off screen. Other windows, taskbars and app-specific reactions are outside this calculation.

Drag the window or focus it and use the arrow keys to move 10 pixels. Hold **Shift** for 100 pixels. Use the graph's arrow keys or the numeric fields for one-pixel adjustments. **Reset** repositions the window for the selected monitor.

## JSON format

```json
{
  "name": "Portrait on the left",
  "monitors": [
    { "id": "portrait", "x": -1080, "y": -480, "width": 1080, "height": 1920, "scale": 100 },
    { "id": "main", "x": 0, "y": 0, "width": 2560, "height": 1440, "scale": 125 }
  ]
}
```

- Coordinates and dimensions are physical pixels. Each position describes the upper-left corner. Exactly one primary monitor starts at `(0, 0)`.
- Place 1–8 monitors in a single connected arrangement. Neighbors must share an edge of at least one pixel. Displays cannot overlap.
- Give the layout a name of 1–60 characters and every monitor a unique ID of 1–32 ASCII letters, digits, underscores or hyphens.
- Each coordinate can range from −32768 to 32767. Width and height each range from 320 to 8192.
- `scale` is an integer percentage from 100 to 500. The preview preserves it as metadata. Windows and the virtual driver determine which resolutions and scaling steps work in a live session.

Save the example as `portrait.json` and check it in PowerShell.

```powershell
.\displaylab.exe preview portrait.json
.\displaylab.exe preview portrait.json --unplug portrait --html portrait.html
```

`inspect --save` records the active Windows arrangement, including scaling. It assigns local IDs such as `screen-1` for that snapshot. Mirrored displays share screen space and cannot be exported as an extended layout.
