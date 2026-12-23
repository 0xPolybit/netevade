import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ChartLine, CircleNotch, GearSix, Globe, House, Laptop, Lightning, Power, SquaresFour } from "@phosphor-icons/react";
import { cn, focusRing } from "@/lib/utils";
import { check, DECOYS, savedSites, Services, SERVICES, STATUS, UDP, type Results } from "@/components/Services";
import { Monitor } from "@/components/Monitor";
import { Notice } from "@/components/Notice";
import { METHODS, Settings as SettingsPage } from "@/components/Settings";
import { Button } from "@/components/ui/button";
import { Info } from "@/components/ui/info";
import { version } from "../package.json";

const PAGES = [
  { name: "Home", icon: House },
  { name: "Services", icon: SquaresFour },
  { name: "Monitor", icon: ChartLine },
  { name: "Settings", icon: GearSix },
];

// Effects run twice in development; connect only once per launch.
let launched = false;
// Look for DNS blocking once per launch and network.
let scanned = false;
// Watched while connected if the user hasn't saved any sites of their own.
const WATCHED = ["www.youtube.com", "discord.com", "store.steampowered.com"];
// Matches the cap in check.rs.
const WATCH_LIMIT = 20;

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
// When GitHub last said which version is newest.
let lastLook = 0;

const LOGIN = "This network wants you to sign in first.";

const loginPage = () => invoke<boolean>("login_page").catch(() => false);

const notify = (message: string) => invoke("notify", { message }).catch(console.error);

/** Half of the line from this PC to the internet. It fills from left to right on connecting. */
function Wire({ on, broken, late }: { on: boolean; broken?: boolean; late?: boolean }) {
  return (
    <span className={cn("relative h-0.5 w-16 min-[860px]:w-24", broken ? "text-warning" : "text-control")}>
      <span className="absolute inset-0 bg-[repeating-linear-gradient(90deg,currentColor_0_4px,transparent_4px_8px)]" />
      <span
        className={cn(
          "absolute inset-0 origin-left bg-primary transition-transform duration-300 ease-out motion-reduce:transition-none",
          on && !broken ? "scale-x-100" : "scale-x-0",
          on && late && "delay-200",
        )}
      />
    </span>
  );
}

