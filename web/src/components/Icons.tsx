// Inline line icons, one style for the whole app (24-unit box, 2 px strokes).
// Inline SVG, not emoji: emoji render differently (or not at all) across devices.
import type { ComponentChildren } from 'preact';

function Icon({ children }: { children: ComponentChildren }) {
  return (
    <svg
      width="22"
      height="22"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export function ComputerIcon() {
  return (
    <Icon>
      <rect x="3" y="4" width="18" height="12" rx="2" />
      <path d="M8 20h8M12 16v4" />
    </Icon>
  );
}

export function FriendsIcon() {
  return (
    <Icon>
      <circle cx="9" cy="8" r="3.5" />
      <path d="M2.5 20a6.5 6.5 0 0 1 13 0" />
      <circle cx="17" cy="9" r="2.8" />
      <path d="M16 14.2a5 5 0 0 1 5.5 4.8" />
    </Icon>
  );
}

export function ResumeIcon() {
  return (
    <Icon>
      <path d="M3 12a9 9 0 1 0 3-6.7" />
      <path d="M3 3v5h5" />
      <path d="M10 9l5 3-5 3z" fill="currentColor" />
    </Icon>
  );
}

/** Play again: a circular "go round again" arrow. */
export function PlayAgainIcon() {
  return (
    <Icon>
      <path d="M20 12a8 8 0 1 1-2.34-5.66" />
      <path d="M20 4v5h-5" />
    </Icon>
  );
}

/** Rematch: two arrows swapping places (sides swap). */
export function RematchIcon() {
  return (
    <Icon>
      <path d="M4 8h13l-3-3" />
      <path d="M20 16H7l3 3" />
    </Icon>
  );
}

export function HomeIcon() {
  return (
    <Icon>
      <path d="M3 11l9-7 9 7" />
      <path d="M5 10v10h5v-6h4v6h5V10" />
    </Icon>
  );
}

/** Replay from the start: a backward loop arrow. */
export function ReplayIcon() {
  return (
    <Icon>
      <path d="M4 12a8 8 0 1 0 2.34-5.66" />
      <path d="M4 4v5h5" />
    </Icon>
  );
}

export function PauseIcon() {
  return (
    <Icon>
      <path d="M9 5v14M15 5v14" />
    </Icon>
  );
}

export function PlayIcon() {
  return (
    <Icon>
      <path d="M7 5l12 7-12 7z" fill="currentColor" />
    </Icon>
  );
}

/** Hint: a light bulb. */
export function BulbIcon() {
  return (
    <Icon>
      <path d="M9 18h6M10 21h4" />
      <path d="M12 3a6 6 0 0 0-3.6 10.8c.6.5 1 1.2 1.1 2V16h5v-.2c.1-.8.5-1.5 1.1-2A6 6 0 0 0 12 3z" />
    </Icon>
  );
}

/** Join with Code: a key. */
export function KeyIcon() {
  return (
    <Icon>
      <circle cx="8" cy="15" r="4" />
      <path d="M11 12l9-9M17 6l3 3M15 8l2 2" />
    </Icon>
  );
}

/** Pass and Play: one phone, with an arrow passing it across. */
export function PassIcon() {
  return (
    <Icon>
      <rect x="8.5" y="9" width="7" height="12" rx="1.5" />
      <path d="M11 18h2" />
      <path d="M4 8a8 6 0 0 1 15.5-1" />
      <path d="M20 3v4h-4" />
    </Icon>
  );
}

/** New game: a plus in a rounded square (a fresh board). */
export function NewGameIcon() {
  return (
    <Icon>
      <rect x="4" y="4" width="16" height="16" rx="3" />
      <path d="M12 8v8M8 12h8" />
    </Icon>
  );
}

/** Undo: a curved arrow pointing back. */
export function UndoIcon() {
  return (
    <Icon>
      <path d="M9 14L4 9l5-5" />
      <path d="M4 9h10a6 6 0 0 1 0 12h-3" />
    </Icon>
  );
}

/** Join: an arrow going into a door. */
export function EnterIcon() {
  return (
    <Icon>
      <path d="M14 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4" />
      <path d="M10 16l4-4-4-4M14 12H4" />
    </Icon>
  );
}

/** Share link: three dots joined by lines. */
export function ShareIcon() {
  return (
    <Icon>
      <circle cx="18" cy="5" r="2.5" />
      <circle cx="6" cy="12" r="2.5" />
      <circle cx="18" cy="19" r="2.5" />
      <path d="M8.2 10.8l7.6-4.4M8.2 13.2l7.6 4.4" />
    </Icon>
  );
}

/** Link copied: a check mark. */
export function CheckIcon() {
  return (
    <Icon>
      <path d="M5 12l5 5 9-10" />
    </Icon>
  );
}

/** Claim the win: a trophy. */
export function TrophyIcon() {
  return (
    <Icon>
      <path d="M8 4h8v5a4 4 0 0 1-8 0V4z" />
      <path d="M8 6H5a3 3 0 0 0 3 4M16 6h3a3 3 0 0 1-3 4" />
      <path d="M12 13v4M8 20h8M10 17h4" />
    </Icon>
  );
}
