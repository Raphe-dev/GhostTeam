import { installZoom } from './lib/zoom'
import { installWindowDrag } from './lib/windowDrag'
import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import { router } from './router'
import './styles/main.css'

async function boot() {
  // Browser preview mode (dev only): mock the Tauri bridge when not running inside the app.
  if (import.meta.env.DEV && !(window as any).__TAURI_INTERNALS__) { (window as any).__HIVE_MOCK__ = true; await import('./dev/mock') }
  createApp(App).use(createPinia()).use(router).mount('#app')
  installZoom()
  installWindowDrag()
}
boot()
