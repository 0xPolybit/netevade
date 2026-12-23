import type { ReactNode } from "react";
import { Info, Warning, XCircle } from "@phosphor-icons/react";
import { cn } from "@/lib/utils";

const TONES = {
  info: { icon: Info, color: "text-info-text" },
  warning: { icon: Warning, color: "text-warning-text" },
  error: { icon: XCircle, color: "text-destructive-text" },
};

/** One thing to know, with what to do about it on the right. */
export function Notice({ tone, title, children, actions }: { tone: keyof typeof TONES; title: string; children?: ReactNode; actions?: ReactNode }) {
  const { icon: Icon, color } = TONES[tone];
  return (
    <div
      role={tone === "info" ? "status" : "alert"}
      className="flex w-full flex-wrap items-center justify-end gap-x-4 gap-y-3 rounded-xl bg-card py-3 pr-3 pl-4 text-[13px] leading-5"
    >
      <div className="flex min-w-0 flex-auto gap-2.5">
        <Icon className={cn("mt-0.5 size-4 shrink-0", color)} weight="fill" aria-hidden />
        <div className="min-w-0">
          <p className="font-semibold wrap-anywhere">{title}</p>
          {children && <p className="text-muted-foreground">{children}</p>}
        </div>
      </div>
      {actions && <div className="flex gap-1">{actions}</div>}
    </div>
  );
}
