// Animated rules tour (F12). Each step loops a short SVG + CSS animation.
// With "reduce motion" on, the CSS shows each step's final picture instead.
import { useState } from 'preact/hooks';

type Mark = { b: number; c: number; p: 'X' | 'O'; anim?: boolean };
interface Step {
  caption: string;
  marks: Mark[];
  big?: { b: number; p: 'X' | 'O'; anim?: boolean }[];
  glow?: number[];
  glowAnim?: boolean;
  arrow?: { from: [number, number]; to: number };
  line?: [number, number];
}

const STEPS: Step[] = [
  { caption: 'Play in any cell to start.', marks: [{ b: 4, c: 2, p: 'X', anim: true }] },
  {
    caption: 'Your cell picks their board. Top-right cell → top-right board.',
    marks: [{ b: 4, c: 2, p: 'X' }],
    arrow: { from: [4, 2], to: 2 },
    glow: [2],
    glowAnim: true,
  },
  {
    caption: 'Three in a row wins a small board.',
    marks: [
      { b: 0, c: 0, p: 'X' }, { b: 0, c: 1, p: 'X' }, { b: 0, c: 4, p: 'O' }, { b: 0, c: 2, p: 'X', anim: true },
    ],
    big: [{ b: 0, p: 'X', anim: true }],
  },
  {
    caption: 'Three small boards in a row wins the game.',
    marks: [],
    big: [{ b: 0, p: 'X' }, { b: 4, p: 'X' }, { b: 8, p: 'X', anim: true }],
    line: [0, 8],
  },
  {
    caption: 'Sent to a finished board? Play in any open board.',
    marks: [{ b: 3, c: 2, p: 'X', anim: true }],
    big: [{ b: 2, p: 'O' }],
    arrow: { from: [3, 2], to: 2 },
    glow: [0, 1, 3, 4, 5, 6, 7, 8],
    glowAnim: true,
  },
];

// Mini board geometry: 90x90, small boards 30x30, cells 10x10.
const cellXY = (b: number, c: number): [number, number] => [
  (b % 3) * 30 + (c % 3) * 10 + 5,
  Math.floor(b / 3) * 30 + Math.floor(c / 3) * 10 + 5,
];
const boardXY = (b: number): [number, number] => [(b % 3) * 30 + 15, Math.floor(b / 3) * 30 + 15];

function MarkGlyph({ x, y, p, size, cls }: { x: number; y: number; p: 'X' | 'O'; size: number; cls?: string }) {
  const r = size / 2;
  return p === 'X' ? (
    <g class={`m mark-${p} ${cls ?? ''}`}>
      <line x1={x - r} y1={y - r} x2={x + r} y2={y + r} />
      <line x1={x + r} y1={y - r} x2={x - r} y2={y + r} />
    </g>
  ) : (
    <circle class={`m mark-${p} ${cls ?? ''}`} cx={x} cy={y} r={r} fill="none" />
  );
}

function Mini({ step }: { step: Step }) {
  return (
    <svg class="mini" viewBox="-2 -2 94 94" role="img" aria-label={step.caption}>
      {Array.from({ length: 9 }, (_, b) => {
        const [x, y] = boardXY(b);
        const glow = step.glow?.includes(b);
        return (
          <rect
            key={`g${b}`}
            x={x - 14}
            y={y - 14}
            width={28}
            height={28}
            rx={2}
            class={`mini-board${glow ? ' mini-glow' : ''}${glow && step.glowAnim ? ' late' : ''}`}
          />
        );
      })}
      {/* thin cell lines */}
      {Array.from({ length: 9 }, (_, b) => {
        const [x, y] = boardXY(b);
        return (
          <g key={`l${b}`} class="mini-grid">
            <line x1={x - 5} y1={y - 13} x2={x - 5} y2={y + 13} />
            <line x1={x + 5} y1={y - 13} x2={x + 5} y2={y + 13} />
            <line x1={x - 13} y1={y - 5} x2={x + 13} y2={y - 5} />
            <line x1={x - 13} y1={y + 5} x2={x + 13} y2={y + 5} />
          </g>
        );
      })}
      {step.marks.map((m, i) => {
        const [x, y] = cellXY(m.b, m.c);
        return <MarkGlyph key={`m${i}`} x={x} y={y} p={m.p} size={6} cls={m.anim ? 'drop' : ''} />;
      })}
      {step.big?.map((m, i) => {
        const [x, y] = boardXY(m.b);
        return <MarkGlyph key={`b${i}`} x={x} y={y} p={m.p} size={20} cls={`bigm ${m.anim ? 'late' : ''}`} />;
      })}
      {step.arrow && (() => {
        const [x1, y1] = cellXY(step.arrow.from[0], step.arrow.from[1]);
        const [x2, y2] = boardXY(step.arrow.to);
        return <line class="arrow late" x1={x1} y1={y1} x2={x2} y2={y2} pathLength={1} marker-end="url(#head)" />;
      })()}
      {step.line && (() => {
        const [x1, y1] = boardXY(step.line[0]);
        const [x2, y2] = boardXY(step.line[1]);
        return <line class="winstroke later" x1={x1} y1={y1} x2={x2} y2={y2} pathLength={1} />;
      })()}
      <defs>
        <marker id="head" viewBox="0 0 10 10" refX="6" refY="5" markerWidth="5" markerHeight="5" orient="auto">
          <path d="M0 0L10 5L0 10z" class="arrow-head" />
        </marker>
      </defs>
    </svg>
  );
}

export function Tour({ onClose }: { onClose: () => void }) {
  const [i, setI] = useState(0);
  const step = STEPS[i];
  const lastStep = i === STEPS.length - 1;
  return (
    <div class="overlay" role="dialog" aria-modal="true" aria-label="How to play">
      <div class="tour card">
        <p class="eyebrow">
          How to play · {i + 1} of {STEPS.length}
        </p>
        {/* key restarts the animation on every step */}
        <Mini key={i} step={step} />
        <p class="caption" aria-live="polite">
          {step.caption}
        </p>
        <div class="row">
          <button type="button" class="btn ghost" onClick={onClose}>
            Skip
          </button>
          {i > 0 && (
            <button type="button" class="btn ghost" onClick={() => setI(i - 1)}>
              Back
            </button>
          )}
          <button type="button" class="btn" onClick={() => (lastStep ? onClose() : setI(i + 1))} autoFocus>
            {lastStep ? "Let's play" : 'Next'}
          </button>
        </div>
      </div>
    </div>
  );
}
