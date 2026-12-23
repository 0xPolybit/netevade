import { Switch as Base } from "@base-ui/react/switch";
import { cn, focusRing } from "@/lib/utils";

export function Switch(props: Omit<Base.Root.Props, "className">) {
  return (
    <Base.Root
      className={cn("flex h-5 w-8.5 shrink-0 cursor-default rounded-full bg-control p-0.5 transition-colors duration-150 data-checked:bg-primary", focusRing)}
      {...props}
    >
      <Base.Thumb className="size-4 rounded-full bg-white shadow-xs transition-transform duration-150 ease-out data-checked:translate-x-3.5 motion-reduce:transition-none" />
    </Base.Root>
  );
}
