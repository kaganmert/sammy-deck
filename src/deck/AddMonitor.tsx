import { useEffect, useState } from "react";
import { commands } from "@/bindings";
import type { Found } from "@/bindings";
import { words } from "@/i18n";
import { Button } from "./Button";
import type { Pair } from "./Deck";

/** Finds the Monitors on the network and pairs with the one chosen, or with one at a typed address. */
export function AddMonitor({
  busy,
  pair,
}: {
  /** Whether a Pairing is waiting to be approved. */
  busy: boolean;
  pair: Pair;
}) {
  // Nothing while the network is being searched.
  const [found, setFound] = useState<Found[] | null>(null);
  const [searchProblem, setSearchProblem] = useState<string | null>(null);
  const [typed, setTyped] = useState("");

  function search() {
    setFound(null);
    setSearchProblem(null);
    commands.findMonitors().then(setFound, (problem) => {
      setFound([]);
      setSearchProblem(String(problem));
    });
  }

  useEffect(search, []);

  return (
    <article className="max-w-xl">
      <h1 className="text-[20px] leading-7 font-semibold">{words.addMonitor}</h1>

      <section className="mt-5">
        <div className="flex items-center gap-2">
          <h2 className="flex-1 font-semibold">{words.onThisNetwork}</h2>
          <Button disabled={found === null} onClick={search}>
            {words.searchAgain}
          </Button>
        </div>
        {found === null && <p className="mt-2 text-muted-foreground">{words.searching}</p>}
        {searchProblem !== null && (
          <p className="mt-2 text-muted-foreground">
            {words.searchFailed} <span className="select-text">{searchProblem}</span>
          </p>
        )}
        {searchProblem === null && found?.length === 0 && (
          <p className="mt-2 text-muted-foreground">{words.noneFound}</p>
        )}
        {found && found.length > 0 && (
          <ul className="mt-2 divide-y divide-ring rounded-lg bg-card ring-[0.5px] ring-ring">
            {found.map((monitor) => (
              <li key={monitor.id} className="flex items-center gap-3 px-3 py-2">
                <div className="min-w-0 flex-1">
                  <p className="truncate font-medium">{monitor.name}</p>
                  <p className="truncate text-[12px] text-muted-foreground">
                    {monitor.model} · {monitor.address.host}
                  </p>
                  {monitor.untested && <p className="text-[12px] text-muted-foreground">{words.untested}</p>}
                </div>
                {monitor.paired && <span className="text-[12px] text-muted-foreground">{words.paired}</span>}
                <Button
                  standsOut={!monitor.paired}
                  disabled={busy}
                  onClick={() => pair(monitor.name, commands.pairWith(monitor.address))}
                >
                  {monitor.paired ? words.pairAgain : words.pair}
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="mt-6">
        <h2 className="font-semibold">{words.byAddress}</h2>
        <p className="mt-1 text-muted-foreground">{words.byAddressWhy}</p>
        <form
          className="mt-2 flex gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            pair(typed.trim(), commands.pairAt(typed));
          }}
        >
          <input
            aria-label={words.address}
            className="min-w-0 flex-1 rounded-md bg-card px-2 leading-6 ring-[0.5px] ring-ring outline-none select-text placeholder:text-muted-foreground focus-visible:ring-2 focus-visible:ring-primary"
            placeholder="192.168.1.50"
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
          />
          <Button type="submit" disabled={busy || typed.trim() === ""}>
            {words.pair}
          </Button>
        </form>
      </section>
    </article>
  );
}
