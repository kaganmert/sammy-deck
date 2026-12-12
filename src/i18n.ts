/**
 * The interface's words, in English and Turkish. The names of Capabilities
 * (Brightness, Volume, Mute, Input, Power) are the ones the Monitor's English
 * menu uses; they are not translated and so are not here.
 */
import type { Language } from "@/bindings";

const english = {
  asking: "Asking the Monitors…",
  askingThisOne: "Asking…",
  noMonitors: "No Monitor is paired yet.",
  pairFromTerminal: "Pair with one from a terminal:",
  notChanged: "The Monitor did not take that.",
  pairingsUnreadable: "The Pairings could not be read.",
  unavailable: "Unavailable right now",
  turnOff: "Turn Off",
  off: "Off",
  turnOn: "Turn On",
  turningOn: "Turning on…",
  unreachable: "Unreachable",
  unreachableWhy: "It may be unplugged, on another network, or have IP Remote switched off.",
  pairingEnded: "The Monitor has ended the Pairing.",
  pairAgain: "Pair again from a terminal:",
  couldNotAsk: "The Monitor could not be asked.",
};

const turkish: typeof english = {
  asking: "Monitörlere soruluyor…",
  askingThisOne: "Soruluyor…",
  noMonitors: "Henüz eşleşmiş bir monitör yok.",
  pairFromTerminal: "Terminalden biriyle eşleş:",
  notChanged: "Monitör bunu kabul etmedi.",
  pairingsUnreadable: "Eşleşmeler okunamadı.",
  unavailable: "Şu an kullanılamıyor",
  turnOff: "Kapat",
  off: "Kapalı",
  turnOn: "Aç",
  turningOn: "Açılıyor…",
  unreachable: "Ulaşılamıyor",
  unreachableWhy: "Fişi çekilmiş, başka bir ağda ya da IP Remote kapalı olabilir.",
  pairingEnded: "Monitör eşleşmeyi sonlandırmış.",
  pairAgain: "Terminalden yeniden eşleş:",
  couldNotAsk: "Monitöre sorulamadı.",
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
