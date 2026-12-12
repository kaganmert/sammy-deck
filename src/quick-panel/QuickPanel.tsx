import { useEffect, useRef, useState } from "react";
import { commands, events } from "@/bindings";
import type { PanelShown } from "@/bindings";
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

  return (
    <div ref={content} className="flex flex-col gap-2 bg-panel p-2 font-sans">
      <Content shown={shown} />
    </div>
  );
}

function Content({ shown }: { shown: PanelShown | null }) {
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
        <span className="mt-1 block">{words.pairFromTerminal}</span>
        <code className="mt-1.5 inline-block rounded-md bg-muted px-1.5 py-0.5 font-mono text-[12px] text-foreground select-text">
          sammy pair
        </code>
      </Note>
    );
  }
  return shown.cards.map((card) => <MonitorCard key={card.monitorId} card={card} />);
}

function Note({ children }: { children: React.ReactNode }) {
  return <p className="px-2 py-2.5 text-[13px] leading-5 text-muted-foreground">{children}</p>;
}
