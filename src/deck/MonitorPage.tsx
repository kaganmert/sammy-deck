import { useState } from "react";
import { commands } from "@/bindings";
import type { Monitor } from "@/bindings";
import { words } from "@/i18n";
import { Button } from "./Button";
import type { Pair } from "./Deck";

/** What a paired Monitor is, and the ways to pair with it again and to forget it. */
export function MonitorPage({
  monitor,
  busy,
  pair,
  reread,
  onForgotten,
}: {
  monitor: Monitor;
  /** Whether a Pairing is waiting to be approved. */
  busy: boolean;
  pair: Pair;
  /** Reads the paired Monitors again. */
  reread: () => void;
  onForgotten: () => void;
}) {
  const [asking, setAsking] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  function forget() {
    commands.forget(monitor.id).then(onForgotten, (problem) => {
      setProblem(String(problem));
      // Part of it may be gone all the same.
      reread();
    });
  }

  return (
    <article>
      <h1 className="text-[20px] leading-7 font-semibold">{monitor.name}</h1>
      <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
        <dt className="text-muted-foreground">{words.model}</dt>
        <dd className="select-text">{monitor.model}</dd>
        <dt className="text-muted-foreground">{words.address}</dt>
        <dd className="select-text">{monitor.host}</dd>
      </dl>

      <div className="mt-6">
        {asking ? (
          // Asked first: pairing again takes somebody at the Monitor with its remote.
          <div role="alertdialog" aria-label={words.forget} className="max-w-md rounded-lg bg-muted/60 p-3">
            <p>{words.forgetThisMonitor}</p>
            <p className="mt-1 text-muted-foreground">{words.forgetWhy}</p>
            <div className="mt-3 flex gap-2">
              <Button onClick={() => setAsking(false)}>{words.cancel}</Button>
              <Button standsOut disabled={busy} onClick={forget}>
                {words.forget}
              </Button>
            </div>
          </div>
        ) : (
          <div className="flex gap-2">
            <Button disabled={busy} onClick={() => pair(monitor.name, commands.pairAgain(monitor.id))}>
              {words.pairAgain}
            </Button>
            <Button disabled={busy} onClick={() => setAsking(true)}>
              {words.forget}…
            </Button>
          </div>
        )}
        {problem && <p className="mt-2 text-muted-foreground select-text">{problem}</p>}
      </div>
    </article>
  );
}
