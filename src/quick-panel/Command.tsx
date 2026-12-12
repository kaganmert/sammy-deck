/** Something to type into a terminal. */
export function Command({ children }: { children: React.ReactNode }) {
  return (
    <code className="mt-1.5 inline-block rounded-md bg-muted px-1.5 py-0.5 font-mono text-[12px] text-foreground select-text">
      {children}
    </code>
  );
}
