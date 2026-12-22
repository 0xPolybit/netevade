import { useState } from "react";
import { House, Info, LayoutGrid, Power, Settings } from "lucide-react";
import { cn } from "@/lib/utils";
import { version } from "../package.json";

const PAGES = [
  { name: "Home", icon: House },
  { name: "Services", icon: LayoutGrid, note: "Pick which services to unblock. Coming soon." },
  { name: "Settings", icon: Settings, note: "Startup, network and expert options. Coming soon." },
  { name: "About", icon: Info, note: `NetEvade ${version}. Everything runs on your device.` },
];

const focusRing = "outline-ring focus-visible:outline-2 focus-visible:outline-offset-2";

function App() {
  const [page, setPage] = useState(PAGES[0]);
  // shortcut: UI state only, replace with the helper's real status once the engine exists.
  const [on, setOn] = useState(false);
  const [fast, setFast] = useState(false);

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
                onClick={() => setOn(!on)}
                aria-label={on ? "Disconnect" : "Connect"}
                className={cn(
                  "grid size-32 place-items-center rounded-full border transition duration-200 active:scale-95 motion-reduce:transition-none",
                  focusRing,
                  on ? "border-primary bg-primary text-primary-foreground" : "bg-card text-muted-foreground hover:bg-muted",
                )}
              >
                <Power className="size-12" strokeWidth={1.75} aria-hidden />
              </button>
              <div className="mt-8 flex items-center gap-3 text-sm">
                <span className={fast ? "text-muted-foreground" : "text-primary-strong"}>Reliable</span>
                <button
                  type="button"
                  role="switch"
                  aria-checked={fast}
                  aria-label="Fast mode"
                  onClick={() => setFast(!fast)}
                  className={cn(
                    "h-8 w-14 rounded-full border p-[3px] transition-colors duration-200 motion-reduce:transition-none",
                    focusRing,
                    fast ? "border-fast-text bg-fast" : "border-primary bg-primary",
                  )}
                >
                  <span
                    className={cn(
                      "block size-6 rounded-full transition-transform duration-200 motion-reduce:transition-none",
                      fast ? "translate-x-6 bg-fast-foreground" : "bg-primary-foreground",
                    )}
                  />
                </button>
                <span className={fast ? "text-fast-text" : "text-muted-foreground"}>Fast</span>
              </div>
              <p role="status" className="mt-6 text-[28px] leading-[34px] font-bold tracking-tight">
                {on ? "Connected" : "Disconnected"}
              </p>
            </div>
            <p className="text-xs text-muted-foreground">
              Preview: the bypass engine isn't built yet, so your traffic is unchanged.
            </p>
          </>
        ) : (
          <div className="w-full max-w-xl">
            <h1 className="text-xl font-semibold tracking-tight">{page.name}</h1>
            <p className="mt-2 text-sm text-muted-foreground">{page.note}</p>
          </div>
        )}
      </main>
    </div>
  );
}

export default App;
