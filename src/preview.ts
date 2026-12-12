/**
 * The Quick Panel in a browser, with a stand-in for the app's Rust side, for
 * working on how it looks: `pnpm dev`, then open /preview.html. Add
 * `?show=none`, `?show=silent`, `?show=unreadable` or `?show=asking` for the
 * other things the panel can show, and `&in=tr` for Turkish. This is not part
 * of the app.
 */
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { events } from "./bindings";
import type { Card, PanelShown } from "./bindings";

/** How long the stand-in Monitor takes to answer. */
const ANSWERS_AFTER = 120;

const asked = new URLSearchParams(location.search);
const show = asked.get("show");

const cards: Card[] = [
  {
    monitorId: "uuid:desk",
    name: '27" ViewFinity S9 Desk',
    brightness: show === "asking" ? null : { value: 35, min: 0, max: 50 },
    asking: show === "asking",
  },
  {
    monitorId: "uuid:shelf",
    name: '27" ViewFinity S9 with a name too long to fit on one line',
    brightness: show === "silent" || show === "asking" ? null : { value: 12, min: 0, max: 50 },
    asking: show === "asking",
  },
];

function shown(): PanelShown {
  if (show === "unreadable") {
    return { cards: [], problem: "monitors.json holds something that is not a list of Monitors" };
  }
  return { cards: show === "none" ? [] : cards, problem: null };
}

mockWindows("panel");
mockIPC(
  async (command, payload) => {
    if (command === "language") {
      return asked.get("in") === "tr" ? "tr" : "en";
    }
    if (command !== "slide_brightness") {
      return null;
    }
    const { monitorId, position } = payload as { monitorId: string; position: number };
    await new Promise((resolve) => setTimeout(resolve, ANSWERS_AFTER));
    const brightness = cards.find((card) => card.monitorId === monitorId)?.brightness;
    if (!brightness) {
      throw new Error("no answer");
    }
    brightness.value = position;
    return { ...brightness };
  },
  { shouldMockEvents: true },
);

await import("./main");

// The panel starts listening once it is drawn.
setTimeout(() => void events.panelShown.emit(shown()), 100);
