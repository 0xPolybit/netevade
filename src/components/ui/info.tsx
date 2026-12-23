import type { ReactNode } from "react";
import { Popover } from "@base-ui/react/popover";
import { Info as Icon } from "@phosphor-icons/react";
import { cn, focusRing } from "@/lib/utils";

/** Longer explanations, one click away. A popover, not a tooltip, so touch and keyboard can open it. */
export function Info({ label, children, text }: { label: string; children: ReactNode; text?: boolean }) {
  return (
    <Popover.Root>
      <Popover.Trigger
        aria-label={text ? undefined : label}
        className={cn(
          "flex h-7 shrink-0 cursor-default items-center justify-center gap-1.5 rounded-md text-xs font-medium text-muted-foreground transition-colors duration-150 hover:bg-secondary hover:text-foreground data-popup-open:bg-secondary data-popup-open:text-foreground",
          focusRing,
          text ? "px-2.5" : "w-7",
        )}
      >
        <Icon className="size-4" aria-hidden />
        {text && label}
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Positioner sideOffset={6} collisionPadding={12} className="z-50">
          <Popover.Popup aria-label={label} className="popup max-w-80 p-3.5 text-[13px] leading-5 text-muted-foreground">
            {children}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
