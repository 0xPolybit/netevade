# NetEvade

A local desktop app that gets you past SNI-based firewalls (campus, office, ISP) without a VPN, with proper support for gaming and live streaming.

> Early version, Windows only. Browsers and apps that use the Windows proxy are covered, including the Epic Games Launcher. Steam is only partly covered (its store and web pages, not sign-in or downloads); games and voice chat (UDP) are not yet, but **Services** can test whether your network blocks them, and how.

## Install

Download the setup file from [Releases](https://github.com/0xPolybit/netevade/releases) and run it (64-bit Windows 10 or 11, no admin rights). It isn't code-signed yet, so Windows may warn you; the release notes say what to do and how to check the file. NetEvade can tell you when a newer version is out: turn on **Settings > Check GitHub for updates**. It is off by default, because it asks GitHub once a day.

## How it works

Connect points the Windows HTTPS proxy at a small proxy inside the app. It breaks up the first message of each connection so the site name is never in one piece, and if a site doesn't answer it tries another way. No admin rights, no driver, no remote server. Disconnect (or quitting or crashing the app) puts your old setting back. Closing the window keeps NetEvade running in the tray; quit from the tray menu. While connected it loads your saved sites every 90 seconds (YouTube, Discord and Steam if you have none) and warns you if one stops loading. It also tells you if another program takes over the Windows proxy, and checks again when you change networks. If the network has a sign-in page, it says so and opens it for you; to find out, it loads the same Microsoft test page Windows uses.

Something not working? **Services > Check all**, then **Copy report**, gives you text to paste into an issue. It lists the sites you added, so look it over first.

Networks that also block by DNS need **Settings > Secure DNS**, which looks names up through Cloudflare, or Google if Cloudflare can't be reached. It is off by default; after you first connect, NetEvade checks a few popular sites and offers to turn it on if one is blocked this way.

### Apps that ignore the Windows proxy

Steam's sign-in and downloads, for example. A tool such as [ProxyBridge](https://github.com/InterceptSuite/ProxyBridge) can send chosen apps through NetEvade: add an **HTTP** proxy at `127.0.0.1` port `28470`, then a TCP rule for the app (`steam.exe`). Don't add a rule for NetEvade itself or for every app, or its traffic goes in a circle. The proxy starts when you first connect and runs until you quit; if something else is using that port, NetEvade picks another and shows it in Settings. ProxyBridge is a separate program that needs admin rights, and this setup hasn't been tested with Steam yet.

## Stack

Tauri v2 · React 19 · TypeScript · Vite · Tailwind CSS v4 · shadcn/ui conventions

## Develop

```sh
pnpm install
pnpm tauri dev
```

Needs [Rust](https://rustup.rs), Node 20+, pnpm, and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS.

## Docs

- [DESIGN.md](DESIGN.md): design system and component library rules
- [AGENTS.md](AGENTS.md): instructions for coding agents

## License

MIT
