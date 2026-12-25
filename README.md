<h1 align="center">
  <img src="docs/images/mark.svg" width="40" height="40" align="top" alt=""> DisplayLab
</h1>

<p align="center">
  <strong>Multi-monitor testing for Windows</strong> with a Rust CLI and MCP server for AI agents.
</p>

<p align="center">
  <a href="#get-started"><strong>Get started</strong></a> &nbsp;·&nbsp;
  <a href="#connect-an-ai-agent">MCP setup</a> &nbsp;·&nbsp;
  <a href="#test-a-real-app">Live testing</a> &nbsp;·&nbsp;
  <a href="docs/layouts.md">Layout format</a>
</p>

<p align="center">
  <a href="docs/images/studio.png">
    <picture>
      <source media="(max-width: 640px)" srcset="docs/images/mobile.png">
      <img src="docs/images/studio.png" width="920" alt="DisplayLab preview of a Windows desktop with monitors at 100%, 125% and 150% scaling. The test window straddles the center and right monitors.">
    </picture>
  </a>
  <br>
  <sub>Three displays, one window &nbsp;·&nbsp; <a href="docs/images/disconnect.png">See what happens when the right monitor disappears</a></sub>
</p>

## Get started

**[Download the Windows x64 app](https://github.com/alvin-cmd/DisplayLab/releases/download/v0.1.0-alpha.1/displaylab.exe)** and double-click it to open the layout preview. You can also [download just the HTML preview](https://github.com/alvin-cmd/DisplayLab/releases/download/v0.1.0-alpha.1/DisplayLab.html) and open it offline in a browser. Neither preview needs a driver.

To reproduce an off-screen window on a mixed-DPI desktop, open **Studio desk** and click **Unplugged**. Only **33.33%** of the window remains on the center monitor. Drag the window back onto that monitor or scrub the graph to find the first position where the entire window fits.

To try your own desk, open PowerShell in the folder containing the executable.

```powershell
.\displaylab.exe inspect --save desk.json
.\displaylab.exe preview desk.json --html desk.html
Start-Process .\desk.html
```

The gear opens the layout editor. **Export JSON** saves a layout you can attach to a bug report. **Copy MCP call** includes the window position and the display to disconnect.

## Connect an AI agent

DisplayLab speaks the **Model Context Protocol (MCP)** over standard input and output. For Codex, run this once from the folder where you keep the executable.

```powershell
codex mcp add displaylab -- (Resolve-Path .\displaylab.exe).Path mcp
```

Then try asking your agent to reproduce a bug.

> Use DisplayLab to preview the studio layout. Put a 1152 × 720 window at (2176, 240) and unplug the right monitor. What's the smallest horizontal move that puts the whole window back on screen?

The answer is **768 px to the left**. The default tools inspect your desktop and run geometry checks without moving windows. [MCP configuration, example calls and permissions](docs/mcp.md)

## Test a real app

**Experimental.** Live sessions need a Windows test PC with the Parsec Virtual Display Driver. They change the active desktop and can move application windows. This alpha has yet to be verified on a machine with the driver.

The following test adds a laptop display and a 4K dock, moves a window to the dock and disconnects it after 15 seconds. Replace `1234` with the process ID of your test app.

```powershell
.\displaylab.exe doctor
.\displaylab.exe run dock --live --unplug dock --pid 1234 --seconds 30
```

Compare the window bounds, DPI and visible percentage before and after the disconnect. **Ctrl+C** ends the run early. Read the [live testing guide](docs/live.md) for the driver requirements, cleanup behavior and limitations.

## Build from source

On Windows x64, install [stable Rust](https://rust-lang.org/tools/install/) with the MSVC toolchain and the C++ build tools. From the repository root, run

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\displaylab.exe
```

The executable includes the [three example layouts](layouts) and the browser UI. It needs no web server or JavaScript build step.
