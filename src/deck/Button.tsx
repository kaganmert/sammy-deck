import { cn } from "@/lib/utils";

/** A button of the Deck. `standsOut` is for the one a page is there for. */
export function Button({
  standsOut,
  className,
  ...props
}: React.ComponentProps<"button"> & { standsOut?: boolean }) {
  return (
    <button
      type="button"
      className={cn(
        "shrink-0 rounded-md px-3 leading-6 font-medium active:opacity-70 disabled:opacity-50",
        standsOut ? "bg-primary text-white" : "bg-muted text-foreground",
        className,
      )}
      {...props}
    />
  );
}
