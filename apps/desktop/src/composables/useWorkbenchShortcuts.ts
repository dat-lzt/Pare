import { onMounted, onUnmounted } from "vue";

export function useWorkbenchShortcuts(handlers: {
  openFiles: () => void;
  openFolder: () => void;
  start: () => void;
  hasModalOpen: () => boolean;
}) {
  function onKey(event: KeyboardEvent) {
    if (handlers.hasModalOpen()) return;
    const mod = event.metaKey || event.ctrlKey;
    if (!mod) return;
    if (event.key.toLowerCase() === "o" && event.shiftKey) {
      event.preventDefault();
      handlers.openFolder();
    } else if (event.key.toLowerCase() === "o") {
      event.preventDefault();
      handlers.openFiles();
    } else if (event.key === "Enter") {
      event.preventDefault();
      handlers.start();
    }
  }

  onMounted(() => window.addEventListener("keydown", onKey));
  onUnmounted(() => window.removeEventListener("keydown", onKey));
}
