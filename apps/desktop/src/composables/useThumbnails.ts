import { reactive } from "vue";
import * as api from "../lib/api";

const cache = reactive<Record<string, string>>({});
const pending = new Set<string>();

export function useThumbnails() {
  function ensure(path: string) {
    if (!path || cache[path] || pending.has(path) || !api.inTauri()) return;
    pending.add(path);
    void api
      .readThumbnail(path)
      .then((res) => {
        cache[path] = `data:${res.mime};base64,${res.base64}`;
      })
      .catch(() => undefined)
      .finally(() => {
        pending.delete(path);
      });
  }

  function get(path: string): string | undefined {
    return cache[path];
  }

  return { ensure, get };
}
