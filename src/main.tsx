import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { commands } from "./bindings";
import { Deck } from "./deck/Deck";
import { speak } from "./i18n";
import { QuickPanel } from "./quick-panel/QuickPanel";
import "./index.css";

// One interface for both windows; which one this is decides what it draws.
const isDeck = getCurrentWebviewWindow().label === "deck";
document.documentElement.dataset.window = isDeck ? "deck" : "panel";
if (navigator.userAgent.includes("Mac")) {
  document.documentElement.dataset.platform = "macos";
}

function draw() {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      {isDeck ? <Deck /> : <QuickPanel />}
    </React.StrictMode>,
  );
}

// Drawn once its language is known. If that cannot be asked, in English.
void commands.language().then(speak, () => undefined).then(draw);
