import { useEffect, useState } from "react";
import { commands, events } from "@/bindings";
import type { Monitor } from "@/bindings";
import { words } from "@/i18n";
import { cn } from "@/lib/utils";
import { AddMonitor } from "./AddMonitor";
import { MonitorPage } from "./MonitorPage";

/** The page that is asked for: a Monitor's, by its id, or Add Monitor. */
type Asked = { monitorId: string } | "addMonitor" | null;

/** The Deck: the paired Monitors and Add Monitor in a sidebar, and the page of the one chosen. */
export function Deck() {
  const [monitors, setMonitors] = useState<Monitor[]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  const [asked, setAsked] = useState<Asked>(null);
  // Counts the times the Deck was opened, so that Add Monitor searches again each time.
  const [openings, setOpenings] = useState(0);

  function readMonitors() {
    return commands.pairedMonitors().then(
      (monitors) => {
        setMonitors(monitors);
        setProblem(null);
      },
      (problem) => setProblem(String(problem)),
    );
  }

  useEffect(() => {
    void readMonitors();
    const listening = events.deckOpened.listen((event) => {
      void readMonitors();
      setOpenings((openings) => openings + 1);
      if (event.payload.page === "addMonitor") {
        setAsked("addMonitor");
      }
    });
    // Pairings change outside the Deck too: `sammy pair` makes and forgets them.
    const reread = () => void readMonitors();
    window.addEventListener("focus", reread);
    return () => {
      window.removeEventListener("focus", reread);
      void listening.then((stop) => stop());
    };
  }, []);

  // A Monitor that was asked for and is no longer paired gives way to the
  // first one, and with none paired there is only Add Monitor.
  const monitor =
    asked === "addMonitor" ? null : (monitors.find((monitor) => monitor.id === asked?.monitorId) ?? monitors[0] ?? null);

  return (
    <div className="flex h-screen font-sans text-[13px] leading-5 text-foreground">
      <nav className="flex w-52 shrink-0 flex-col gap-0.5 overflow-y-auto border-r border-ring bg-muted/40 p-2">
        <h2 className="px-2 pt-1 pb-1 text-[11px] font-semibold text-muted-foreground">{words.monitors}</h2>
        {monitors.map((listed) => (
          <SidebarItem
            key={listed.id}
            chosen={listed.id === monitor?.id}
            onClick={() => setAsked({ monitorId: listed.id })}
          >
            {listed.name}
          </SidebarItem>
        ))}
        <SidebarItem chosen={monitor === null} onClick={() => setAsked("addMonitor")}>
          + {words.addMonitor}
        </SidebarItem>
      </nav>

      <main className="min-w-0 flex-1 overflow-y-auto p-6">
        {problem && (
          <p className="mb-4 text-muted-foreground">
            {words.pairingsUnreadable} <span className="select-text">{problem}</span>
          </p>
        )}
        {monitor ? (
          <MonitorPage
            key={monitor.id}
            monitor={monitor}
            onForgotten={() => {
              setAsked(null);
              void readMonitors();
            }}
          />
        ) : (
          <AddMonitor
            key={openings}
            onPaired={(paired) => {
              setAsked({ monitorId: paired.id });
              void readMonitors();
            }}
          />
        )}
      </main>
    </div>
  );
}

function SidebarItem({
  chosen,
  onClick,
  children,
}: {
  chosen: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      aria-current={chosen ? "page" : undefined}
      onClick={onClick}
      className={cn(
        "w-full truncate rounded-md px-2 py-1 text-left",
        chosen ? "bg-primary text-white" : "text-foreground hover:bg-muted",
      )}
    >
      {children}
    </button>
  );
}
