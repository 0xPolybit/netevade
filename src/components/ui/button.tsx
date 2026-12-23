import type { ComponentProps } from "react";
import { cn, focusRing } from "@/lib/utils";

const VARIANTS = {
  primary: "bg-primary text-primary-foreground hover:bg-primary-hover",
  secondary: "bg-secondary text-secondary-foreground hover:bg-secondary-hover",
  ghost: "text-muted-foreground hover:bg-secondary hover:text-foreground",
};

export function Button({ variant = "secondary", className, ...props }: ComponentProps<"button"> & { variant?: keyof typeof VARIANTS }) {
  return (
    <button
      type="button"
      className={cn(
        "inline-flex h-8 shrink-0 items-center justify-center gap-1.5 rounded-md px-3 text-[13px] font-semibold whitespace-nowrap transition-colors duration-150 disabled:pointer-events-none disabled:opacity-50",
        focusRing,
        VARIANTS[variant],
        className,
      )}
      {...props}
    />
  );
}
