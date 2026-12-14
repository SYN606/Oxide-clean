import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';

// Disable default browser right-click context menu and browser shortcuts
window.addEventListener('contextmenu', (e) => {
  e.preventDefault();
});

window.addEventListener('keydown', (e) => {
  const key = e.key.toLowerCase();
  const isReload = key === 'f5' || ((e.ctrlKey || e.metaKey) && key === 'r');
  const isDevTools =
    key === 'f12' || ((e.ctrlKey || e.metaKey) && e.shiftKey && (key === 'i' || key === 'j' || key === 'c'));
  const isBrowserAction = (e.ctrlKey || e.metaKey) && (key === 'p' || key === 'u' || key === 's');
  if (isReload || isDevTools || isBrowserAction) {
    e.preventDefault();
  }
});

const app = mount(App, {
  target: document.getElementById('app'),
});

export default app;
