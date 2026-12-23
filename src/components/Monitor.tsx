import { useEffect, useState, type PointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { cn } from "@/lib/utils";

type Sample = [down: number, up: number];

// Seconds on the graph. Matches KEPT in monitor.rs.
const SPAN = 60;

const SERIES = [
  { name: "Download", total: "Downloaded", line: "text-download", key: "bg-download" },
  { name: "Upload", total: "Uploaded", line: "text-upload", key: "bg-upload" },
];

function scaled(n: number, units: string[]) {
  let unit = 0;
  while (n >= 999.5 && unit < units.length - 1) {
    n /= 1000;
    unit++;
  }
  return `${unit && n < 99.95 ? n.toFixed(1) : Math.round(n)} ${units[unit]}`;
}

/** Bytes per second, shown in bits like Task Manager and speed tests do. */
const speed = (bytes: number) => scaled((bytes * 8) / 1000, ["Kbps", "Mbps", "Gbps"]);
const size = (bytes: number) => scaled(bytes / 1000, ["KB", "MB", "GB", "TB"]);

/** The top of the graph: the next 1, 2 or 5 above the peak, in bits. */
function ceiling(peak: number) {
  const bits = Math.max(peak * 8, 100_000);
  const power = 10 ** Math.floor(Math.log10(bits));
  return ([1, 2, 5].find((n) => n * power >= bits) ?? 10) * power / 8;
}

export function Monitor({ on }: { on: boolean }) {
  const [[down, up, history], setTraffic] = useState<[number, number, Sample[]]>([0, 0, []]);
  const [error, setError] = useState("");
  // Seconds ago, under the pointer.
  const [ago, setAgo] = useState<number | null>(null);

  useEffect(() => {
    const load = () =>
      invoke<[number, number, Sample[]]>("traffic").then(
        (traffic) => {
          setTraffic(traffic);
          setError("");
        },
        (e) => setError(`Couldn't read the traffic: ${e}`),
      );
    load();
    const timer = setInterval(load, 1000);
    return () => clearInterval(timer);
  }, []);

  const now = history[history.length - 1] ?? [0, 0];
  const top = ceiling(Math.max(0, ...history.flat()));
  const x = (i: number) => SPAN - history.length + i;
  const picked = ago === null ? undefined : history[history.length - 1 - ago];

  function point(event: PointerEvent) {
    const box = event.currentTarget.getBoundingClientRect();
    const second = Math.round(((event.clientX - box.left) / box.width) * (SPAN - 1));
    setAgo(SPAN - 1 - Math.min(SPAN - 1, Math.max(0, second)));
  }

  return (
    <div className="w-full max-w-xl">
      <h1 className="text-xl font-semibold tracking-tight">Monitor</h1>
      <p className="mt-2 text-sm text-muted-foreground">
        {on ? "Traffic through NetEvade since you connected." : down + up > 0 ? "Disconnected. The totals are from your last connection." : "Connect to see your traffic here."}{" "}
        Anything that skips the Windows proxy, like games and voice chat, isn't counted.
      </p>
      {error && (
        <p role="alert" className="mt-2 text-sm text-destructive-text">
          {error}
        </p>
      )}

      <dl className="mt-4 grid grid-cols-2 gap-3">
        {[...SERIES.map((s, n) => [`${s.name} speed`, speed(now[n]), s.key]), ...SERIES.map((s, n) => [s.total, size([down, up][n]), s.key])].map(([label, value, key]) => (
          <div key={label} className="rounded-xl border bg-card p-4">
            <dt className="flex items-center gap-2 text-xs text-muted-foreground">
              <span className={cn("h-0.5 w-3 rounded-full", key)} aria-hidden />
              {label}
            </dt>
            <dd className="mt-1 text-xl font-semibold tracking-tight tabular-nums">{value}</dd>
          </div>
        ))}
      </dl>

      <div className="mt-3 rounded-xl border bg-card p-4 text-xs text-muted-foreground tabular-nums">
        <div className="flex items-center gap-4">
          <span className="mr-auto">{speed(top)}</span>
          {picked && <span>{ago ? `${ago} s ago` : "Now"}</span>}
          {SERIES.map((s, n) => (
            <span key={s.name} className="flex items-center gap-2">
              <span className={cn("h-0.5 w-3 rounded-full", s.key)} aria-hidden />
              {s.name}
              {picked && <span className="text-foreground">{speed(picked[n])}</span>}
            </span>
          ))}
        </div>
        <svg
          role="img"
          aria-label={`Speeds over the last minute. Highest: download ${speed(Math.max(0, ...history.map((s) => s[0])))}, upload ${speed(Math.max(0, ...history.map((s) => s[1])))}.`}
          viewBox={`0 0 ${SPAN - 1} 100`}
          preserveAspectRatio="none"
          onPointerMove={point}
          onPointerLeave={() => setAgo(null)}
          className="mt-2 block h-44 w-full overflow-visible"
        >
          <path
            d={[0, 25, 50, 75, 100].map((y) => `M0 ${y}H${SPAN - 1}`).join("") + [0, 1, 2, 3, 4, 5, 6].map((n) => `M${((SPAN - 1) * n) / 6} 0V100`).join("")}
            fill="none"
            stroke="var(--border)"
            vectorEffect="non-scaling-stroke"
          />
          {history.length > 1 &&
            SERIES.map((s, n) => {
              const line = history.map((sample, i) => `${x(i)} ${100 - (sample[n] / top) * 100}`).join("L");
              return (
                <g key={s.name} className={s.line}>
                  <path d={`M${x(0)} 100L${line}L${SPAN - 1} 100Z`} fill="currentColor" fillOpacity={0.1} />
                  <path d={`M${line}`} fill="none" stroke="currentColor" strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
                </g>
              );
            })}
          {picked && ago !== null && (
            <path d={`M${SPAN - 1 - ago} 0V100`} stroke="var(--muted-foreground)" vectorEffect="non-scaling-stroke" />
          )}
        </svg>
        <div className="mt-2 flex justify-between">
          <span>60 seconds ago</span>
          <span>Now</span>
        </div>
      </div>
    </div>
  );
}
