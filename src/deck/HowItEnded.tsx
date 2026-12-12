import type { PairingAttempt } from "@/bindings";
import { words } from "@/i18n";

/** How an attempt at a Pairing ended, and what to do about it where that is known. */
export function HowItEnded({ attempt }: { attempt: PairingAttempt }) {
  switch (attempt.is) {
    case "paired":
      return <p>{words.pairedWith(attempt.monitor.name)}</p>;
    case "notApproved":
      return <p>{words.notApproved}</p>;
    case "ipRemoteOff":
      return (
        <>
          <p>{words.ipRemoteOff}</p>
          <p className="mt-1 text-muted-foreground">{words.ipRemoteWhere}</p>
          {/* The Monitor's own menu, in the words it uses. */}
          <p className="mt-1 select-text">Settings › All Settings › Connection › Network › Expert Settings › IP Remote</p>
          <p className="mt-1 text-muted-foreground">
            {words.ipRemoteElsewhere}{" "}
            <span className="text-foreground select-text">Settings › General › Network › Expert Settings</span>
          </p>
        </>
      );
    case "noAnswer":
      return <p>{words.noAnswerThere}</p>;
    case "notAMonitor":
      return <p>{words.notAMonitor}</p>;
    case "notAnAddress":
      return <p>{words.notAnAddress}</p>;
    case "problem":
      return (
        <>
          <p>{words.notPaired}</p>
          <p className="mt-1 text-muted-foreground select-text">{attempt.reason}</p>
        </>
      );
  }
}
