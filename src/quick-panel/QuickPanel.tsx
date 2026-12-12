import { useEffect, useRef, useState } from "react";
import { commands, events } from "@/bindings";
import type { Card_Serialize as Card, PanelShown_Serialize as PanelShown } from "@/bindings";
import { words } from "@/i18n";
import { MonitorCard } from "./MonitorCard";

/** The Quick Panel: a card for each paired Monitor. */
export function QuickPanel() {
  const [shown, setShown] = useState<PanelShown | null>(null);
  const content = useRef<HTMLDivElement>(null);

  // The panel is told what to show each time it has asked the Monitors, which
  // it does for as long as it is open.
  useEffect(() => {
    const listening = events.panelShown.listen((event) => setShown(event.payload));
    return () => {
      void listening.then((stop) => stop());
    };
  }, []);

  // The window is as tall as what is in it.
  useEffect(() => {
    const element = content.current;
    if (!element) {
      return;
    }
    const observer = new ResizeObserver(() => void commands.fitPanel(element.offsetHeight));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    function closeOnEscape(event: KeyboardEvent) {
      if (event.key === "Escape") {
        void commands.closePanel();
      }
    }
    window.addEventListener("keydown", closeOnEscape);
    return () => window.removeEventListener("keydown", closeOnEscape);
  }, []);

  // A change made on a card answers with what the card shows then, ahead of
  // the next time the panel is told.
  function show(card: Card) {
    setShown(
      (shown) =>
        shown && { ...shown, cards: shown.cards.map((other) => (other.monitorId === card.monitorId ? card : other)) },
    );
  }

  return (
    <div ref={content} className="flex flex-col gap-2 bg-panel p-2 font-sans">
      <Content shown={shown} show={show} />
    </div>
  );
}

function Content({ shown, show }: { shown: PanelShown | null; show: (card: Card) => void }) {
  if (shown === null) {
    return <Note>{words.asking}</Note>;
  }
  if (shown.problem) {
    return (
      <Note>
        {words.pairingsUnreadable}
        <span className="mt-1 block select-text">{shown.problem}</span>
      </Note>
    );
  }
  if (shown.cards.length === 0) {
    return (
      <Note>
        <span className="block font-semibold text-foreground">{words.noMonitors}</span>
        <button
          type="button"
          className="mt-2 rounded-full bg-primary px-3 text-[12px] leading-6 font-medium text-white active:opacity-70"
          onClick={() => void commands.openDeck("addMonitor")}
        >
          {words.addMonitor}
        </button>
      </Note>
    );
  }
  return shown.cards.map((card) => <MonitorCard key={card.monitorId} card={card} show={show} />);
}

function Note({ children }: { children: React.ReactNode }) {
  return <p className="px-2 py-2.5 text-[13px] leading-5 text-muted-foreground">{children}</p>;
}
