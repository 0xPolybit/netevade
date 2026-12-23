import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export const focusRing = "outline-ring focus-visible:outline-2 focus-visible:outline-offset-2";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
