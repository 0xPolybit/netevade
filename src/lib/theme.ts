import { getCurrentWindow } from "@tauri-apps/api/window";

export type Theme = "system" | "light" | "dark";

const dark = window.matchMedia("(prefers-color-scheme: dark)");

export const savedTheme = () => (localStorage.getItem("theme") ?? "system") as Theme;

function paint() {
  const theme = savedTheme();
  document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && dark.matches));
}

export function setTheme(theme: Theme) {
  localStorage.setItem("theme", theme);
  paint();
  // Keeps the native title bar in step; null means follow Windows.
  getCurrentWindow()
    .setTheme(theme === "system" ? null : theme)
    .catch(console.error);
}

export function initTheme() {
  dark.addEventListener("change", paint);
  setTheme(savedTheme());
}
