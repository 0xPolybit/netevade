import { useState, type Dispatch, type FormEvent, type SetStateAction } from "react";
import { invoke } from "@tauri-apps/api/core";
import { BrickWall, CircleCheck, CircleX, Globe, LoaderCircle, Lock, X } from "lucide-react";
import { cn, focusRing } from "@/lib/utils";

export type Verdict = "works" | "name" | "dns" | "address" | "failed" | "shape" | "blocked" | "silent";
export type Results = Record<string, Verdict | "checking">;

export const SERVICES: Record<string, string> = {
  "www.youtube.com": "YouTube",
  "www.twitch.tv": "Twitch",
  "discord.com": "Discord",
  "store.steampowered.com": "Steam",
  "www.gog.com": "GOG",
  "www.epicgames.com": "Epic Games",
  "www.roblox.com": "Roblox",
  "www.instagram.com": "Instagram",
  "www.tiktok.com": "TikTok",
  "x.com": "X",
  "www.reddit.com": "Reddit",
  "open.spotify.com": "Spotify",
  "github.com": "GitHub",
};

/** Not carried by NetEvade, only tested. Keys match udp.rs. */
export const UDP: Record<string, string> = {
  discord: "Discord voice",
  calls: "Browser calls (WebRTC)",
  minecraft: "Minecraft Bedrock",
};

/** Tried ahead of a Discord call that got no answer; the results go in the report. */
export const DECOYS: Record<string, string> = {
  bytes: "Discord voice after two single bytes",
  stun: "Discord voice after a STUN packet",
  quic: "Discord voice after a QUIC packet",
};

export const STATUS = {
  checking: { icon: LoaderCircle, label: "Checking…", color: "text-info-text" },
  works: { icon: CircleCheck, label: "Works", color: "text-success-text" },
  name: { icon: Lock, label: "Blocked by name", color: "text-warning-text" },
  dns: { icon: Globe, label: "DNS problem", color: "text-warning-text" },
  address: { icon: BrickWall, label: "Blocked by address", color: "text-destructive-text" },
  failed: { icon: CircleX, label: "Couldn't reach", color: "text-destructive-text" },
  shape: { icon: Lock, label: "Blocked by type", color: "text-warning-text" },
  blocked: { icon: BrickWall, label: "Blocked", color: "text-destructive-text" },
  silent: { icon: CircleX, label: "No answer", color: "text-destructive-text" },
};

const button = `h-9 rounded-lg px-4 text-sm transition-colors disabled:pointer-events-none disabled:opacity-60 ${focusRing}`;

export function check(host: string, setChecks: Props["setChecks"]) {
  setChecks((c) => ({ ...c, [host]: "checking" }));
  return invoke<Verdict>("check_site", { host }).then(
    (verdict) => setChecks((c) => ({ ...c, [host]: verdict })),
    (e) => {
      setChecks(({ [host]: _, ...rest }) => rest);
      throw e;
    },
  );
}

function Status({ state }: { state?: Verdict | "checking" }) {
  if (!state) return <span className="text-sm text-muted-foreground">Not checked</span>;
  const status = STATUS[state];
  return (
    <span className={cn("flex shrink-0 items-center gap-1.5 text-sm", status.color)}>
      <status.icon className={cn("size-4", state === "checking" && "animate-spin motion-reduce:animate-none")} aria-hidden />
      {status.label}
    </span>
  );
}

/** The user's own sites, newest first. */
export function savedSites(): string[] {
  try {
    const list: unknown = JSON.parse(localStorage.getItem("sites") ?? "[]");
    return Array.isArray(list) ? list.filter((h): h is string => typeof h === "string") : [];
  } catch {
    return [];
  }
}

type Props = {
  sites: string[];
  setSites: Dispatch<SetStateAction<string[]>>;
  checks: Results;
  setChecks: Dispatch<SetStateAction<Results>>;
  secureDns: boolean;
  report: () => string;
};

