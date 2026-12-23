import { useState, type Dispatch, type FormEvent, type SetStateAction } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, CheckCircle, Circle, CircleNotch, Copy, GlobeSimple, Lock, Plus, Wall, X, XCircle } from "@phosphor-icons/react";
import { cn, focusRing } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Info } from "@/components/ui/info";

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
  checking: { icon: CircleNotch, label: "Checking…", color: "text-info-text" },
  works: { icon: CheckCircle, label: "Works", color: "text-success-text" },
  name: { icon: Lock, label: "Blocked by name", color: "text-warning-text" },
  dns: { icon: GlobeSimple, label: "DNS problem", color: "text-warning-text" },
  address: { icon: Wall, label: "Blocked by address", color: "text-destructive-text" },
  failed: { icon: XCircle, label: "Couldn't reach", color: "text-destructive-text" },
  shape: { icon: Lock, label: "Blocked by type", color: "text-warning-text" },
  blocked: { icon: Wall, label: "Blocked", color: "text-destructive-text" },
  silent: { icon: XCircle, label: "No answer", color: "text-destructive-text" },
};

type Hints = Partial<Record<Verdict, string>>;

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

function Row({ name, state, remove }: { name: string; state?: Verdict | "checking"; remove?: () => void }) {
  const status = state && STATUS[state];
  const Icon = status?.icon ?? Circle;
  return (
    <li className="flex h-10 min-w-0 items-center gap-2.5 rounded-lg pr-1 pl-3 text-[13px]">
      <Icon
        className={cn("size-4 shrink-0", status?.color ?? "text-control", state === "checking" && "animate-spin motion-reduce:animate-none")}
        weight={state && state !== "checking" ? "fill" : "regular"}
        aria-hidden
      />
      <span className="min-w-0 flex-1 truncate" title={name}>
        {name}
      </span>
      <span className={cn("shrink-0 pr-2 text-xs", !status ? "sr-only" : state === "works" || state === "checking" ? "text-muted-foreground" : status.color)}>
        {status?.label ?? "Not checked"}
      </span>
      {remove && (
        <button
          type="button"
          aria-label={`Remove ${name}`}
          onClick={remove}
          className={cn(
            "grid size-8 shrink-0 cursor-default place-items-center rounded-md text-muted-foreground transition-colors duration-150 hover:bg-secondary hover:text-foreground",
            focusRing,
          )}
        >
          <X className="size-3.5" aria-hidden />
        </button>
      )}
    </li>
  );
}

/** Says what each kind of problem means once, however many rows have it. */
function Problems({ states, hints }: { states: Results[string][]; hints: Hints }) {
  const found = (Object.keys(hints) as Verdict[]).filter((verdict) => states.includes(verdict));
  if (!found.length) return null;
  return (
    <dl className="mt-1 grid gap-1.5 border-t px-3 pt-3 pb-2.5 text-xs">
      {found.map((verdict) => (
        <div key={verdict}>
          <dt className={cn("inline font-semibold", STATUS[verdict].color)}>{STATUS[verdict].label}:</dt>{" "}
          <dd className="inline text-muted-foreground">{hints[verdict]}</dd>
        </div>
      ))}
    </dl>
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

  const hints: Hints = {
    name: "NetEvade gets past this when connected.",
    dns: secureDns ? "Secure DNS takes care of this when connected." : "Turn on Secure DNS in Settings.",
    address: "NetEvade can't get past this. A VPN may help.",
    failed: "The site may be down, or you're offline.",
  };

  const udpHints: Hints = {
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

  const card = "mt-2 rounded-xl bg-card p-1";
  const list = "grid min-[800px]:grid-cols-2 min-[800px]:gap-x-1";

  return (
    <div className="w-full max-w-2xl py-4">
      <div className="flex h-8 items-center gap-1.5">
        <h1 className="text-xl font-semibold tracking-tight">Services</h1>
        <Info label="How checks work">
          <p>Each site is tried from your network. If that fails, its name is also looked up with Cloudflare, or Google.</p>
          <p className="mt-2">Check all also sends a few small packets to Discord, Google, Cloudflare and two Minecraft servers.</p>
        </Info>
        <Button variant="ghost" disabled={busy} onClick={copy} className="ml-auto">
          {copied ? <Check className="size-4" aria-hidden /> : <Copy className="size-4" aria-hidden />}
          Copy report
        </Button>
        <Button
          variant="primary"
          disabled={busy}
          onClick={() => {
            setError("");
            setCopied(false);
            hosts.forEach(run);
            runUdp();
          }}
        >
          {busy ? "Checking…" : "Check all"}
        </Button>
      </div>
      <p role="status" className={cn("text-xs text-muted-foreground", copied && "mt-2")}>
        {copied && "Copied: check results, settings and the activity log, including any sites you added."}
      </p>
      {error && (
        <p role="alert" className="mt-2 text-[13px] text-destructive-text">
          {error}
        </p>
      )}

      <form onSubmit={submit} className="mt-4 flex h-10 items-center gap-2.5 rounded-xl bg-card pr-1 pl-4 outline-ring focus-within:outline-2">
        <Plus className="size-4 shrink-0 text-muted-foreground" aria-hidden />
        <input
          value={site}
          onChange={(e) => setSite(e.target.value)}
          aria-label="Site to check"
          placeholder="Add a site, like example.com"
          className="h-full min-w-0 flex-1 text-[13px] outline-none select-text placeholder:text-muted-foreground"
        />
        {site.trim() && <Button type="submit">Add</Button>}
      </form>

      <div className={card}>
        <ul aria-label="Sites" aria-live="polite" className={list}>
          {hosts.map((host) => (
            <Row
              key={host}
              name={SERVICES[host] ?? host}
              state={checks[host]}
              remove={host in SERVICES ? undefined : () => setSites((s) => s.filter((h) => h !== host))}
            />
          ))}
        </ul>
        <Problems states={hosts.map((host) => checks[host])} hints={hints} />
      </div>

      <div className="mt-6 flex items-center gap-1.5">
        <h2 className="text-[13px] font-semibold">Games and voice</h2>
        <Info label="About games and voice">Tested only. This traffic doesn't go through NetEvade yet.</Info>
      </div>
      <div className={card}>
        <ul aria-label="Games and voice" aria-live="polite" className={list}>
          {Object.entries(UDP).map(([key, name]) => (
            <Row key={key} name={name} state={checks[key]} />
          ))}
        </ul>
        <Problems states={Object.keys(UDP).map((key) => checks[key])} hints={udpHints} />
      </div>
    </div>
  );
}
