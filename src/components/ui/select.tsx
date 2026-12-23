import { Select as Base } from "@base-ui/react/select";
import { CaretUpDown, Check } from "@phosphor-icons/react";
import { cn, focusRing } from "@/lib/utils";

type Props<T extends string> = {
  value: T;
  onChange: (value: T) => void;
  options: Record<T, string>;
  "aria-labelledby": string;
  "aria-describedby"?: string;
};

export function Select<T extends string>({ value, onChange, options, ...aria }: Props<T>) {
  return (
    <Base.Root items={options} value={value} onValueChange={(next) => next !== null && onChange(next as T)}>
      <Base.Trigger
        {...aria}
        className={cn(
          "flex h-8 shrink-0 cursor-default items-center gap-1.5 rounded-md bg-secondary pr-2 pl-3 text-[13px] font-semibold transition-colors duration-150 hover:bg-secondary-hover data-popup-open:bg-secondary-hover",
          focusRing,
        )}
      >
        <Base.Value />
        <Base.Icon>
          <CaretUpDown className="size-3.5 text-muted-foreground" aria-hidden />
        </Base.Icon>
      </Base.Trigger>
      <Base.Portal>
        <Base.Positioner align="end" sideOffset={4} alignItemWithTrigger={false} className="z-50 select-none">
          <Base.Popup className="popup min-w-(--anchor-width) p-1">
            {(Object.keys(options) as T[]).map((key) => (
              <Base.Item
                key={key}
                value={key}
                className="flex h-8 cursor-default items-center gap-6 rounded-sm pr-2 pl-2.5 text-[13px] outline-none data-highlighted:bg-secondary"
              >
                <Base.ItemText className="mr-auto">{options[key]}</Base.ItemText>
                <Base.ItemIndicator>
                  <Check className="size-3.5" weight="bold" aria-hidden />
                </Base.ItemIndicator>
              </Base.Item>
            ))}
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
