# Preview a multi-monitor layout

Open **displaylab.exe** on Windows. Select **My displays** to load your desktop, or use the [offline HTML preview](https://github.com/alvin-cmd/DisplayLab/releases/download/v0.1.0-alpha.3/DisplayLab.html) for the sample layouts. Use the menu next to **DisplayLab** to choose a layout. The pencil opens the editor.

| Layout | What it tests |
| --- | --- |
| [Studio desk](../layouts/studio.json) | A window spanning two monitors with different DPI settings |
| [Laptop and dock](../layouts/dock.json) | Losing a 4K primary display when undocking |
| [Vertical stack](../layouts/stack.json) | A monitor above the primary screen, with a negative Y coordinate |

## Recover an off-screen window

1. Open **Studio desk**. The test window is 1280 × 720 pixels and sits halfway across the right edge of the center display.
2. Select **Unplugged**. The right monitor disappears, leaving 640 of the window’s 1280 columns visible.
3. Select **Fit to screen**. The window moves 640 pixels left and becomes fully visible on the center display.

<p align="center">
  <img src="images/disconnect.png" width="920" alt="The right monitor is disconnected. Half of the test window is on the center display and the other half is off screen.">
</p>

> <img src="labels/note.svg" height="22" alt="Note">
>
> The preview measures the area inside connected displays. It ignores taskbars, overlapping apps and any automatic repositioning by Windows. Use a [live test](live.md) to observe how a real app responds.

## Position the test window

Drag the window to move it. Drag the bottom-right corner to resize it, or choose a preset under **Size**. For exact values, open **Position & size**.

| Field | Meaning |
| --- | --- |
| Measure from | Which display’s top-left corner counts as zero |
| Left (X) | Horizontal distance from that corner. Negative values are to the left. |
| Top (Y) | Vertical distance from that corner. Negative values are above it. |
| Width and height | The dimensions of the test window in physical pixels |

Changing the reference display leaves the window in place. In **Studio desk**, the same window starts at (1920, 360) relative to **Center** and (−640, 1080) relative to **Right**. Its size stays 1280 × 720.

**Graph** compares visibility with and without the selected display. Drag the marker to change the window’s horizontal position, or use the arrow keys to move one pixel at a time.

## Import your Windows desktop

In the desktop app, click **My displays**. To keep a copy for later, choose **Export JSON**. Layout files must be UTF-8 JSON, up to 64 KiB.

To open a saved layout from PowerShell, run `.\displaylab.exe desktop desk.json`. To create a portable HTML preview, run the following commands.

```powershell
.\displaylab.exe inspect --save desk.json
.\displaylab.exe preview desk.json --html desk.html
Start-Process .\desk.html
```

You can also select **Import** and choose `desk.json` in an existing preview.

> <img src="labels/tip.svg" height="22" alt="Tip">
>
> Use **Export JSON** to share the monitor arrangement. Use **Copy MCP call** to include the test window and the display to disconnect. The copied call uses desktop coordinates, measured from the primary display.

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
