/**
 * The interface's words, in English and Turkish. The names of Capabilities are
 * the ones the Monitor's English menu uses and are not translated.
 */
import type { Language } from "@/bindings";

const english = {
  brightness: "Brightness",
  asking: "Asking the Monitors…",
  askingThisOne: "Asking…",
  noMonitors: "No Monitor is paired yet.",
  pairFromTerminal: "Pair with one from a terminal:",
  noAnswer: "No answer",
  notChanged: "The Monitor did not answer.",
  pairingsUnreadable: "The Pairings could not be read.",
};

const turkish: typeof english = {
  brightness: "Brightness",
  asking: "Monitörlere soruluyor…",
  askingThisOne: "Soruluyor…",
  noMonitors: "Henüz eşleşmiş bir monitör yok.",
  pairFromTerminal: "Terminalden biriyle eşleş:",
  noAnswer: "Cevap yok",
  notChanged: "Monitör cevap vermedi.",
  pairingsUnreadable: "Eşleşmeler okunamadı.",
};

/** The interface's words in the language it is in. English until told otherwise. */
export let words = english;

/**
 * Puts the interface in `language`. The Rust side says which: it is the one
 * that knows the operating system's language, and the menu it draws must agree
 * with the interface.
 */
export function speak(language: Language) {
  words = language === "tr" ? turkish : english;
  document.documentElement.lang = language;
}
