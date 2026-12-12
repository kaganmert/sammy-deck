import { cn } from "@/lib/utils";

/** A switch of the Deck: something that is on or off. */
export function Switch({
  on,
  className,
  ...props
}: Omit<React.ComponentProps<"button">, "role" | "type"> & { on: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      className={cn(
        "relative h-5 w-9 shrink-0 rounded-full transition-colors disabled:opacity-50",
        on ? "bg-primary" : "bg-muted",
        className,
      )}
      {...props}
    >
      <span
        className={cn(
          "absolute top-0.5 left-0.5 size-4 rounded-full bg-white shadow transition-transform",
          on && "translate-x-4",
        )}
      />
    </button>
  );
}
