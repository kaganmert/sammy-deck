/**
 * The Quick Panel in a browser, with a stand-in for the app's Rust side, for
 * working on how it looks: `pnpm dev`, then open /preview.html. `?show=` takes
 * `off`, `unreachable`, `ended`, `problem`, `partly`, `greyed`, `asking`, `none` and
 * `unreadable` for the other things the panel can show, and `&in=tr` shows
 * them in Turkish. This is not part of the app.
 */
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { events } from "./bindings";
import type {
  Card_Serialize as Card,
  PanelShown_Serialize as PanelShown,
  Slider,
  State_Serialize as State,
} from "./bindings";

/** How long the stand-in Monitor takes to answer. */
const ANSWERS_AFTER = 120;
/** How long it takes to turn on. */
const TURNS_ON_AFTER = 1500;

const asked = new URLSearchParams(location.search);
const show = asked.get("show");

const on: State = {
  is: "on",
  brightness: { exists: true, value: { value: 35, min: 0, max: 50 } },
  volume: { exists: true, value: { value: 15, min: 0, max: 100 } },
  mute: { exists: true, value: false },
  input: { exists: true, value: { showing: "Display Port", choices: [] } },
  power: { exists: true, value: true },
};

/** What the second card shows, which is the one that differs. */
const others: Record<string, State> = {
  off: { is: "off" },
  unreachable: { is: "unreachable" },
  ended: { is: "pairingEnded" },
  problem: { is: "problem", reason: "the access token for this Monitor is missing from the credential store" },
  asking: { is: "asking" },
  // A model that can be muted and has no volume to set, with everything else
  // Unavailable right now.
  partly: {
    ...on,
    brightness: { exists: true, value: null },
    volume: { exists: false, value: null },
    input: { exists: true, value: null },
    power: { exists: true, value: null },
  },
  // Everything Unavailable right now.
  greyed: {
    is: "on",
    brightness: { exists: true, value: null },
    volume: { exists: true, value: null },
    mute: { exists: true, value: null },
    input: { exists: true, value: null },
    power: { exists: true, value: null },
  },
};

const cards: Card[] = [
  { monitorId: "uuid:desk", name: '27" ViewFinity S9 Desk', state: show === "asking" ? { is: "asking" } : on },
  {
    monitorId: "uuid:shelf",
    name: '27" ViewFinity S9 with a name too long to fit on one line',
    state: others[show ?? ""] ?? {
      ...on,
      brightness: { exists: true, value: { value: 12, min: 0, max: 50 } },
      mute: { exists: true, value: true },
      input: { exists: true, value: { showing: "HDMI1", choices: ["Display Port", "HDMI1"] } },
    },
  },
];

function shown(): PanelShown {
  if (show === "unreadable") {
    return { cards: [], problem: "monitors.json holds something that is not a list of Monitors" };
  }
  return { cards: show === "none" ? [] : cards, problem: null };
}

function after(time: number) {
  return new Promise((resolve) => setTimeout(resolve, time));
}

mockWindows("panel");
mockIPC(
  async (command, payload) => {
    if (command === "language") {
      return asked.get("in") === "tr" ? "tr" : "en";
    }
    const said = (payload ?? {}) as Record<string, unknown>;
    const card = cards.find((card) => card.monitorId === said.monitorId);
    if (!card) {
      return null;
    }
    await after(ANSWERS_AFTER);
    if (command === "turn") {
      if (said.on) {
        await after(TURNS_ON_AFTER);
      }
      card.state = said.on ? on : { is: "off" };
      return card;
    }
    if (card.state.is !== "on") {
      throw new Error("the Monitor is not on");
    }
    if (command === "slide") {
      const level = card.state[said.slider as Slider].value;
      if (!level) {
        throw new Error("the Monitor has no such slider");
      }
      card.state = { ...card.state, [said.slider as Slider]: { exists: true, value: { ...level, value: said.position } } };
      return { ...level, value: said.position };
    }
    if (command === "mute") {
      card.state = { ...card.state, mute: { exists: true, value: said.muted as boolean } };
    }
    if (command === "show_input" && card.state.input.value) {
      card.state = {
        ...card.state,
        input: { exists: true, value: { ...card.state.input.value, showing: said.input as string } },
      };
    }
    return card;
  },
  { shouldMockEvents: true },
);

await import("./main");

// The panel starts listening once it is drawn.
setTimeout(() => void events.panelShown.emit(shown()), 100);
