import { useEffect, useRef, useState } from "react";
import { commands } from "@/bindings";
import type { Card_Serialize as Card, Control_Serialize as Control, Inputs, Level, Slider as Which } from "@/bindings";
import { MutedIcon, PowerIcon, SoundIcon } from "@/components/ui/icons";
import { Slider } from "@/components/ui/slider";
import { words } from "@/i18n";
import { cn } from "@/lib/utils";

/** What a card is told to show after something on it was changed. */
type Show = (card: Card) => void;

/** One Monitor in the Quick Panel. */
export function MonitorCard({ card, show }: { card: Card; show: Show }) {
  const [changing, setChanging] = useState(false);
  const [failed, setFailed] = useState(false);
  const state = card.state;

  // That a change was not taken is said until the card is next told what to
  // show, which an open panel is every few seconds.
  useEffect(() => setFailed(false), [card]);

  const mute = state.is === "on" && state.mute.exists && (
    <RoundButton
      label="Mute"
      pressed={state.mute.value === true}
      disabled={changing || state.mute.value === null}
      onClick={() => change(commands.mute(card.monitorId, state.mute.value !== true))}
    >
      {state.mute.value === true ? <MutedIcon /> : <SoundIcon />}
    </RoundButton>
  );

  /** Waits for a change that answers with the Monitor's card, and shows that. */
  function change(asked: Promise<Card>) {
    setChanging(true);
    asked
      .then((card) => {
        setFailed(false);
        show(card);
      })
      .catch(() => setFailed(true))
      .finally(() => setChanging(false));
  }

  return (
    <section className="rounded-xl bg-card px-3 pt-2.5 pb-3 ring-[0.5px] ring-ring">
      <header className="flex items-center gap-2">
        <h2 className="min-w-0 flex-1 truncate text-[13px] leading-5 font-semibold text-foreground">{card.name}</h2>
        {state.is === "on" && state.power.exists && (
          <RoundButton
            label="Power"
            title={state.power.value === null ? words.unavailable : words.turnOff}
            disabled={changing || state.power.value === null}
            onClick={() => change(commands.turn(card.monitorId, false))}
          >
            <PowerIcon />
          </RoundButton>
        )}
      </header>

      {state.is === "asking" && <Line>{words.askingThisOne}</Line>}

      {state.is === "on" && (
        <>
          <Range monitorId={card.monitorId} which="brightness" name="Brightness" control={state.brightness} />
          <Range monitorId={card.monitorId} which="volume" name="Volume" control={state.volume}>
            {mute}
          </Range>
          {mute && !state.volume.exists && (
            // A Monitor that can be muted and has no volume to set.
            <div className="mt-2 flex items-center gap-2 text-[12px] leading-5 text-muted-foreground">
              <span className="flex-1">Mute</span>
              {mute}
            </div>
          )}
          <InputOf
            control={state.input}
            disabled={changing}
            onChosen={(input) => change(commands.showInput(card.monitorId, input))}
          />
        </>
      )}

      {state.is === "off" && (
        <div className="mt-1 flex items-center justify-between gap-2">
          <Line>{words.off}</Line>
          <PillButton disabled={changing} onClick={() => change(commands.turn(card.monitorId, true))}>
            {changing ? words.turningOn : words.turnOn}
          </PillButton>
        </div>
      )}

      {state.is === "unreachable" && (
        <>
          <Line>{words.unreachable}</Line>
          <Line>{words.unreachableWhy}</Line>
        </>
      )}

      {state.is === "pairingEnded" && (
        <div className="mt-1 flex items-center justify-between gap-2">
          <Line>{words.pairingEnded}</Line>
          <PillButton onClick={() => void commands.openDeck("addMonitor")}>{words.pairAgain}</PillButton>
        </div>
      )}

      {state.is === "problem" && (
        <>
          <Line>{words.couldNotAsk}</Line>
          <p className="text-[12px] leading-4 text-muted-foreground select-text">{state.reason}</p>
        </>
      )}

      {failed && <Line>{words.notChanged}</Line>}
    </section>
  );
}

/** The one thing to press on a card that has no controls. */
function PillButton(props: React.ComponentProps<"button">) {
  return (
    <button
      type="button"
      className="shrink-0 rounded-full bg-muted px-3 text-[12px] leading-6 font-medium text-foreground active:opacity-70 disabled:opacity-50"
      {...props}
    />
  );
}

function Line({ children }: { children: React.ReactNode }) {
  return <p className="text-[12px] leading-5 text-muted-foreground">{children}</p>;
}

