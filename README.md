<div align="center">

<img src="src/assets/logo.svg" alt="" width="96" height="96">

# NetEvade

**Open sites that your campus, office or ISP blocks by name.**<br>
No VPN, no admin rights, no account.

[![Release](https://img.shields.io/github/v/release/0xPolybit/netevade?include_prereleases&label=release&color=3D5AFE)](https://github.com/0xPolybit/netevade/releases)
[![Downloads](https://img.shields.io/github/downloads/0xPolybit/netevade/total?color=3D5AFE)](https://github.com/0xPolybit/netevade/releases)
[![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011-3D5AFE)](#install)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-2024-B7410E?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/license-MIT-2E7D32)](LICENSE)

[Install](#install) · [How it works](#how-it-works) · [Architecture](#architecture) · [Benchmarks](#benchmarks) · [Contributing](#contributing)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/images/home-dark.png">
  <img src=".github/images/home-light.png" alt="NetEvade's Home page while connected: a line runs from your PC, through the Connect button, to the internet" width="720">
</picture>

</div>

## About

Many networks block sites by reading the site's name as each secure connection opens. This is called SNI filtering. NetEvade is a small Windows app that splits up that first message, so the filter never sees the name in one piece. Your traffic still goes straight to the site, not through someone else's server.

> [!NOTE]
> NetEvade is an early version, and releases are marked as pre-releases. No method gets past every filter, so results depend on your network.

## Features

- **One button.** Connect and disconnect from the window or the tray.
- **Three ways past a filter.** NetEvade tries each one on a site until one gets through, and remembers it until you quit or change networks.
- **Tells you why a site is blocked.** Services checks sites one by one: blocked by name, by DNS or by address. It can also test whether game and voice traffic gets out.
- **Secure DNS.** An optional encrypted lookup for networks that give out wrong addresses.
- **Live monitor.** Speeds, totals and a graph of the last minute.
- **Keeps watch.** It warns you if a site stops loading or another program takes over the Windows proxy, checks again when you change networks, and opens the Wi-Fi sign-in page if there is one.
- **Cleans up after itself.** Your old proxy setting comes back when you disconnect or quit, and even after a crash or power cut.
- **Private.** No telemetry. Update checks are off until you turn them on.

<table>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset=".github/images/services-dark.png">
        <img src=".github/images/services-light.png" alt="The Services page, listing sites with the reason each one is blocked">
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset=".github/images/monitor-dark.png">
        <img src=".github/images/monitor-light.png" alt="The Monitor page, with download and upload speeds, totals and a graph">
      </picture>
    </td>
  </tr>
  <tr>
    <td align="center"><b>Services</b></td>
    <td align="center"><b>Monitor</b></td>
  </tr>
</table>

<p align="center"><sub>Screenshots use sample data.</sub></p>

## What it covers

| | Covered? |
|---|---|
| Sites in browsers that use the Windows proxy | Yes |
| Desktop apps that use the Windows proxy, such as the Epic Games Launcher | Yes |
| Steam | Partly: store and web pages, not sign-in or downloads ([workaround](#apps-that-ignore-the-windows-proxy)) |
| Games and voice chat (UDP) | Not yet. Services can test whether your network blocks them |
| Sites blocked by address | No. Use a VPN |

NetEvade doesn't hide what you do or change your IP address. It gets past filters; it isn't a privacy tool.

## Install

You need 64-bit Windows 10 or 11.

1. Download the newest `NetEvade_x.y.z_x64-setup.exe` from [Releases](https://github.com/0xPolybit/netevade/releases).
2. Run it. It doesn't need admin rights.
3. The installer isn't code-signed yet, so Windows may show "Windows protected your PC". If you trust the download, choose **More info**, then **Run anyway**. Each release lists a SHA-256 checksum so you can check the file first.

To hear about new versions, turn on **Settings > Check GitHub for updates**. It asks GitHub once a day and never downloads anything by itself.

## Use

1. Turn off any VPN or other proxy, then click **Connect**.
2. Open a blocked site as usual.
3. Closing the window keeps NetEvade running in the tray. To stop it, choose **Quit** from the tray menu.

### If a site still doesn't load

1. Go to **Services** and click **Check all** to see how it's blocked.
2. If it says **DNS problem**, turn on **Settings > Secure DNS**. Lookups then go, encrypted, to Cloudflare, or to Google if Cloudflare can't be reached.
3. If it says **Blocked by name**, make sure the mode is **Reliable**, then try each option under **Settings > Method**.
4. Still stuck? Click **Copy report** and paste it into a [new issue](https://github.com/0xPolybit/netevade/issues/new). The report lists sites you've added, so look it over first.

### Apps that ignore the Windows proxy

Steam's sign-in and downloads, for example. A separate tool such as [ProxyBridge](https://github.com/InterceptSuite/ProxyBridge) can send chosen apps through NetEvade. It needs admin rights, and this setup hasn't been tested with Steam yet.

1. Connect once in NetEvade, so that its proxy is running.
2. In ProxyBridge, add an **HTTP** proxy at `127.0.0.1`, port `28470`. If something else is using that port, NetEvade picks another and shows it in Settings.
3. Add a TCP rule for the app, such as `steam.exe`. Don't add one for NetEvade itself or for every app, or its traffic goes in a circle.

## How it works

A secure connection opens with a message called the ClientHello, which carries the site's name in plain text. A filter looks for blocked names there and drops the connection. NetEvade sends the message in pieces that the site puts back together, but that many filters don't.

```mermaid
sequenceDiagram
    participant B as Browser
    participant N as NetEvade (127.0.0.1)
    participant F as Network filter
    participant S as Site
    B->>N: CONNECT example.com:443
    N->>S: Opens a connection
    N-->>B: Connected
    B->>N: ClientHello "example.com"
    N->>F: Part 1 "examp"
    F->>S: No full name, let through
    N->>F: Part 2 "le.com"
    F->>S: No full name, let through
    S-->>B: Answers, and the page loads
    Note over B,S: Everything after this is passed on untouched
```

| Method | What it does |
|---|---|
| **Split TLS records** | Cuts the message into two TLS records, in the middle of the name |
| **Split packets** | Leaves the message as it is, but sends it in two packets |
| **Out of order** | Makes one byte arrive late, so a filter sees the pieces in the wrong order. On IPv6 it splits TLS records instead |

**Automatic** starts with the first and moves on if a site doesn't answer. **Reliable** mode pauses for 30 ms after each piece, which gets past more filters. **Fast** skips those pauses.

## Architecture

NetEvade is one [Tauri](https://tauri.app) app: a React window on top of a Rust core. The proxy runs inside the app and only listens on your own PC.

```mermaid
flowchart LR
    Apps["Browsers and apps"] -->|Windows HTTPS proxy| Proxy
    subgraph App["NetEvade"]
        UI["Window<br/>React + TypeScript"] <-->|Tauri commands| Core["Core<br/>Rust"]
        Core --> Proxy["Local proxy<br/>127.0.0.1:28470"]
        Core --> Sys["Proxy setting<br/>set and restore"]
    end
    Proxy -->|Split ClientHello| Net["Network"] --> Sites["Sites"]
    Proxy -.->|Secure DNS, optional| DNS["Cloudflare or Google"]
```

| Path | Job |
|---|---|
| [`src/`](src) | The window: Home, Services, Monitor and Settings |
| [`proxy.rs`](src-tauri/src/proxy.rs) | The local proxy, the three methods and Secure DNS |
| [`sysproxy.rs`](src-tauri/src/sysproxy.rs) | Sets the Windows proxy and always puts the old setting back |
| [`check.rs`](src-tauri/src/check.rs) | Works out how a site is blocked, and finds Wi-Fi sign-in pages |
| [`udp.rs`](src-tauri/src/udp.rs) | Tests whether game and voice traffic gets through |
| [`monitor.rs`](src-tauri/src/monitor.rs) | Counts traffic for the Monitor page |
| [`watch.rs`](src-tauri/src/watch.rs) | Notices network changes and other programs taking over the proxy |

**Putting the proxy setting back:** the old setting is saved before anything changes. It is restored on disconnect and on quit, by a small helper process if the app crashes, and at your next sign-in after a power cut. If you already use a proxy, NetEvade leaves it alone and doesn't connect.

## Benchmarks

Time to open a secure connection, in milliseconds. Lower is better.

| Site | Without NetEvade | Fast | Reliable |
|---|---:|---:|---:|
| Discord | 67 | 68 | 102 |
| Google | 72 | 72 | 103 |
| Steam store | 84 | 84 | 117 |
| GitHub | 97 | 102 | 131 |
| YouTube | 102 | 104 | 135 |
| Wikipedia | 147 | 147 | 177 |

Reliable adds about 30 ms each time a connection opens; Fast adds almost nothing. After that, the two run at the same speed: 20 MB downloads averaged 84 Mbps on Reliable and 86 Mbps on Fast, which is within normal variation.

<sub>Median of 40 connections per site and mode, splitting TLS records, with modes alternated and Secure DNS on. Downloads: five per mode. Measured in December 2026 with the 0.1.6 code, on one Windows 11 PC and a network that doesn't block these sites. This shows speed, not how many filters each mode gets past.</sub>

## Build from source

You need [Rust](https://rustup.rs) 1.88 or newer, [Node.js](https://nodejs.org) 22.12 or newer, [pnpm](https://pnpm.io), and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for Windows.

```sh
git clone https://github.com/0xPolybit/netevade.git
cd netevade
pnpm install
pnpm tauri dev      # run the app
pnpm tauri build    # make the installers
```

## Contributing

Bug reports, reports from networks NetEvade does or doesn't get past, and code are all welcome.

**Reporting a problem:** [open an issue](https://github.com/0xPolybit/netevade/issues) with your NetEvade version and the text from **Services > Copy report**.

**Changing the code:**

1. For anything bigger than a small fix, open an issue first so we can agree on the approach.
2. Fork the repo and make a branch. Keep each pull request to one change.
3. Read [AGENTS.md](AGENTS.md) for the project rules, and [DESIGN.md](DESIGN.md) before changing the interface.
4. Add a test for new logic, then run the checks:

   ```sh
   pnpm build
   cd src-tauri
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

5. If you changed how connections work, also run the live tests. They need the internet, so an occasional failure can be the network. In PowerShell, on a network that blocks a site:

   ```powershell
   $env:NETEVADE_SITE = "blocked.example"
   cargo test reaches_site -- --ignored --nocapture
   ```

Two rules matter most: NetEvade must never leave someone's network broken, and it must never send data anywhere the user hasn't agreed to.

## Responsible use

You're responsible for following the law and the rules of the network you're on.

## Credits

Inspired by [Sidestep](https://github.com/Cosmic-Infinity/Sidestep). Built with [Tauri](https://tauri.app), [React](https://react.dev), [Base UI](https://base-ui.com), [Tailwind CSS](https://tailwindcss.com), [Phosphor Icons](https://phosphoricons.com) and the [Manrope](https://fonts.google.com/specimen/Manrope) typeface.

## License

[MIT](LICENSE) © 2026 Swastik Biswas
