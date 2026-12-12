import React from "react";
import ReactDOM from "react-dom/client";
import { commands } from "./bindings";
import { speak } from "./i18n";
import { QuickPanel } from "./quick-panel/QuickPanel";
import "./index.css";

if (navigator.userAgent.includes("Mac")) {
  document.documentElement.dataset.platform = "macos";
}

function draw() {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <QuickPanel />
    </React.StrictMode>,
  );
}

// Drawn once its language is known. If that cannot be asked, in English.
void commands.language().then(speak, () => undefined).then(draw);
