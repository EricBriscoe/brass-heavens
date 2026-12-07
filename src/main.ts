import { mount } from 'svelte';
import './app/style.css';
import App from './app/App.svelte';
import { G, SANDBOX } from './app/game.svelte';
import { playtest } from './app/playtest.svelte';

const app = mount(App, { target: document.getElementById('app')! });
G.start();
if (!SANDBOX) playtest.start();

if ('serviceWorker' in navigator && import.meta.env.PROD && !SANDBOX) {
  addEventListener('load', () => void navigator.serviceWorker.register('/sw.js'));
}

export default app;
