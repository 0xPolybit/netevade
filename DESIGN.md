# DESIGN.md

The visual design system for NetEvade. Tokens live in [`src/index.css`](src/index.css); this file explains them and sets the rules.

**Look:** minimalist, rounded, professional. A calm utility that people leave running in the tray. It should feel trustworthy and quiet: neutral greys, flat surfaces, few words, and one confident accent colour, cobalt.

---

## 1. Brand

| | |
|---|---|
| **Primary** | **Cobalt `#3D5AFE`**: `oklch(0.555 0.243 268.8)` |
| **Font** | [Manrope](https://fonts.google.com/specimen/Manrope) (variable, bundled locally via `@fontsource-variable/manrope`, so it works offline) |
| **Shape** | Rounded. Base radius `14px` |
| **Mode** | Light and dark, following the OS by default |

### Why cobalt

- **It never gets confused with a status colour.** This app's main job is showing status: works (green), warning (amber), blocked (red). Cobalt's hue (~269°) is the furthest from all three (green ~150°, amber ~75°, red ~25°). The earlier orange (#FF5C00) sat between amber and red, so an "ON" button could look like a warning.
- **It holds up for colour-blind users.** Blue stays distinct from red and green under protanopia and deuteranopia, the most common types.
- **White text passes AA.** White on `#3D5AFE` is **5.1:1**, so primary buttons get normal white labels.
- **It fits the product.** Blue reads as network, trust and "safe to leave running", without looking like a VPN brand. It's a cobalt, not the default Tailwind indigo (`#4F46E5`) that every template uses.

### Logo

Source: [`src/assets/logo.svg`](src/assets/logo.svg). App icons in `src-tauri/icons/` are generated from it with `pnpm tauri icon src/assets/logo.svg`.

- **Idea:** a **lane change**. The white line is your connection: it moves out of the lane the filter is watching and carries on. The faded dot is the filter, left sitting on the old lane. It's the same picture as a lane-change road sign, so it reads without explanation, and it nods to "sidestepping" the block.
- **Construction:** 1024 grid. Cobalt tile, `rx=232`. One path, 104px stroke, round caps: lower lane at y=632, upper lane at y=392, a smooth S-step between. Dot r=60 at 40% white, sitting on the lower lane under the upper line.
- **Use:** the tile version everywhere (app icon, favicon, website). It still reads at 16px. Don't recolour the tile, stretch it, or add effects. Keep clear space of at least 1/8 of the tile size around it.
- **Tray states** (`src-tauri/icons/tray/`): keep the mark and change only the **dot**: white 40% = on and all good, `warning` = connecting or checking failed, `destructive` = blocked. Coloured dots are larger, with a white ring, so they read at 16px. Bypass off = whole tile in grey.

## 2. Colour

Use tokens only (`bg-primary`, `text-success-text`, `bg-destructive-soft`, …). Never hard-code hex values in components. All values live in [`src/index.css`](src/index.css).

### Brand and neutrals

| Token | Light | Dark | Use |
|---|---|---|---|
| `primary` | `#3D5AFE` | `#3D5AFE` | Main action, the ON state, focus ring, selected tab. **One primary element per view.** |
| `primary-foreground` | `#FFFFFF` | `#FFFFFF` | Text/icons on a `primary` fill (5.1:1). |
| `primary-strong` | `#3046D9` | `#8FA3FF` | Cobalt **text** and links on the page background (7.0:1 / 6.8:1). |
| `frame` | `#F3F3F3` | `#0A0A0A` | The window behind the sidebar and the page. |
| `background` / `foreground` | `#FFFFFF` / `#171717` | `#141414` / `#F5F5F5` | The page, a rounded panel on the frame, and its text. |
| `card` | `#F7F7F7` | `#1C1C1C` | Groups of rows and notices on the page. |
| `popover` | `#FFFFFF` | `#1F1F1F` | Floating layers only. |
| `secondary` / `secondary-hover` | `#EBEBEB` / `#E1E1E1` | `#2B2B2B` / `#363636` | Quiet buttons, selects, hover. |
| `selected` | `#E4E4E4` | `#262626` | The current page in the sidebar: darker than the frame in light mode, lighter in dark. |
| `muted-foreground` | `#636363` | `#A3A3A3` | Secondary text. |
| `control` | `#C4C4C4` | `#525252` | Switches that are off, the resting wire, unchecked rings. |
| `border`, `ring` | | | Rare dividers and graph lines; focus (`ring` is cobalt). |

**Neutrals have no tint.** Don't mix cobalt into greys or backgrounds.

### Status (semantic) colours

Each status has four tokens: **solid** (fills, icons, badges), **`-foreground`** (text on the solid), **`-soft`** (tinted background for banners/rows), **`-text`** (status-coloured text on the page or on `-soft`).

| Status | Meaning | Token | Light solid | Light text on solid | Light soft | Light text | Dark solid | Dark text on solid | Dark soft | Dark text |
|---|---|---|---|---|---|---|---|---|---|---|
| **Success** | Approved, works, connected, bypass on | `success` | `#15803D` | `#FFFFFF` | `#ECFDF3` | `#15803D` | `#22C55E` | `#0B1A10` | `#12251A` | `#4ADE80` |
| **Warning** | Degraded, needs attention, fixable block, DNS problem | `warning` | `#F5A524` | `#1A1205` | `#FFF8E6` | `#B45309` | `#F5A524` | `#1A1205` | `#2A2110` | `#FBBF24` |
| **Danger** | Rejected, failed, blocked by address, destructive action | `destructive` | `#DC2626` | `#FFFFFF` | `#FEF2F2` | `#B91C1C` | `#DC2626` | `#FFFFFF` | `#2A1515` | `#F87171` |
| **Info** | Neutral news, tips, "checking…", updates | `info` | `#0369A1` | `#FFFFFF` | `#EFF8FF` | `#0369A1` | `#0369A1` | `#FFFFFF` | `#0F2230` | `#38BDF8` |

Measured contrast (all pass WCAG AA 4.5:1 for normal text):

| Pair | Ratio |
|---|---|
| White on `#3D5AFE` (primary) | 5.1:1 |
| White on `#15803D` (success) | 5.0:1 |
| `#1A1205` on `#F5A524` (warning) | 9.1:1 |
| White on `#DC2626` (danger) | 4.8:1 |
| White on `#0369A1` (info) | 5.9:1 |
| `#15803D` on `#ECFDF3` · `#B45309` on `#FFF8E6` · `#B91C1C` on `#FEF2F2` · `#0369A1` on `#EFF8FF` | 4.8 · 4.7 · 5.9 · 5.5 |
| Dark mode text on soft: `#4ADE80` · `#FBBF24` · `#F87171` · `#38BDF8` | 9.2 · 9.5 · 6.2 · 7.6 |

Rules:

- **Warning text is never amber `#F5A524` on a light background** (2.0:1). Use `text-warning-text` (`#B45309`).
- **Warning fills take dark text**, not white.
- **Info is sky, not cobalt.** Keep cobalt for actions and the ON state so "click me" and "FYI" never look the same.
- Bright green (`#22C55E`) is for dark mode and icons only; on light backgrounds it's 2.3:1.

### Status in the UI

Status always pairs colour **with an icon and a word**, never colour alone. In lists the word for "Works" is muted, so problems stand out. A site that hasn't been checked shows an empty ring, and only screen readers hear "Not checked":

| State | Status colour | Icon (Phosphor, `fill`) | Label |
|---|---|---|---|
| Works | success | `CheckCircle` | "Works" |
| SNI blocked, fixable | warning | `Lock` | "Blocked by name" |
| IP blocked | danger | `Wall` | "Blocked by address" |
| DNS poisoned | warning | `GlobeSimple` | "DNS problem" |
| Couldn't reach, no answer | danger | `XCircle` | "Couldn't reach", "No answer" |
| Calls recognised and dropped (UDP) | warning | `Lock` | "Blocked by type" |
| Game or voice server blocked (UDP) | danger | `Wall` | "Blocked" |
| Checking | info | `CircleNotch`, spinning | "Checking…" |
| Bypass on | primary | `Power` | "Connected" |
| Bypass off | `muted-foreground` | `Power` | "Disconnected" |

## 3. Typography

Manrope only. Use weight and size for hierarchy, not extra fonts.

| Role | Size / line height | Weight | Tailwind |
|---|---|---|---|
| Display (status headline) | 24 / 32 | 600 | `text-2xl font-semibold tracking-tight` |
| Title | 20 / 28 | 600 | `text-xl font-semibold tracking-tight` |
| Body, rows, buttons | 13 / 20 | 500, buttons and headings 600 | `text-[13px]` |
| Small / meta | 12 / 16 | 500 | `text-xs font-medium text-muted-foreground` |
| Numbers (latency, counts) | any | 600 | add `tabular-nums` |

- Sentence case everywhere. No ALL CAPS labels, no wide letter-spacing.
- **Few words.** Labels stand on their own. Anything longer goes behind an `Info` button (a popover); what a problem means is said once, not on every row. Text the user must agree to, such as who gets site names, stays visible next to the button.
- No mono, not even for addresses or the log.
- Body weight is 500, not 400. Manrope's 400 looks thin on Windows.

## 4. Shape, spacing, elevation

- **Radius:** `--radius: 14px`. Buttons, selects and sidebar rows `rounded-md` (10px), popovers `rounded-lg` (14px), the page and cards `rounded-xl` (18px), switches `rounded-full`.
- **Spacing:** 4px grid. Common steps: 4, 8, 12, 16, 24, 32. Card padding 16–24. Gaps between sections 24–32.
- **Elevation:** flat. Separate surfaces by fill, not by outline; no borders on buttons, cards or fields. Shadows only on floating layers (`.popup`) and the connect button (`.power`), the one raised surface.
- **Density:** desktop utility. Sidebar rows and buttons 32px, list rows 40–44px, hit targets ≥ 28px.
- **Icons:** [Phosphor](https://phosphoricons.com), 16px inline, 18px in the sidebar. `regular` by default, `fill` for the current page and for status.

## 5. Motion

- Default: **150–200 ms, ease-out** for hover, press, open. Exits faster than entries.
- Use CSS transitions for simple hover/fade. Use [motion](https://motion.dev) only for springs, layout or exit animations.
- **Connecting** fills the wire from this PC to the internet, left to right, in 0.5 s. Nothing bounces.
- **Connect pulse:** pressing Connect fades `primary` in from the edges of every monitor and out again, once, over 1.2 s. It starts on the click. It is click-through and never takes focus. This is the one glow in the app.
- Honour `prefers-reduced-motion`: drop movement, keep opacity.
- No decorative looping animation in the main window. A status spinner while checking is fine.

## 6. Layout

- Window: default 960×640, minimum 720×480.
- Modelled on Cloudflare WARP: one calm screen with one job.
- **Sidebar** (176px, left, on the frame): Home, Services, Monitor, Settings. About is a group in Settings. The page is a rounded panel 8px from the window's edges; only its content scrolls.
- **Home:** this PC, the connect button and the internet on one line. Dashed = off, solid cobalt = on, right half dashed amber = watched sites don't load. The one-word status and the Reliable/Fast switch sit under it. No logo or app name (the title bar has both).
- **Notices** (`Notice`) stack at the bottom of Home: icon, what happened, what it means, actions on the right.
- **Mode switch:** Reliable (left, `primary` blue, default) and Fast (right, `fast` yellow `#FACC15`). The track is solid on the selected side and fades toward the other (the one allowed gradient in the app). Fast has a `Lightning` icon; the switch stays on the screen centre line. Yellow text on light backgrounds uses `fast-text` (`#854D0E`). `fast` is for this switch only; warnings stay `warning`.
- **Monitor:** four figures in one row, then a one-minute graph like Task Manager's that fills the rest of the window. `download` (`#3D5AFE`) and `upload` (`#DB2777`) are for this data only; text beside them stays in text colours. Checked for colour blindness on both card colours.
- Service status lives on the Services page. Each setting is one line: label, `Info` if it needs one, control.
- One primary (cobalt) button per view.

---

## 7. Component libraries

We mix libraries and pick **whatever fits the job best**. Code is copied into `src/components/` (shadcn style), so we own it and restyle it with our tokens.

**Before picking:** run the [`pick-ui-library`](https://github.com/emilkowalski/skills) skill (Emil Kowalski's curated picks), then check the map below.

### 7.1 The libraries

| Library | What it is | Use it for |
|---|---|---|
| [shadcn/ui](https://ui.shadcn.com) | Copy-in components built on Tailwind, on top of Radix or Base UI. Our base layer and the conventions we follow (`components.json`, `cn()`, cva variants). | Default starting point for buttons, inputs, cards, tabs, switches, tables. |
| [Base UI](https://base-ui.com) | Unstyled, accessible primitives from the Radix/MUI/Floating UI people. | **Preferred** headless primitive for new dialogs, popovers, menus, selects, sliders. Emil's pick. |
| [Radix Primitives](https://www.radix-ui.com/primitives) | Unstyled, accessible primitives. Many shadcn components use it. | Keep it where a shadcn component already uses it. Don't rewrite working Radix components to Base UI just to switch. |
| [Sonner](https://sonner.emilkowal.ski) | Toasts. | All toasts: "Bypass on", "Strategy found", errors. |
| [Vaul](https://vaul.emilkowal.ski) | Drawer / bottom sheet. | Side or bottom sheets (e.g. service details). Check it's still maintained before adding; Base UI or shadcn Sheet are fallbacks. |
| [cmdk](https://cmdk.paco.me) | Command palette. | `Ctrl+K` palette: toggle bypass, jump to a service, run a check. |
| [NumberFlow](https://number-flow.barvian.me) | Animated numbers. | Latency (ms), counters, speeds. Pair with `tabular-nums`. |
| [Magic UI](https://magicui.design) | Animated, marketing-style components (shadcn registry). | Sparingly: first-run wizard, empty states, maybe the website. Not the main window. |
| [Aceternity UI](https://ui.aceternity.com) | Flashy animated sections and effects. | The marketing website only. Too loud for the app. |
| [Rare UI](https://www.rareui.com) | Unusual animated React components (Motion + Tailwind, shadcn registry). | One-off delight moments. **Check licence first:** rareui.com asks for visible credit in projects that ship its components. There's also an unrelated "RareUI" at rareui.in; confirm which one we mean. |
| Beautiful UI | Couldn't confidently identify which library this refers to. | **TODO:** add the link and its role. |
| [21st.dev](https://21st.dev) | Community marketplace / registry of shadcn-compatible components. | Searching for a ready component before building one. Review the code: quality varies. |

### 7.2 Library map (what to use for what)

| Need | Use |
|---|---|
| Button, input, card, tabs, switch, badge, table | shadcn/ui |
| Dialog, popover, select, switch, dropdown menu, tooltip, slider | Base UI, wrapped in `src/components/ui/`. The app's CSP blocks inline styles, so `main.tsx` turns off Base UI's |
| Toast | Sonner |
| Drawer / sheet | Vaul, or shadcn Sheet |
| Command palette | cmdk |
| Animated numbers | NumberFlow |
| Spring, layout, exit animation | motion |
| Long lists (logs) | Virtuoso |
| Live charts (latency over time) | Liveline; static charts: recharts. The Monitor graph is plain SVG, as Liveline can't fill the area under two lines |
| Shared state | zustand |
| Class names / variants | `cn()` (clsx + tailwind-merge); add cva when a component needs variants |
| Icons | @phosphor-icons/react |
| Wizard / empty state flourish | Magic UI or Rare UI, restyled to our tokens |
| Website hero effects | Aceternity UI / Magic UI |

### 7.3 Rules when pulling in a component

1. **Restyle to our tokens.** Replace any hard-coded colours, fonts, radii and shadows with ours. A pulled-in component must look like it was always here.
2. **Keep accessibility.** Don't strip ARIA, focus handling or keyboard support. Base UI and Radix handle this; hand-rolled `<div>` menus aren't allowed.
3. **Calm over clever.** The app is a utility. Glows, gradients, particles, gradient text and looping effects belong on the website, if anywhere.
4. **One library per job.** Once a job has a library (e.g. Sonner for toasts), don't add a second one for it.
5. **Check the licence** of anything copied from a registry before it ships.
