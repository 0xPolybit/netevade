import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { CSPProvider } from "@base-ui/react/csp-provider";
import "@fontsource-variable/manrope";
import "./index.css";
import App from "./App";
import { initTheme } from "./lib/theme";

// The overlay windows made by glow.rs load this same page.
const glow = getCurrentWindow().label.startsWith("glow");
if (glow) document.body.style.background = "transparent";
else initTheme();

// An overlay stays empty until glow.rs adds the pulse.
if (!glow)
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      {/* The app's CSP blocks inline style elements. */}
      <CSPProvider disableStyleElements>
        <App />
      </CSPProvider>
    </React.StrictMode>,
  );
