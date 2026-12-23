import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { cn, focusRing } from "@/lib/utils";
import { savedTheme, setTheme, type Theme } from "@/lib/theme";
import { version } from "../../package.json";

type Props = {
  fast: boolean;
  setFast: (value: boolean) => void;
  secureDns: boolean;
  setSecureDns: (value: boolean) => void;
  method: string;
  setMethod: (value: string) => void;
  autoConnect: boolean;
  setAutoConnect: (value: boolean) => void;
  checkUpdates: boolean;
  setCheckUpdates: (value: boolean) => void;
  update: string | null;
  updateError: string;
  log: string[];
  on: boolean;
};

/** Index 0 is Automatic; the rest match METHODS in proxy.rs. */
export const METHODS = ["Automatic", "Split TLS records", "Split packets", "Out of order"];

const control = `shrink-0 ${focusRing}`;
const select = `${control} h-9 rounded-lg border border-input bg-card px-3 text-sm`;
const checkbox = `${control} size-5 accent-primary`;

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mt-6">
      <h2 className="text-sm font-semibold">{title}</h2>
      <div className="mt-2 divide-y rounded-xl border bg-card">{children}</div>
    </section>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="flex items-center justify-between gap-4 px-4 py-3">
      <span>
        <span className="block text-sm">{label}</span>
        {hint && <span className="mt-0.5 block text-xs text-muted-foreground">{hint}</span>}
      </span>
      {children}
    </label>
  );
}

function Fixed({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex justify-between gap-4 px-4 py-3 text-sm">
      <dt className="shrink-0">{label}</dt>
      <dd className="select-text text-right text-muted-foreground">{value}</dd>
    </div>
  );
}

export function Settings({ fast, setFast, secureDns, setSecureDns, method, setMethod, autoConnect, setAutoConnect, checkUpdates, setCheckUpdates, update, updateError, log, on }: Props) {
  const [theme, setThemeState] = useState<Theme>(savedTheme);
  const [autostart, setAutostart] = useState(false);
  const [port, setPort] = useState<number | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    invoke<boolean>("autostart").then(setAutostart, (e) => setError(String(e)));
  }, []);

  // The proxy may start while this page is open, from the tray menu.
  useEffect(() => {
    invoke<number | null>("proxy_port").then(setPort, (e) => setError(String(e)));
  }, [on]);

  function changeAutostart(on: boolean) {
    setError("");
    invoke("set_autostart", { on }).then(
      () => setAutostart(on),
      (e) => setError(String(e)),
    );
  }

  return (
    <div className="w-full max-w-xl">
      <h1 className="text-xl font-semibold tracking-tight">Settings</h1>
      {error && (
        <p role="alert" className="mt-2 text-sm text-destructive-text">
          {error}
        </p>
      )}

      <Group title="General">
        <Row label="Theme">
          <select
            value={theme}
            onChange={(e) => {
              const next = e.target.value as Theme;
              setThemeState(next);
              setTheme(next);
            }}
            className={select}
          >
            <option value="system">Follow Windows</option>
            <option value="light">Light</option>
            <option value="dark">Dark</option>
          </select>
        </Row>
        <Row label="Start with Windows" hint="Starts NetEvade in the tray when you sign in.">
          <input type="checkbox" checked={autostart} onChange={(e) => changeAutostart(e.target.checked)} className={checkbox} />
        </Row>
        <Row label="Connect on launch" hint="Presses Connect for you when the app opens.">
          <input type="checkbox" checked={autoConnect} onChange={(e) => setAutoConnect(e.target.checked)} className={checkbox} />
        </Row>
        <Row label="Check for updates" hint="Asks GitHub when NetEvade opens, then once a day. GitHub sees your IP address, as it does when you visit it. Nothing is downloaded.">
          <input type="checkbox" checked={checkUpdates} onChange={(e) => setCheckUpdates(e.target.checked)} className={checkbox} />
        </Row>
        {checkUpdates && (
          <div className="flex items-center justify-between gap-4 px-4 py-3 text-sm">
            <p role="status" className={cn(!update && "text-muted-foreground")}>
              {update ? `NetEvade ${update} is out.` : updateError ? `${updateError} It tries again within the hour.` : update === "" ? "You have the latest version." : "Checking…"}
            </p>
            {update && (
              <button
                type="button"
                onClick={() => invoke("open_releases").catch((e) => setError(String(e)))}
                className={`${control} h-9 rounded-lg border border-primary px-4 text-primary-strong hover:bg-accent`}
              >
                Open download page
              </button>
            )}
          </div>
        )}
      </Group>

      <Group title="Connection">
        <Row label="Mode" hint="Applies to new connections.">
          <select value={fast ? "fast" : "reliable"} onChange={(e) => setFast(e.target.value === "fast")} className={select}>
            <option value="reliable">Reliable</option>
            <option value="fast">Fast</option>
          </select>
        </Row>
        <Row label="Method" hint="Automatic tries each on a site until one gets through, and remembers it until you quit or change networks.">
          <select value={method} onChange={(e) => setMethod(e.target.value)} className={select}>
            {METHODS.map((name, index) => (
              <option key={name} value={index}>
                {name}
              </option>
            ))}
          </select>
        </Row>
        <Row
          label="Secure DNS"
          hint="For networks that give out wrong addresses. Names of sites you visit are sent, encrypted, to Cloudflare (Google if Cloudflare can't be reached) instead of your network's DNS."
        >
          <input type="checkbox" checked={secureDns} onChange={(e) => setSecureDns(e.target.checked)} className={checkbox} />
        </Row>
      </Group>

      <Group title="Fixed (can't be changed)">
        <dl className="divide-y">
          <Fixed label="Local proxy" value={port ? `127.0.0.1:${port}` : "Starts when you connect"} />
          <Fixed label="Covers" value="HTTPS in apps that use the Windows proxy" />
          <Fixed label="Not covered" value="Steam downloads and sign-in, games and voice chat" />
          <Fixed label="Secure DNS provider" value="Cloudflare (1.1.1.1), then Google (8.8.8.8)" />
          <Fixed label="Administrator rights" value="Not needed" />
          <Fixed label="Telemetry" value="None" />
          <Fixed label="Version" value={version} />
        </dl>
      </Group>

      <details className="mt-6">
        <summary className={`${focusRing} cursor-pointer rounded-lg text-sm font-semibold`}>Activity log</summary>
        <p className="mt-2 text-xs text-muted-foreground">Newest first. Cleared when you quit.</p>
        <div className="mt-2 overflow-hidden rounded-xl border bg-card">
          <pre className="max-h-64 overflow-auto p-4 font-mono text-[13px] whitespace-pre-wrap select-text">{log.join("\n") || "Nothing yet."}</pre>
        </div>
      </details>
    </div>
  );
}
