/**
 * The interface's words, in English and Turkish. The names of Capabilities are
 * the ones the Monitor's English menu uses and are not translated.
 */
const english = {
  brightness: "Brightness",
  asking: "Asking the Monitors…",
  noMonitors: "No Monitor is paired yet.",
  pairFromTerminal: "Pair with one from a terminal:",
  noAnswer: "No answer",
  notChanged: "The Monitor did not answer.",
  pairingsUnreadable: "The Pairings could not be read.",
};

const turkish: typeof english = {
  brightness: "Brightness",
  asking: "Monitörlere soruluyor…",
  noMonitors: "Henüz eşleşmiş bir monitör yok.",
  pairFromTerminal: "Terminalden biriyle eşleş:",
  noAnswer: "Cevap yok",
  notChanged: "Monitör cevap vermedi.",
  pairingsUnreadable: "Eşleşmeler okunamadı.",
};

const followsTurkish = navigator.language.toLowerCase().startsWith("tr");

/** The language the interface is in: the operating system's, if it is one of the two. */
export const language = followsTurkish ? "tr" : "en";

/** The interface's words in that language. */
export const words = followsTurkish ? turkish : english;
