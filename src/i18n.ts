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
  couldNotAsk: "The Monitor could not be asked.",
  monitors: "Monitors",
  addMonitor: "Add Monitor",
  model: "Model",
  address: "Address",
  forget: "Forget",
  forgetThisMonitor: "Forget this Monitor?",
  forgetWhy: "Pairing with it again takes somebody at the Monitor with its remote.",
  cancel: "Cancel",
  onThisNetwork: "On this network",
  searching: "Searching…",
  searchAgain: "Search Again",
  searchFailed: "The network could not be searched.",
  noneFound: "No Monitor was found. If yours is on and on this network, the network may be blocking the search: type its address below.",
  paired: "Paired",
  untested: "A TV. SammyDeck has only been tried with monitors.",
  pair: "Pair",
  pairAgain: "Pair Again",
  byAddress: "By address",
  byAddressWhy: "For a network that blocks the search. The Monitor shows its address in its network settings.",
  approveOn: (name: string) => `Approve the prompt on ${name} with its remote.`,
  pairedWith: (name: string) => `Paired with ${name}.`,
  notApproved: "The prompt on the Monitor was not approved.",
  ipRemoteOff: "IP Remote is turned off on this Monitor.",
  ipRemoteWhere: "Turn it on with the remote, in the Monitor's menu:",
  ipRemoteElsewhere: "On some Monitors it is under",
  noAnswerThere: "Nothing answered at that address.",
  notAMonitor: "What answered there is not a Samsung monitor.",
  notAnAddress: "That is not an address. Type the Monitor's IP address, such as 192.168.1.50.",
  notPaired: "The Pairing could not be made.",
};

const turkish: typeof english = {
  asking: "Monitörlere soruluyor…",
  askingThisOne: "Soruluyor…",
  noMonitors: "Henüz eşleşmiş bir monitör yok.",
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
  couldNotAsk: "Monitöre sorulamadı.",
  monitors: "Monitörler",
  addMonitor: "Monitör Ekle",
  model: "Model",
  address: "Adres",
  forget: "Unut",
  forgetThisMonitor: "Bu monitör unutulsun mu?",
  forgetWhy: "Yeniden eşleşmek için birinin monitörün başında, kumandasıyla onay vermesi gerekir.",
  cancel: "Vazgeç",
  onThisNetwork: "Bu ağda",
  searching: "Aranıyor…",
  searchAgain: "Yeniden Ara",
  searchFailed: "Ağ aranamadı.",
  noneFound: "Monitör bulunamadı. Monitörün açık ve bu ağdaysa ağ aramayı engelliyor olabilir: adresini aşağıya yaz.",
  paired: "Eşleşmiş",
  untested: "Bir TV. SammyDeck yalnızca monitörlerle denendi.",
  pair: "Eşleş",
  pairAgain: "Yeniden Eşleş",
  byAddress: "Adresle",
  byAddressWhy: "Aramayı engelleyen ağlar için. Monitör adresini ağ ayarlarında gösterir.",
  approveOn: (name: string) => `${name} ekranındaki isteği kumandasıyla onayla.`,
  pairedWith: (name: string) => `${name} ile eşleşildi.`,
  notApproved: "Monitördeki istek onaylanmadı.",
  ipRemoteOff: "Bu monitörde IP Remote kapalı.",
  ipRemoteWhere: "Kumandayla, monitörün menüsünden aç:",
  ipRemoteElsewhere: "Bazı monitörlerde şuradadır:",
  noAnswerThere: "O adreste cevap veren olmadı.",
  notAMonitor: "Orada cevap veren şey bir Samsung monitörü değil.",
  notAnAddress: "Bu bir adres değil. Monitörün IP adresini yaz, örneğin 192.168.1.50.",
  notPaired: "Eşleşme yapılamadı.",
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
