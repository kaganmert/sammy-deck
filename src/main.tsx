import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { commands, events } from "./bindings";
import { Deck } from "./deck/Deck";
import { speak, useLanguage } from "./i18n";
import { QuickPanel } from "./quick-panel/QuickPanel";
import "./index.css";

// One interface for both windows; which one this is decides what it draws.
const isDeck = getCurrentWebviewWindow().label === "deck";
document.documentElement.dataset.window = isDeck ? "deck" : "panel";
if (navigator.userAgent.includes("Mac")) {
  document.documentElement.dataset.platform = "macos";
}

function Interface() {
  useLanguage();
  return isDeck ? <Deck /> : <QuickPanel />;
}

function draw() {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <Interface />
    </React.StrictMode>,
  );
}

// Settings can change the language while either window is there.
void events.languageChanged.listen((event) => speak(event.payload.language));

// Drawn once its language is known. If that cannot be asked, in English.
void commands.language().then(speak, () => undefined).then(draw);
