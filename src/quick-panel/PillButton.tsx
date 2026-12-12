import { cn } from "@/lib/utils";

/** The one thing to press where the panel has no controls to show. */
export function PillButton({
  standsOut,
  className,
  ...props
}: React.ComponentProps<"button"> & { standsOut?: boolean }) {
  return (
    <button
      type="button"
      className={cn(
        "shrink-0 rounded-full px-3 text-[12px] leading-6 font-medium active:opacity-70 disabled:opacity-50",
        standsOut ? "bg-primary text-white" : "bg-muted text-foreground",
        className,
      )}
      {...props}
    />
  );
}
