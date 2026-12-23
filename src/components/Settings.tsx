import { useEffect, useId, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CaretRight } from "@phosphor-icons/react";
import { cn, focusRing } from "@/lib/utils";
import { savedTheme, setTheme, type Theme } from "@/lib/theme";
import { Button } from "@/components/ui/button";
import { Info } from "@/components/ui/info";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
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

const THEMES = { system: "Follow Windows", light: "Light", dark: "Dark" };
const MODES = { reliable: "Reliable", fast: "Fast" };

const row = "flex min-h-11 items-center gap-4 px-4 py-1.5 text-[13px]";

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mt-6">
      <h2 className="text-[13px] font-semibold">{title}</h2>
      <div className="mt-2 rounded-xl bg-card py-1">{children}</div>
    </section>
  );
}

/** `more` is for what doesn't fit in a few words. The control takes its name from the label. */
function Row({ label, more, children }: { label: string; more?: string; children: (labelId: string) => ReactNode }) {
  const id = useId();
  return (
    <div className={row}>
      <div className="mr-auto flex items-center gap-1">
        <span id={id}>{label}</span>
        {more && <Info label={`About ${label}`}>{more}</Info>}
      </div>
      {children(id)}
    </div>
  );
}

function Fixed({ label, value }: { label: string; value: string }) {
  return (
    <div className={cn(row, "justify-between")}>
      <dt className="shrink-0">{label}</dt>
      <dd className="text-right text-muted-foreground select-text">{value}</dd>
    </div>
  );
}

export function Settings({
  fast,
  setFast,
  secureDns,
  setSecureDns,
  method,
  setMethod,
  autoConnect,
  setAutoConnect,
  checkUpdates,
  setCheckUpdates,
  update,
  updateError,
  log,
  on,
}: Props) {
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
    <div className="w-full max-w-2xl py-4">
      <h1 className="text-xl leading-8 font-semibold tracking-tight">Settings</h1>
      {error && (
        <p role="alert" className="mt-2 text-[13px] text-destructive-text">
          {error}
        </p>
      )}

      <Group title="General">
        <Row label="Theme">
          {(id) => (
            <Select
              aria-labelledby={id}
              value={theme}
              onChange={(next: Theme) => {
                setThemeState(next);
                setTheme(next);
              }}
              options={THEMES}
            />
          )}
        </Row>
        <Row label="Start with Windows" more="Starts NetEvade in the tray when you sign in.">
          {(id) => <Switch aria-labelledby={id} checked={autostart} onCheckedChange={changeAutostart} />}
        </Row>
        <Row label="Connect on launch">{(id) => <Switch aria-labelledby={id} checked={autoConnect} onCheckedChange={setAutoConnect} />}</Row>
        <Row
          label="Check GitHub for updates"
          more="Asks GitHub when NetEvade opens, then once a day. GitHub sees your IP address, as it does when you visit it. Nothing is downloaded."
        >
          {(id) => <Switch aria-labelledby={id} checked={checkUpdates} onCheckedChange={setCheckUpdates} />}
        </Row>
        {checkUpdates && (
          <div className={cn(row, "justify-between")}>
            <p role="status" className={cn(!update && "text-muted-foreground")}>
              {update
                ? `NetEvade ${update} is out`
                : updateError
                  ? `${updateError} It tries again within the hour.`
                  : update === ""
                    ? "You have the latest version"
                    : "Checking…"}
            </p>
            {update && <Button onClick={() => invoke("open_releases").catch((e) => setError(String(e)))}>Open download page</Button>}
          </div>
        )}
      </Group>

      <Group title="Connection">
        <Row
          label="Mode"
          more="Reliable pauses briefly as each connection opens, which gets past more filters. Fast skips the pauses. Download speed is the same. Applies to new connections."
        >
          {(id) => <Select aria-labelledby={id} value={fast ? "fast" : "reliable"} onChange={(next: keyof typeof MODES) => setFast(next === "fast")} options={MODES} />}
        </Row>
        <Row label="Method" more="Automatic tries each on a site until one gets through, and remembers it until you quit or change networks.">
          {(id) => <Select aria-labelledby={id} value={method} onChange={setMethod} options={Object.fromEntries(METHODS.map((name, index) => [String(index), name]))} />}
        </Row>
        <Row
          label="Secure DNS"
          more="For networks that give out wrong addresses. Names of sites you visit are sent, encrypted, to Cloudflare (Google if Cloudflare can't be reached) instead of your network's DNS."
        >
          {(id) => <Switch aria-labelledby={id} checked={secureDns} onCheckedChange={setSecureDns} />}
        </Row>
      </Group>

      <Group title="About">
        <dl>
          <Fixed label="Version" value={version} />
          <Fixed label="Local proxy" value={port ? `127.0.0.1:${port}` : "Starts when you connect"} />
          <Fixed label="Covers" value="HTTPS in apps that use the Windows proxy" />
          <Fixed label="Not covered" value="Steam downloads and sign-in, games and voice chat" />
          <Fixed label="Secure DNS provider" value="Cloudflare (1.1.1.1), then Google (8.8.8.8)" />
          <Fixed label="Administrator rights" value="Not needed" />
          <Fixed label="Telemetry" value="None" />
        </dl>
      </Group>

      <details className="group mt-2 rounded-xl bg-card">
        <summary className={cn(row, "cursor-default list-none justify-between rounded-xl", focusRing)}>
          Activity log
          <CaretRight className="size-3.5 text-muted-foreground transition-transform duration-150 group-open:rotate-90 motion-reduce:transition-none" aria-hidden />
        </summary>
        <pre className="max-h-64 overflow-auto px-4 pb-3 font-sans text-xs leading-5 whitespace-pre-wrap text-muted-foreground tabular-nums select-text">
          {log.join("\n") || "Nothing yet. Cleared when you quit."}
        </pre>
      </details>
    </div>
  );
}
