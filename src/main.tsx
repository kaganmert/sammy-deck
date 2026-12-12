import React from "react";
import ReactDOM from "react-dom/client";
import { language } from "./i18n";
import { QuickPanel } from "./quick-panel/QuickPanel";
import "./index.css";

document.documentElement.lang = language;
if (navigator.userAgent.includes("Mac")) {
  document.documentElement.dataset.platform = "macos";
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <QuickPanel />
  </React.StrictMode>,
);
