import { mount } from 'svelte';
import './app/style.css';
import App from './app/App.svelte';
import { G } from './app/game.svelte';

const app = mount(App, { target: document.getElementById('app')! });
G.start();

if ('serviceWorker' in navigator && import.meta.env.PROD) {
  addEventListener('load', () => void navigator.serviceWorker.register('/sw.js'));
}

export default app;
