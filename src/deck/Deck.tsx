import { useEffect, useState } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { commands, events } from "@/bindings";
import type { Monitor, PairingAttempt } from "@/bindings";
import { words } from "@/i18n";
import { cn } from "@/lib/utils";
import { AddMonitor } from "./AddMonitor";
import { HowItEnded } from "./HowItEnded";
import { LaunchAtLoginOffer } from "./LaunchAtLoginOffer";
import { MonitorPage } from "./MonitorPage";
import { SettingsPage } from "./SettingsPage";

/** The page that is asked for: a Monitor's, by its id, Add Monitor or Settings. */
type Asked = { monitorId: string } | "addMonitor" | "settings" | null;

/** Starts a Pairing with the Monitor of that name, and shows how it goes. */
export type Pair = (name: string, attempt: Promise<PairingAttempt>) => void;

/** The Deck: the paired Monitors, Add Monitor and Settings in a sidebar, and the page of the one chosen. */
export function Deck() {
  const [monitors, setMonitors] = useState<Monitor[]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  const [asked, setAsked] = useState<Asked>(null);
  // The window is there from the start and hidden. Nothing is looked for on
  // the network before somebody has opened it.
  const [opened, setOpened] = useState(false);
  // Counts the times the Deck was opened, so that Add Monitor searches again each time.
  const [openings, setOpenings] = useState(0);
  // One Pairing at a time, whichever page it was started from and whichever
  // page is shown when it ends: the name of the Monitor whose prompt is up.
  const [pairingWith, setPairingWith] = useState<string | null>(null);
  const [ended, setEnded] = useState<PairingAttempt | null>(null);
  // Launch at login is offered with the first Pairing made in the app. An
  // offer that is left unanswered is not made again either.
  const [offered, setOffered] = useState(false);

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
      setOpened(true);
      setOpenings((openings) => openings + 1);
      const page = event.payload.page;
      if (page.is === "addMonitor") {
        setAsked("addMonitor");
      } else if (page.is === "monitor") {
        setAsked({ monitorId: page.monitorId });
      }
    });
    // Pairings change outside the Deck too: `sammy pair` makes and forgets them.
    function reread() {
      setOpened(true);
      void readMonitors();
    }
    window.addEventListener("focus", reread);
    // At a launch with no paired Monitor the window is open before this is
    // there to be told so.
    void getCurrentWebviewWindow()
      .isVisible()
      .then((visible) => visible && setOpened(true));
    return () => {
      window.removeEventListener("focus", reread);
      void listening.then((stop) => stop());
    };
  }, []);

  const pair: Pair = (name, attempt) => {
    setPairingWith(name);
    setEnded(null);
    attempt
      .then(
        async (attempt) => {
          if (attempt.is === "paired") {
            await readMonitors();
            setAsked({ monitorId: attempt.monitor.id });
            // An offer that is still there stays, whatever came after it.
            if (attempt.offersLaunchAtLogin) {
              setOffered(true);
            }
          }
          setEnded(attempt);
        },
        (problem) => setEnded({ is: "problem", reason: String(problem) }),
      )
      .finally(() => setPairingWith(null));
  };

  function go(asked: Asked) {
    setAsked(asked);
    // What the last Pairing came to has been read by now.
    setEnded(null);
    setOffered(false);
  }

  // A Monitor that was asked for and is no longer paired gives way to the
  // first one, and with none paired Add Monitor is where the Deck starts.
  const monitor =
    asked === "addMonitor" || asked === "settings"
      ? null
      : (monitors.find((monitor) => monitor.id === asked?.monitorId) ?? monitors[0] ?? null);
  const busy = pairingWith !== null;

  return (
    <div className="flex h-screen font-sans text-[13px] leading-5 text-foreground">
      <nav className="flex w-52 shrink-0 flex-col gap-0.5 overflow-y-auto border-r border-ring bg-muted/40 p-2">
        <h2 className="px-2 pt-1 pb-1 text-[11px] font-semibold text-muted-foreground">{words.monitors}</h2>
        {monitors.map((listed) => (
          <SidebarItem key={listed.id} chosen={listed.id === monitor?.id} onClick={() => go({ monitorId: listed.id })}>
            {listed.name}
          </SidebarItem>
        ))}
        <SidebarItem chosen={monitor === null && asked !== "settings"} onClick={() => go("addMonitor")}>
          + {words.addMonitor}
        </SidebarItem>
        <SidebarItem className="mt-auto" chosen={asked === "settings"} onClick={() => go("settings")}>
          {words.settings}
        </SidebarItem>
      </nav>

      <main className="min-w-0 flex-1 overflow-y-auto p-6">
        {problem && (
          <p className="mb-4 text-muted-foreground">
            {words.pairingsUnreadable} <span className="select-text">{problem}</span>
          </p>
        )}
        {pairingWith !== null && (
          <p role="status" className="mb-4 max-w-xl rounded-lg bg-primary/15 p-3">
            {words.approveOn(pairingWith)}
          </p>
        )}
        {ended && (
          <div role={ended.is === "paired" ? "status" : "alert"} className="mb-4 max-w-xl rounded-lg bg-muted/60 p-3">
            <HowItEnded attempt={ended} />
          </div>
        )}
        {offered && <LaunchAtLoginOffer onAnswered={() => setOffered(false)} />}
        {opened &&
          (asked === "settings" ? (
            <SettingsPage />
          ) : monitor ? (
            <MonitorPage
              key={monitor.id}
              monitor={monitor}
              busy={busy}
              pair={pair}
              reread={() => void readMonitors()}
              onForgotten={() => {
                go(null);
                void readMonitors();
              }}
            />
          ) : (
            <AddMonitor key={openings} busy={busy} pair={pair} />
          ))}
      </main>
    </div>
  );
}

function SidebarItem({
  chosen,
  onClick,
  className,
  children,
}: {
  chosen: boolean;
  onClick: () => void;
  className?: string;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      aria-current={chosen ? "page" : undefined}
      onClick={onClick}
      className={cn(
        "w-full shrink-0 truncate rounded-md px-2 py-1 text-left",
        chosen ? "bg-primary text-white" : "text-foreground hover:bg-muted",
        className,
      )}
    >
      {children}
    </button>
  );
}
