import { useState } from 'preact/hooks';
import { theme, type Theme } from '../storage';

function systemTheme(): Theme {
  return matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

/** Applies the saved theme, or leaves the device setting in charge. */
export function applySavedTheme(): void {
  const t = theme.get();
  if (t) document.documentElement.dataset.theme = t;
}

export function ThemeToggle() {
  const [current, setCurrent] = useState<Theme>(() => theme.get() ?? systemTheme());
  const next: Theme = current === 'dark' ? 'light' : 'dark';
  return (
    <button
      type="button"
      class="icon-btn"
      aria-label={`Switch to ${next} theme`}
      title={`Switch to ${next} theme`}
      onClick={() => {
        document.documentElement.dataset.theme = next;
        theme.set(next);
        setCurrent(next);
      }}
    >
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
        {current === 'dark' ? (
          <>
            <circle cx="12" cy="12" r="4.5" />
            <path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
          </>
        ) : (
          <path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" />
        )}
      </svg>
    </button>
  );
}
