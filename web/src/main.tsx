import { render } from 'preact';
import { App } from './app';
import { applySavedTheme } from './components/ThemeToggle';
import { loadEngine } from './engine';
import './styles.css';

applySavedTheme();


loadEngine().then(() => render(<App />, document.getElementById('app')!));

// Offline app (F18). Only in built versions, so dev reloads stay fresh.
if (import.meta.env.PROD && 'serviceWorker' in navigator) {
  addEventListener('load', () => navigator.serviceWorker.register('/sw.js'));
}