export function Services({ sites, setSites, checks, setChecks, secureDns, report }: Props) {
  const [site, setSite] = useState("");
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);
  const busy = Object.values(checks).includes("checking");
  const hosts = [...sites, ...Object.keys(SERVICES)];

  const hints: Partial<Record<Verdict, string>> = {
    name: "NetEvade gets past this when connected.",
    dns: secureDns ? "Secure DNS takes care of this when connected." : "Turn on Secure DNS in Settings.",
    address: "NetEvade can't get past this. A VPN may help.",
    failed: "The site may be down, or you're offline.",
  };

  const udpHints: Partial<Record<Verdict, string>> = {
    failed: "Couldn't get Discord's list of voice servers.",
    shape: Object.keys(DECOYS).some((key) => checks[key] === "works")
      ? "This network drops Discord calls, but a test got one past it. NetEvade can't do that for real calls yet. Copy report has the details."
      : "This network picks out Discord calls and drops them. NetEvade can't get past that yet.",
    blocked: "Other game and voice traffic gets through, so its servers or ports are blocked. A VPN may help.",
    silent: "This network may block all game and voice traffic, or you're offline. A VPN may help.",
  };

  function runUdp() {
    const all = (state: Verdict | "checking") => Object.fromEntries(Object.keys(UDP).map((key) => [key, state]));
    setChecks((c) => ({ ...Object.fromEntries(Object.entries(c).filter(([key]) => !(key in DECOYS))), ...all("checking") }));
    invoke<[string, Verdict][]>("check_udp").then(
      (verdicts) => setChecks((c) => ({ ...c, ...Object.fromEntries(verdicts) })),
      (e) => {
        setChecks((c) => Object.fromEntries(Object.entries(c).filter(([key]) => !(key in UDP))));
        setError(String(e));
      },
    );
  }

  const run = (host: string) => check(host, setChecks).catch((e) => setError(String(e)));

  // Saved only once the check has accepted it as a site name.
  const add = (host: string) =>
    check(host, setChecks).then(
      () => host in SERVICES || setSites((s) => [host, ...s.filter((h) => h !== host)]),
      (e) => setError(String(e)),
    );

  function copy() {
    setError("");
    navigator.clipboard.writeText(report()).then(
      () => setCopied(true),
      () => setError("Couldn't copy the report."),
    );
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    setError("");
    const text = site.trim();
    try {
      // Accepts a bare name or a pasted link.
      add(new URL(text.includes("://") ? text : `https://${text}`).hostname);
      setSite("");
    } catch {
      setError("That doesn't look like a site name.");
    }
  }

  return (
    <div className="w-full max-w-xl">
      <div className="flex items-center gap-2">
        <h1 className="mr-auto text-xl font-semibold tracking-tight">Services</h1>
        <button type="button" disabled={busy} onClick={copy} className={cn(button, "border bg-card hover:bg-muted")}>
          Copy report
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            setError("");
            setCopied(false);
            hosts.forEach(run);
            runUdp();
          }}
          className={cn(button, "bg-primary text-primary-foreground hover:bg-primary/90")}
        >
          {busy ? "Checking…" : "Check all"}
        </button>
      </div>
      <p className="mt-2 text-sm text-muted-foreground">
        Sites you add are saved. A check connects to each site from your network. If that fails, its name is also looked up with Cloudflare, or Google.
      </p>

      <form onSubmit={submit} className="mt-4 flex gap-2">
        <input
          value={site}
          onChange={(e) => setSite(e.target.value)}
          aria-label="Site to check"
          placeholder="Add a site, like example.com"
          className={cn("h-9 min-w-0 flex-1 rounded-lg border border-input bg-card px-3 text-sm select-text", focusRing)}
        />
        <button type="submit" disabled={!site.trim()} className={cn(button, "border bg-card hover:bg-muted")}>
          Add
        </button>
      </form>
      <p role="status" className={cn("text-sm text-muted-foreground", copied && "mt-2")}>
        {copied && "Copied: check results, settings and the activity log, including any sites you added."}
      </p>
      {error && (
        <p role="alert" className="mt-2 text-sm text-destructive-text">
          {error}
        </p>
      )}

      <ul aria-live="polite" className="mt-4 divide-y rounded-xl border bg-card">
        {hosts.map((host) => {
          const state = checks[host];
          const hint = state && state !== "checking" && hints[state];
          return (
            <li key={host} className="flex min-h-11 items-center justify-between gap-4 px-4 py-2.5">
              <span className="min-w-0">
                <span className="block truncate text-sm">{SERVICES[host] ?? host}</span>
                {hint && <span className="mt-0.5 block text-xs text-muted-foreground">{hint}</span>}
              </span>
              <span className="flex shrink-0 items-center gap-3">
                <Status state={state} />
                {!(host in SERVICES) && (
                  <button
                    type="button"
                    aria-label={`Remove ${host}`}
                    onClick={() => setSites((s) => s.filter((h) => h !== host))}
                    className={cn("grid size-8 place-items-center rounded-lg text-muted-foreground transition-colors hover:bg-muted", focusRing)}
                  >
                    <X className="size-4" aria-hidden />
                  </button>
                )}
              </span>
            </li>
          );
        })}
      </ul>

      <h2 className="mt-6 text-sm font-semibold">Games and voice</h2>
      <p className="mt-2 text-sm text-muted-foreground">
        Tested only: this traffic doesn't go through NetEvade. Check all sends a few small packets to Discord, Google, Cloudflare and two Minecraft servers.
      </p>
      <ul aria-live="polite" className="mt-2 divide-y rounded-xl border bg-card">
        {Object.entries(UDP).map(([key, name]) => {
          const state = checks[key];
          const hint = state && state !== "checking" && udpHints[state];
          return (
            <li key={key} className="flex min-h-11 items-center justify-between gap-4 px-4 py-2.5">
              <span className="min-w-0">
                <span className="block text-sm">{name}</span>
                {hint && <span className="mt-0.5 block text-xs text-muted-foreground">{hint}</span>}
              </span>
              <Status state={state} />
            </li>
          );
        })}
      </ul>
    </div>
  );
}
