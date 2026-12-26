<h1 align="center">
  <img src="docs/images/mark.svg" width="40" height="40" align="top" alt=""> DisplayLab
</h1>

<p align="center">
  <strong>Test how Windows apps handle monitor disconnects.</strong><br>
  Preview a layout in your browser or test a real app with the Rust CLI and MCP server.
</p>

<p align="center">
  <a href="https://github.com/alvin-cmd/DisplayLab/releases/download/v0.1.0-alpha.2/displaylab.exe"><strong>Download for Windows</strong></a>
  &nbsp; · &nbsp; <a href="https://github.com/alvin-cmd/DisplayLab/releases/download/v0.1.0-alpha.2/DisplayLab.html">Offline preview</a>
  &nbsp; · &nbsp; <a href="#connect-an-ai-agent">MCP setup</a>
  &nbsp; · &nbsp; <a href="docs/live.md">Live testing</a>
</p>

<p align="center">
  <a href="docs/images/studio.png">
    <picture>
      <source media="(max-width: 640px)" srcset="docs/images/mobile.png">
      <img src="docs/images/studio.png" width="960" alt="DisplayLab showing a 1280 × 720 window split evenly between two monitors on a three-display Windows desktop.">
    </picture>
  </a>
</p>

> [!TIP]
> **Try a disconnect.** Open the [offline preview](https://github.com/alvin-cmd/DisplayLab/releases/download/v0.1.0-alpha.2/DisplayLab.html) and select **Unplugged**. Half the test window disappears. Select **Fit to screen** to bring it back. The preview leaves your desktop unchanged.

## Get started

| To do this | Start here |
| --- | --- |
| Preview a multi-monitor layout | Open [DisplayLab.html](https://github.com/alvin-cmd/DisplayLab/releases/download/v0.1.0-alpha.2/DisplayLab.html) in a browser. No installation or driver required. |
| Inspect your own displays | Download [displaylab.exe](https://github.com/alvin-cmd/DisplayLab/releases/download/v0.1.0-alpha.2/displaylab.exe) for Windows x64. Open PowerShell in the same folder and run `.\displaylab.exe inspect`. |
| Give an agent a reproducible test | Position the test window, choose a display to disconnect, then select **Copy MCP call**. |
| Test how a real app responds | Follow the [virtual display guide](docs/live.md) on a Windows test PC. |

## Connect an AI agent

DisplayLab runs locally over the Model Context Protocol (MCP). For Codex, run this command from the folder containing the executable.

```powershell
codex mcp add displaylab -- (Resolve-Path .\displaylab.exe).Path mcp
```

Try this prompt in a new session.

> In DisplayLab, place a 1280 × 720 window at (1920, 360) in the studio layout. Disconnect the right monitor. How far left does the window need to move to become fully visible?

The window needs to move **640 pixels**. The [MCP guide](docs/mcp.md) includes the exact tool call and configuration for other clients.

> [!IMPORTANT]
> **MCP starts in read-only mode.** The default tools inspect monitor geometry and simulate a disconnect. Window capture requires a process ID. Moving a window also requires live mode.

## Test a real app

A preview shows how much of a window would remain visible if it stayed in place. A live test adds virtual displays to Windows so you can observe how the app actually responds.

> [!WARNING]
> **Live mode changes the active desktop.** It requires the Parsec Virtual Display Driver and may move open windows. This alpha has not yet been tested with the driver installed.

[Prepare a test PC](docs/live.md) · [Reproduce a laptop undock](docs/live.md#reproduce-an-undock) · [Create a custom layout](docs/layouts.md)

## Build from source

Install [stable Rust](https://rust-lang.org/tools/install/) and the MSVC C++ build tools on Windows x64. Run these commands from the repository root.

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\displaylab.exe
```

The executable includes the [sample layouts](layouts) and offline preview. See the [release notes](https://github.com/alvin-cmd/DisplayLab/releases/tag/v0.1.0-alpha.2) for downloads and checksums.
