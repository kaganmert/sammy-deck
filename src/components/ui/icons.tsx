/** The few marks the interface needs, drawn in the colour of the text around them. */
function Icon({ children }: { children: React.ReactNode }) {
  return (
    <svg
      viewBox="0 0 24 24"
      className="size-full"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export function PowerIcon() {
  return (
    <Icon>
      <path d="M12 3v9" />
      <path d="M6.3 6.8a8 8 0 1 0 11.4 0" />
    </Icon>
  );
}

const speaker = <path d="M4 9.5v5h3.5l4.5 4v-13l-4.5 4H4z" fill="currentColor" strokeWidth="1.5" />;

export function SoundIcon() {
  return (
    <Icon>
      {speaker}
      <path d="M15.5 9.2a4.2 4.2 0 0 1 0 5.6" />
      <path d="M18.2 6.6a8 8 0 0 1 0 10.8" />
    </Icon>
  );
}

export function MutedIcon() {
  return (
    <Icon>
      {speaker}
      <path d="M16 9.5l5 5" />
      <path d="M21 9.5l-5 5" />
    </Icon>
  );
}
