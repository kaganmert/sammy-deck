/**
 * The Quick Panel and the Deck in a browser, with a stand-in for the app's Rust
 * side, for working on how they look: `pnpm dev`, then open /preview.html.
 *
 * The Quick Panel: `?show=` takes `off`, `unreachable`, `ended`, `problem`,
 * `partly`, `greyed`, `asking`, `none` and `unreadable` for the other things
 * it can show.
 *
 * The Deck: `?window=deck`, which opens at the first Monitor. `&show=` takes
 * `add` for Add Monitor, `none` for no paired Monitor, `settings` for
 * Settings, and `forget`, `waiting`, `paired`, `offer`, `ipRemoteOff`,
 * `notApproved` for what follows a press there.
 *
 * `&in=tr` shows either in Turkish. This is not part of the app.
 */
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { events } from "./bindings";
import type {
  Card_Serialize as Card,
  Address,
  Found,
  Language,
  LanguageChoice,
  Monitor,
  PairingAttempt,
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
const inTheDeck = asked.get("window") === "deck";
// The page frames the Quick Panel as its window does; the Deck fills it.
document.documentElement.dataset.preview = inTheDeck ? "deck" : "panel";

let paired: Monitor[] =
  inTheDeck && show === "none"
    ? []
    : [
        { id: "uuid:desk", name: '27" ViewFinity S9 Desk', model: "LS27C902PAUXUF", host: "192.168.1.50" },
        { id: "uuid:shelf", name: '27" ViewFinity S9 Shelf', model: "LS27C902PAUXUF", host: "192.168.1.51" },
      ];

const onTheNetwork: Monitor[] = [
  { id: "uuid:desk", name: '27" ViewFinity S9 Desk', model: "LS27C902PAUXUF", host: "192.168.1.50" },
  { id: "uuid:new", name: '32" Smart Monitor M8', model: "LS32BM801UUXEN", host: "192.168.1.60" },
  { id: "uuid:tv", name: "Living Room TV", model: "QE55S95BATXXC", host: "192.168.1.70" },
];

function found(): Found[] {
  return onTheNetwork.map(({ id, name, model, host }) => ({
    id,
    name,
    model,
    address: { host, ipControlPort: 1516, deviceInfoPort: 8001 },
    paired: paired.some((known) => known.id === id),
    untested: !model.startsWith("LS"),
  }));
}

/** How a Pairing ends here, and after how long. */
async function pairing(monitor: Monitor): Promise<PairingAttempt> {
  await after(show === "waiting" ? 600_000 : 400);
  if (show === "ipRemoteOff" || show === "notApproved") {
    return { is: show };
  }
  paired = [...paired.filter((known) => known.id !== monitor.id), monitor];
  return { is: "paired", monitor, offersLaunchAtLogin: show === "offer" };
}

/** What Settings hold here. The system's language is the one in the address. */
const systemLanguage: Language = asked.get("in") === "tr" ? "tr" : "en";
let languageChoice: LanguageChoice = "system";
let launchesAtLogin = false;

function language(): Language {
  return languageChoice === "system" ? systemLanguage : languageChoice;
}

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

mockWindows(inTheDeck ? "deck" : "panel");
mockIPC(
  async (command, payload) => {
    const said = (payload ?? {}) as Record<string, unknown>;
    switch (command) {
      case "language":
        return language();
      case "language_choice":
        return languageChoice;
      case "choose_language":
        languageChoice = said.choice as LanguageChoice;
        void events.languageChanged.emit({ language: language() });
        return null;
      case "launches_at_login":
        return launchesAtLogin;
      case "launch_at_login":
        launchesAtLogin = said.on as boolean;
        return launchesAtLogin;
      case "paired_monitors":
        return paired;
      case "find_monitors":
        await after(300);
        return found();
      case "pair_with": {
        const { host } = said.address as Address;
        const there = onTheNetwork.find((monitor) => monitor.host === host);
        return there ? pairing(there) : { is: "noAnswer" };
      }
      case "pair_at": {
        // Any host passes for a Monitor here. What an address is, is decided in Rust.
        const host = (said.typed as string).trim();
        return pairing({ id: `uuid:${host}`, name: "Monitor", model: "LS27C902PAUXUF", host });
      }
      case "pair_again": {
        const known = paired.find((monitor) => monitor.id === said.monitorId);
        return known ? pairing(known) : { is: "problem", reason: "this computer is not paired with that Monitor" };
      }
      case "forget":
        paired = paired.filter((known) => known.id !== said.monitorId);
        return null;
    }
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

/** Presses the first button with these words on it, as somebody would. */
function press(...labels: string[]) {
  const buttons = [...document.querySelectorAll("button")];
  buttons.find((button) => labels.some((label) => button.textContent?.trim() === label))?.click();
}

// Either window starts listening once it is drawn.
setTimeout(() => {
  if (!inTheDeck) {
    void events.panelShown.emit(shown());
    return;
  }
  const asItWas = show === null || show === "forget" || show === "settings";
  void events.deckOpened.emit({ page: { is: asItWas ? "asItWas" : "addMonitor" } });
  // What follows a press, for the pages that only show after one.
  setTimeout(() => {
    if (show === "forget") {
      press("Forget…", "Unut…");
    } else if (show === "settings") {
      press("Settings", "Ayarlar");
    } else if (["waiting", "paired", "offer", "ipRemoteOff", "notApproved"].includes(show ?? "")) {
      press("Pair", "Eşleş");
    }
  }, 600);
}, 100);
