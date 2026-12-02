import { createRouter, createWebHashHistory } from 'vue-router'

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', name: 'home', component: () => import('./views/MissionControl.vue') },
    { path: '/bot/:id', name: 'bot', component: () => import('./views/BotWorkspace.vue') },
    { path: '/team', name: 'team', component: () => import('./views/TeamRoom.vue') },
    { path: '/vault', name: 'vault', component: () => import('./views/VaultView.vue') },
    { path: '/schedules', name: 'schedules', component: () => import('./views/SchedulesView.vue') },
    { path: '/manager', name: 'manager', component: () => import('./views/ManagerView.vue') },
    ...(import.meta.env.DEV ? [{ path: '/dev/faces', component: () => import('./dev/FaceGallery.vue') }] : []),
    { path: '/settings', name: 'settings', component: () => import('./views/SettingsView.vue') },
  ],
})
