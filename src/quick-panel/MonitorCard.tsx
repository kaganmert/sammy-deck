import { useEffect, useRef, useState } from "react";
import { commands } from "@/bindings";
import type { Card, Level } from "@/bindings";
import { Slider } from "@/components/ui/slider";
import { words } from "@/i18n";

/** One Monitor in the Quick Panel. */
export function MonitorCard({ card }: { card: Card }) {
  return (
    <section className="rounded-xl bg-card px-3 pt-2.5 pb-3 ring-[0.5px] ring-ring">
      <h2 className="truncate text-[13px] leading-5 font-semibold text-foreground">{card.name}</h2>
      {card.brightness ? (
        <Brightness monitorId={card.monitorId} read={card.brightness} />
      ) : (
        <p className="text-[12px] leading-5 text-muted-foreground">
          {card.asking ? words.askingThisOne : words.noAnswer}
        </p>
      )}
    </section>
  );
}

/**
 * The Brightness slider. The knob follows the pointer while it is held; the
 * number is always what the Monitor last answered.
 */
function Brightness({ monitorId, read }: { monitorId: string; read: Level }) {
  const [answered, setAnswered] = useState(read.value);
  const [dragged, setDragged] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  const held = useRef(false);
  const onTheirWay = useRef(0);

  // Each time the panel is told what to show, `read` is new. It counts unless
  // the slider is held or a change made here is still on its way, which it may
  // be older than. Letting go of the slider is not news: the number then stays
  // what the Monitor answered to the slider.
  useEffect(() => {
    if (!held.current && onTheirWay.current === 0) {
      setAnswered(read.value);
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
      .slideBrightness(monitorId, position)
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
      <div className="flex items-baseline justify-between text-[12px] leading-5 text-muted-foreground">
        <span id={`${monitorId}-brightness`}>{words.brightness}</span>
        <output className="tabular-nums">{answered}</output>
      </div>
      <Slider
        className="mt-1"
        aria-labelledby={`${monitorId}-brightness`}
        min={read.min}
        max={read.max}
        value={dragged ?? answered}
        onValueChange={slide}
        onValueCommitted={release}
      />
      {failed && <p className="mt-1.5 text-[12px] leading-4 text-muted-foreground">{words.notChanged}</p>}
    </div>
  );
}
