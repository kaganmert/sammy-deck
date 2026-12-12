import { useState } from "react";
import { commands } from "@/bindings";
import { words } from "@/i18n";
import { Button } from "./Button";

/** The offer of launch at login that comes with the first Pairing made in the app. */
export function LaunchAtLoginOffer({ onAnswered }: { onAnswered: () => void }) {
  const [problem, setProblem] = useState<string | null>(null);

  return (
    <div role="group" aria-label={words.launchAtLogin} className="mb-4 max-w-xl rounded-lg bg-muted/60 p-3">
      <p>{words.launchAtLoginOffer}</p>
      <p className="mt-1 text-muted-foreground">
        {words.launchAtLoginWhy} {words.launchAtLoginLater}
      </p>
      <div className="mt-3 flex gap-2">
        <Button onClick={onAnswered}>{words.notNow}</Button>
        <Button
          standsOut
          onClick={() => commands.launchAtLogin(true).then(onAnswered, (problem) => setProblem(String(problem)))}
        >
          {words.launchAtLoginYes}
        </Button>
      </div>
      {problem && <p className="mt-2 text-muted-foreground select-text">{problem}</p>}
    </div>
  );
}