/** A small round button with a mark in it. `pressed` makes it a switch that is on. */
function RoundButton({
  label,
  title,
  pressed,
  disabled,
  onClick,
  children,
}: {
  label: string;
  title?: string;
  pressed?: boolean;
  disabled?: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      aria-pressed={pressed}
      title={title ?? label}
      disabled={disabled}
      onClick={onClick}
      className={cn(
        "size-[22px] shrink-0 rounded-full p-1 active:opacity-70 disabled:opacity-50",
        pressed ? "bg-primary text-white" : "bg-muted text-foreground",
      )}
    >
      {children}
    </button>
  );
}

/** The slider of a range, with its name and, after the name, whatever goes with it. */
function Range({
  monitorId,
  which,
  name,
  control,
  children,
}: {
  monitorId: string;
  which: Which;
  name: string;
  control: Control<Level>;
  children?: React.ReactNode;
}) {
  if (!control.exists) {
    return null;
  }
  if (control.value === null) {
    // Unavailable: there, and not to be used. What goes with it may still be.
    return (
      <div className="mt-1" title={words.unavailable}>
        <div className="flex items-center gap-2 text-[12px] leading-5 text-muted-foreground">
          <span className="flex-1 opacity-45">{name}</span>
          {children}
          <span className="min-w-5 text-right opacity-45">—</span>
        </div>
        <Slider className="mt-1 opacity-45" aria-label={name} min={0} max={1} value={0} disabled />
      </div>
    );
  }
  return (
    <Sliding monitorId={monitorId} which={which} name={name} read={control.value}>
      {children}
    </Sliding>
  );
}

/**
 * A slider that changes the Monitor while it is dragged. The knob follows the
 * pointer while it is held; the number is always what the Monitor last
 * answered.
 */
function Sliding({
  monitorId,
  which,
  name,
  read,
  children,
}: {
  monitorId: string;
  which: Which;
  name: string;
  read: Level;
  children?: React.ReactNode;
}) {
  const [answered, setAnswered] = useState(read.value);
  const [dragged, setDragged] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  const held = useRef(false);
  const onTheirWay = useRef(0);
  const labelled = `${monitorId}-${which}`;

  // Each time the panel is told what to show, `read` is new. It counts unless
  // the slider is held or a change made here is still on its way, which it may
  // be older than. Letting go of the slider is not news: the number then stays
  // what the Monitor answered to the slider.
  useEffect(() => {
    if (!held.current && onTheirWay.current === 0) {
      setAnswered(read.value);
      setFailed(false);
    }
  }, [read]);

  function settle() {
    if (!held.current && onTheirWay.current === 0) {
      setDragged(null);
    }
  }

  function slide(position: number) {
    held.current = true;
    setDragged(position);
    onTheirWay.current += 1;
    commands
      .slide(monitorId, which, position)
      .then((level) => {
        // Nothing comes back for a position that a later one took the place of.
        if (level) {
          setAnswered(level.value);
        }
        setFailed(false);
      })
      .catch(() => setFailed(true))
      .finally(() => {
        onTheirWay.current -= 1;
        settle();
      });
  }

  function release() {
    held.current = false;
    settle();
  }

  return (
    <div className="mt-1">
      <div className="flex items-center gap-2 text-[12px] leading-5 text-muted-foreground">
        <span id={labelled} className="flex-1">
          {name}
        </span>
        {children}
        <output className="min-w-5 text-right tabular-nums">{answered}</output>
      </div>
      <Slider
        className="mt-1"
        aria-labelledby={labelled}
        min={read.min}
        max={read.max}
        value={dragged ?? answered}
        onValueChange={slide}
        onValueCommitted={release}
      />
      {failed && <Line>{words.notChanged}</Line>}
    </div>
  );
}

/** The Input the Monitor is showing, and a choice of Inputs when there is one. */
function InputOf({
  control,
  disabled,
  onChosen,
}: {
  control: Control<Inputs>;
  disabled: boolean;
  onChosen: (input: string) => void;
}) {
  if (!control.exists) {
    return null;
  }
  const inputs = control.value;
  return (
    <div
      className={cn("mt-2 flex items-center gap-2 text-[12px] leading-5 text-muted-foreground", !inputs && "opacity-45")}
      title={inputs ? undefined : words.unavailable}
    >
      <span className="flex-1">Input</span>
      {inputs && inputs.choices.length > 0 ? (
        <select
          aria-label="Input"
          className="max-w-[60%] rounded-md bg-muted px-1.5 text-[12px] leading-5 text-foreground disabled:opacity-50"
          value={inputs.showing}
          disabled={disabled}
          onChange={(event) => onChosen(event.target.value)}
        >
          {inputs.choices.map((input) => (
            <option key={input}>{input}</option>
          ))}
        </select>
      ) : (
        <span className="truncate text-foreground">{inputs ? inputs.showing : "—"}</span>
      )}
    </div>
  );
}
