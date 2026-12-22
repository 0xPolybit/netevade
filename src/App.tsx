import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { House, Info, LayoutGrid, LoaderCircle, Power, Settings, Zap } from "lucide-react";
import { cn } from "@/lib/utils";
import { version } from "../package.json";

const PAGES = [
  { name: "Home", icon: House },
  { name: "Services", icon: LayoutGrid, note: "Pick which services to unblock. Coming soon." },
  { name: "Settings", icon: Settings },
  { name: "About", icon: Info, note: `NetEvade ${version}. Everything runs on your device.` },
];

const focusRing = "outline-ring focus-visible:outline-2 focus-visible:outline-offset-2";

function App() {
  const [page, setPage] = useState(PAGES[0]);
  // shortcut: doesn't notice another program changing the proxy while connected; poll if that bites.
  const [on, setOn] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [fast, setFast] = useState(() => localStorage.getItem("fast") === "1");
  const [secureDns, setSecureDns] = useState(() => localStorage.getItem("secureDns") === "1");

  useEffect(() => {
    localStorage.setItem("fast", fast ? "1" : "0");
    localStorage.setItem("secureDns", secureDns ? "1" : "0");
    invoke("set_options", { fast, secureDns }).catch((e) => setError(String(e)));
  }, [fast, secureDns]);

  async function toggle() {
    setBusy(true);
    setError("");
    try {
      await invoke(on ? "disconnect" : "connect");
      setOn(!on);
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }

  return (
    <div className="flex h-screen select-none">
      <nav aria-label="Main" className="flex w-48 shrink-0 flex-col gap-1 border-r bg-card p-3">
        {PAGES.map((p) => (
          <button
            key={p.name}
            type="button"
            onClick={() => setPage(p)}
            aria-current={p === page ? "page" : undefined}
            className={cn(
              "flex h-10 items-center gap-3 rounded-lg px-3 text-sm transition-colors",
              focusRing,
              p === page ? "bg-accent text-accent-foreground" : "text-muted-foreground hover:bg-muted",
            )}
          >
            <p.icon className="size-5" strokeWidth={1.75} aria-hidden />
            {p.name}
          </button>
        ))}
      </nav>

      <main className="flex flex-1 flex-col items-center overflow-auto p-8">
        {page.name === "Home" ? (
          <>
            <div className="m-auto flex flex-col items-center">
              <button
                type="button"
                onClick={toggle}
                disabled={busy}
                aria-label={on ? "Disconnect" : "Connect"}
                className={cn(
                  "grid size-32 place-items-center rounded-full border transition duration-200 active:scale-95 motion-reduce:transition-none",
                  focusRing,
                  on ? "border-primary bg-primary text-primary-foreground" : "bg-card text-muted-foreground hover:bg-muted",
                )}
              >
                {busy ? (
                  <LoaderCircle className="size-12 animate-spin motion-reduce:animate-none" strokeWidth={1.75} aria-hidden />
                ) : (
                  <Power className="size-12" strokeWidth={1.75} aria-hidden />
                )}
              </button>
              <div className="mt-8 grid w-72 grid-cols-[1fr_auto_1fr] items-center gap-3 text-sm">
                <span className={cn("justify-self-end transition-colors duration-200", fast ? "text-muted-foreground" : "text-primary-strong")}>Reliable</span>
                <button
                  type="button"
                  role="switch"
                  aria-checked={fast}
                  aria-label="Fast mode"
                  onClick={() => setFast(!fast)}
                  className={cn(
                    "relative h-7 w-20 rounded-full after:absolute after:inset-x-0 after:-inset-y-[3px] border p-[3px] transition-colors duration-200 motion-reduce:transition-none",
                    focusRing,
                    fast ? "border-fast-text" : "border-primary",
                  )}
                >
                  <span aria-hidden className={cn("absolute inset-0 rounded-full bg-linear-to-r from-primary from-40% to-primary/10 transition-opacity duration-300", fast && "opacity-0")} />
                  <span aria-hidden className={cn("absolute inset-0 rounded-full bg-linear-to-l from-fast from-40% to-fast/10 transition-opacity duration-300", !fast && "opacity-0")} />
                  <span
                    className={cn(
                      "relative block size-5 rounded-full transition-transform duration-200 motion-reduce:transition-none",
                      fast ? "translate-x-13 bg-fast-foreground" : "bg-primary-foreground",
                    )}
                  />
                </button>
                <span className={cn("flex items-center gap-1 transition-colors duration-200", fast ? "text-fast-text" : "text-muted-foreground")}>
                  Fast
                  <Zap className="size-4" aria-hidden />
                </span>
              </div>
              <p role="status" className="mt-6 text-[28px] leading-[34px] font-bold tracking-tight">
                {busy ? (on ? "Disconnecting…" : "Connecting…") : on ? "Connected" : "Disconnected"}
              </p>
              {error && (
                <p role="alert" className="mt-2 max-w-sm text-center text-sm text-destructive-text">
                  {error}
                </p>
              )}
            </div>
            <p className="text-xs text-muted-foreground">
              Covers browsers and apps that use the Windows proxy. Games and voice chat aren't covered yet.
            </p>
          </>
        ) : (
          <div className="w-full max-w-xl">
            <h1 className="text-xl font-semibold tracking-tight">{page.name}</h1>
            {page.name === "Settings" ? (
              <label className="mt-4 flex cursor-pointer gap-3 rounded-xl border bg-card p-4">
                <input
                  type="checkbox"
                  checked={secureDns}
                  onChange={(e) => setSecureDns(e.target.checked)}
                  className={cn("mt-0.5 size-4 accent-primary", focusRing)}
                />
                <span>
                  <span className="block text-sm">Secure DNS</span>
                  <span className="mt-1 block text-xs text-muted-foreground">
                    For networks that block by giving out wrong addresses. The names of sites you visit are sent,
                    encrypted, to Cloudflare instead of your network's DNS.
                  </span>
                </span>
              </label>
            ) : (
              <p className="mt-2 text-sm text-muted-foreground">{page.note}</p>
            )}
          </div>
        )}
      </main>
    </div>
  );
}

export default App;
