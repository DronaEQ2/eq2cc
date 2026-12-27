import { defineConfig } from "vite";
export default defineConfig({ build: { emptyOutDir: true, rollupOptions: { input: { index: "ui/index.html", details: "ui/details.html", settings: "ui/settings.html", warning: "ui/warning.html", timers: "ui/timers.html", triggers: "ui/triggers.html", find: "ui/find.html", update: "ui/update.html" } } } });