function App() {
  const [page, setPage] = useState(PAGES[0]);
  const [on, setOn] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  // Held here so results survive switching pages.
  const [checks, setChecks] = useState<Results>({});
  const [dnsDown, setDnsDown] = useState(false);
  const [sites, setSites] = useState(savedSites);
  useEffect(() => localStorage.setItem("sites", JSON.stringify(sites)), [sites]);
  const [failing, setFailing] = useState<string[]>([]);
  // The network shows a sign-in page instead of letting traffic through.
  const [login, setLogin] = useState(false);
  // Counts moves to another network, to run the checks again.
  const [moves, setMoves] = useState(0);
  // In memory only, so the names of sites never reach the disk.
  const [log, setLog] = useState<string[]>([]);
  const record = (text: string) => setLog((l) => [`${new Date().toLocaleTimeString()}  ${text}`, ...l].slice(0, 200));

  const logged = useRef<Results>({});
  useEffect(() => {
    for (const [host, verdict] of Object.entries(checks))
      if (verdict !== "checking" && logged.current[host] !== verdict) record(`Check ${UDP[host] ?? DECOYS[host] ?? host}: ${STATUS[verdict].label}`);
    logged.current = checks;
  }, [checks]);

  useEffect(() => {
    if (dnsDown) record("Secure DNS can't be reached");
  }, [dnsDown]);
  const [declined, setDeclined] = useState(false);
  const poisoned = Object.keys(checks).find((host) => checks[host] === "dns");

  const [fast, setFast] = useState(() => localStorage.getItem("fast") === "1");
  const [secureDns, setSecureDns] = useState(() => localStorage.getItem("secureDns") === "1");

  // "0" is Automatic; the rest match METHODS in proxy.rs.
  const [method, setMethod] = useState(() => localStorage.getItem("method") ?? "0");

  const [autoConnect, setAutoConnect] = useState(() => localStorage.getItem("autoConnect") === "1");

  // Off by default, as it contacts GitHub.
  const [checkUpdates, setCheckUpdates] = useState(() => localStorage.getItem("checkUpdates") === "1");
  // A version, "" if there is nothing newer, null until GitHub has answered.
  const [update, setUpdate] = useState<string | null>(null);
  const [updateError, setUpdateError] = useState("");
  const [skipped, setSkipped] = useState(() => localStorage.getItem("skippedUpdate"));

  // Also on connecting, which may be what makes GitHub reachable.
  useEffect(() => {
    localStorage.setItem("checkUpdates", checkUpdates ? "1" : "0");
    if (!checkUpdates) {
      lastLook = 0;
      setUpdate(null);
      setUpdateError("");
      return;
    }
    let live = true;
    const look = () => {
      if (Date.now() - lastLook < DAY) return;
      invoke<string | null>("check_update").then(
        (version) => {
          if (!live) return;
          lastLook = Date.now();
          setUpdate(version ?? "");
          setUpdateError("");
        },
        (e) => live && setUpdateError(String(e)),
      );
    };
    look();
    const timer = setInterval(look, HOUR);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [checkUpdates, on]);

  function skipUpdate() {
    localStorage.setItem("skippedUpdate", update ?? "");
    setSkipped(update);
  }

  useEffect(() => {
    localStorage.setItem("autoConnect", autoConnect ? "1" : "0");
  }, [autoConnect]);

  useEffect(() => {
    localStorage.setItem("fast", fast ? "1" : "0");
    localStorage.setItem("secureDns", secureDns ? "1" : "0");
    localStorage.setItem("method", method);
    invoke("set_options", { fast, secureDns, method: Number(method) }).catch((e) => setError(String(e)));
  }, [fast, secureDns, method]);

  useEffect(() => {
    setDnsDown(false);
    if (!on || !secureDns) return;
    let live = true;
    const probe = () => invoke<boolean>("secure_dns_ok").then((ok) => live && setDnsDown(!ok), console.error);
    probe();
    const timer = setInterval(probe, 30_000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [on, secureDns, moves]);

  useEffect(() => {
    setFailing([]);
    setLogin(false);
    if (!on) return;
    let live = true;
    const hosts = sites.length ? sites.slice(0, WATCH_LIMIT) : WATCHED;
    let failed = false;
    let last = "";
    const probe = () =>
      invoke<string[]>("failing_sites", { hosts }).then(async (list) => {
        const signIn = list.length === hosts.length && (await loginPage());
        if (!live) return;
        setFailing(list);
        setLogin(signIn);
        // Only on a change, not on every round.
        const result = signIn ? LOGIN : list.length ? `Can't load ${list.join(", ")}` : `Loaded all ${hosts.length} watched sites`;
        if (result !== last) record(result);
        last = result;
        if (list.length && !failed) notify(signIn ? LOGIN : `Can't load ${list.map((h) => SERVICES[h] ?? h).join(", ")}.`);
        if (!list.length && failed) notify("Your sites load again.");
        failed = list.length > 0;
        // A sign-in page answers for every site, which would look like DNS blocking.
        if (!signIn) scan();
      }, console.error);
    probe();
    const timer = setInterval(probe, 90_000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [on, sites, fast, secureDns, method, moves]);

  useEffect(() => {
    if (launched) return;
    launched = true;
    if (autoConnect) invoke("set_options", { fast, secureDns, method: Number(method) }).then(toggle);
  }, []);

  // Sent by tray.rs, watch.rs and lib.rs; a ref, so the listeners always see the current state.
  const handlers = { "tray-toggle": toggle, "proxy-lost": proxyLost, "network-changed": networkChanged, "window-hidden": windowHidden };
  const latest = useRef(handlers);
  latest.current = handlers;
  useEffect(() => {
    const names = Object.keys(handlers) as (keyof typeof handlers)[];
    const listening = names.map((name) => listen(name, () => latest.current[name]()));
    return () => listening.forEach((l) => void l.then((stop) => stop()));
  }, []);

  useEffect(() => {
    const state = busy ? "busy" : !on ? "off" : failing.length ? "problem" : "on";
    invoke("tray_state", { state }).catch(console.error);
  }, [on, busy, failing]);

  function proxyLost() {
    const message = "Disconnected: the Windows proxy was changed outside NetEvade.";
    setOn(false);
    setError(message);
    record(message);
    notify(message);
  }

  // Said once ever, as closing a window usually quits.
  function windowHidden() {
    if (localStorage.getItem("trayNoted")) return;
    localStorage.setItem("trayNoted", "1");
    notify("Still running in the tray. To quit, right-click the NetEvade icon there.");
  }

  function networkChanged() {
    record("Moved to another network");
    // These describe the network we left.
    setChecks({});
    setDeclined(false);
    setMoves((n) => n + 1);
    scanned = false;
  }

  function scan() {
    if (secureDns || scanned) return;
    scanned = true;
    Object.keys(SERVICES).forEach((host) => check(host, setChecks).catch(console.error));
  }

  function report() {
    const settings = [on ? "connected" : "disconnected", fast ? "fast" : "reliable", `method ${METHODS[Number(method)]}`, `Secure DNS ${secureDns ? "on" : "off"}`];
    const results = Object.entries(checks).map(([host, verdict]) => `${UDP[host] ?? DECOYS[host] ?? host}: ${STATUS[verdict].label}`);
    return [
      `NetEvade ${version}, ${new Date().toLocaleString()}`,
      settings.join(", "),
      "",
      "Checks",
      ...(results.length ? results : ["None yet"]),
      "",
      "Activity, newest first",
      ...log,
    ].join("\n");
  }

  async function toggle() {
    setBusy(true);
    setError("");
    setLogin(false);
    // Decoration only, so a failure must not stop the connect.
    if (!on) invoke("pulse").catch(console.error);
    try {
      await invoke(on ? "disconnect" : "connect");
      setOn(!on);
      record(on ? "Disconnected" : "Connected");
    } catch (e) {
      const signIn = !on && (await loginPage());
      const message = signIn ? LOGIN : String(e);
      setLogin(signIn);
      // The sign-in card says it instead.
      if (!signIn) setError(message);
      record(message);
      // Matters when it was started from the tray or at sign-in.
      notify(message);
    }
    setBusy(false);
  }

  const openReleases = () => invoke("open_releases").catch((e) => setError(String(e)));

  return (
    <div className="flex h-screen select-none">
      <nav aria-label="Main" className="flex w-44 shrink-0 flex-col gap-0.5 p-2">
        {PAGES.map((p) => (
          <button
            key={p.name}
            type="button"
            onClick={() => setPage(p)}
            aria-current={p === page ? "page" : undefined}
            className={cn(
              "flex h-8 cursor-default items-center gap-2.5 rounded-md px-2.5 text-[13px] font-semibold transition-colors duration-150",
              focusRing,
              p === page ? "bg-selected" : "text-muted-foreground hover:bg-selected/60 hover:text-foreground",
            )}
          >
            <p.icon className="size-4.5" weight={p === page ? "fill" : "regular"} aria-hidden />
            {p.name}
          </button>
        ))}
      </nav>

      {/* The key makes each page open at the top, not where the last one was scrolled to. */}
      <div className="my-2 mr-2 min-w-0 flex-1 rounded-xl bg-background py-2">
        <main key={page.name} className="flex h-full flex-col items-center overflow-auto px-6 [scrollbar-gutter:stable_both-edges]">
          {page.name === "Home" ? (
            <>
              <div className="flex flex-1 flex-col items-center justify-center py-6">
                <div className="flex items-center gap-3">
                  <span aria-hidden className={cn("grid size-10 place-items-center rounded-lg bg-card transition-colors duration-300", !on && "text-muted-foreground")}>
                    <Laptop className="size-5" />
                  </span>
                  <Wire on={on} />
                  <button
                    type="button"
                    onClick={toggle}
                    disabled={busy}
                    aria-label={on ? "Disconnect" : "Connect"}
                    className={cn("power grid size-32 place-items-center rounded-full", focusRing, on && "power-on")}
                  >
                    {busy ? <CircleNotch className="size-11 animate-spin motion-reduce:animate-none" aria-hidden /> : <Power className="size-11" aria-hidden />}
                  </button>
                  <Wire on={on} broken={on && failing.length > 0} late />
                  <span aria-hidden className={cn("grid size-10 place-items-center rounded-lg bg-card transition-colors duration-300", !on && "text-muted-foreground")}>
                    <Globe className="size-5" />
                  </span>
                </div>
                <p role="status" className="mt-6 text-2xl font-semibold tracking-tight">
                  {busy ? (on ? "Disconnecting…" : "Connecting…") : on ? "Connected" : "Disconnected"}
                </p>
                <div className="mt-5 grid w-72 grid-cols-[1fr_auto_1fr] items-center gap-3 text-[13px] font-semibold">
                  <span className={cn("justify-self-end transition-colors duration-200", fast ? "text-muted-foreground" : "text-primary-strong")}>Reliable</span>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={fast}
                    aria-label="Fast mode"
                    onClick={() => setFast(!fast)}
                    className={cn("relative h-7 w-20 cursor-default rounded-full p-1 after:absolute after:inset-x-0 after:-inset-y-0.5", focusRing)}
                  >
                    <span
                      aria-hidden
                      className={cn(
                        "absolute inset-0 rounded-full bg-linear-to-r from-primary from-40% to-primary/15 transition-opacity duration-300",
                        fast && "opacity-0",
                      )}
                    />
                    <span
                      aria-hidden
                      className={cn("absolute inset-0 rounded-full bg-linear-to-l from-fast from-40% to-fast/25 transition-opacity duration-300", !fast && "opacity-0")}
                    />
                    <span
                      className={cn(
                        "relative block size-5 rounded-full transition-[translate,background-color] duration-200 ease-out motion-reduce:transition-none",
                        fast ? "translate-x-13 bg-fast-foreground" : "bg-primary-foreground",
                      )}
                    />
                  </button>
                  <span className={cn("flex items-center gap-1 transition-colors duration-200", fast ? "text-fast-text" : "text-muted-foreground")}>
                    Fast
                    <Lightning className="size-4" weight="fill" aria-hidden />
                  </span>
                </div>
              </div>

              <div className="flex w-full max-w-xl flex-col items-center gap-2 pb-3">
                {error && <Notice tone="error" title={error} />}
                {login && (
                  <Notice
                    tone="warning"
                    title={LOGIN}
                    actions={<Button onClick={() => invoke("open_login_page").catch((e) => setError(String(e)))}>Open sign-in page</Button>}
                  >
                    {on ? "This message clears within 90 seconds of signing in." : "Sign in with your browser, then press Connect again."}
                  </Notice>
                )}
                {failing.length > 0 && !login && (
                  <Notice tone="warning" title={`Can't load ${failing.map((h) => SERVICES[h] ?? h).join(", ")}`}>
                    It may be blocked in a way NetEvade can't get past, or you may be offline.
                  </Notice>
                )}
                {dnsDown && (
                  <Notice tone="warning" title="Secure DNS can't be reached">
                    Your network's DNS is being used instead.
                  </Notice>
                )}
                {update && update !== skipped && (
                  <Notice
                    tone="info"
                    title={`NetEvade ${update} is out`}
                    actions={
                      <>
                        <Button variant="ghost" onClick={skipUpdate}>
                          Skip this version
                        </Button>
                        <Button onClick={openReleases}>Open download page</Button>
                      </>
                    }
                  >
                    You have {version}.
                  </Notice>
                )}
                {on && !login && !secureDns && !declined && poisoned && (
                  <Notice
                    tone="info"
                    title={`Your network gives a wrong address for ${SERVICES[poisoned] ?? poisoned}`}
                    actions={
                      <>
                        <Button variant="ghost" onClick={() => setDeclined(true)}>
                          Not now
                        </Button>
                        <Button onClick={() => setSecureDns(true)}>Turn on Secure DNS</Button>
                      </>
                    }
                  >
                    Secure DNS fixes that. Names of sites you visit would be sent, encrypted, to Cloudflare or Google.
                  </Notice>
                )}
                <Info text label="What's covered">
                  <p>
                    <span className="font-semibold text-foreground">Covered:</span> browsers, and apps that use the Windows proxy.
                  </p>
                  <p className="mt-2">
                    <span className="font-semibold text-foreground">Not yet:</span> Steam downloads and sign-in, games and voice chat.
                  </p>
                </Info>
              </div>
            </>
          ) : page.name === "Services" ? (
            <Services {...{ sites, setSites, checks, setChecks, secureDns, report }} />
          ) : page.name === "Monitor" ? (
            <Monitor on={on} />
          ) : (
            <SettingsPage
              {...{ fast, setFast, secureDns, setSecureDns, method, setMethod, autoConnect, setAutoConnect, checkUpdates, setCheckUpdates, update, updateError, log, on }}
            />
          )}
        </main>
      </div>
    </div>
  );
}

export default App;
