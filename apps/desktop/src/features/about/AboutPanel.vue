<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import AppIcon from "../../components/AppIcon.vue";
import { t } from "../../i18n";
import { useBatchStore } from "../../stores/batch";
import markUrl from "../../assets/mark.png";

const store = useBatchStore();

function close() {
  store.aboutOpen = false;
}

function onKey(event: KeyboardEvent) {
  if (event.key === "Escape") close();
}

onMounted(() => {
  void store.refreshEngines();
  window.addEventListener("keydown", onKey);
});

onUnmounted(() => window.removeEventListener("keydown", onKey));
</script>

<template>
  <div class="modal-overlay" @click.self="close">
    <div class="modal-sheet sheet-about" role="dialog" aria-modal="true">
      <header class="about-head">
        <div style="display: flex; align-items: center; gap: 10px">
          <img class="about-mark" :src="markUrl" alt="" />
          <div>
            <h3>Pare</h3>
            <p class="mono-num" style="margin: 0; font-size: 11px; color: var(--text-muted)">
              {{ t("aboutVersion", { version: store.version }) }}
            </p>
          </div>
        </div>
        <button type="button" class="btn btn-ghost btn-icon" :title="t('close')" @click="close">
          <AppIcon name="x" :size="15" />
        </button>
      </header>

      <div class="about-body">
        <p style="margin: 0; font-size: 12px; color: var(--text-secondary)">
          {{ t("aboutBody") }}
        </p>

        <div class="engine-list-head">{{ t("aboutEngines") }}</div>
        <div v-if="store.engines.length" class="engine-list">
          <div v-for="eng in store.engines" :key="eng.name" class="engine-item">
            <span style="display: inline-flex; align-items: center; gap: 7px">
              <span class="dot" :class="eng.available ? 'dot-ok' : 'dot-miss'" />
              <strong class="mono-num" style="font-size: 12px; font-weight: 500">{{ eng.name }}</strong>
            </span>
            <span class="mono-num truncate" style="font-size: 11px; color: var(--text-muted); max-width: 220px" :title="eng.version ?? ''">
              {{ eng.available ? (eng.version || "OK") : t("aboutEngineMissing") }}
            </span>
          </div>
        </div>
        <p v-else class="rail-hint">{{ t("browserWarn") }}</p>
      </div>

      <footer class="about-foot">
        <button type="button" class="btn btn-pill btn-primary" @click="close">{{ t("close") }}</button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.sheet-about {
  width: min(440px, 92vw);
}

.about-head {
  padding: 16px 18px;
  border-bottom: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.about-head h3 {
  margin: 0;
  font-size: 15px;
  font-weight: 600;
}

.about-mark {
  width: 34px;
  height: 34px;
  border-radius: 8px;
}

.about-body {
  padding: 14px 18px;
  overflow-y: auto;
  overflow-x: hidden;
  display: block;
  min-height: 0;
  flex: 1 1 auto;
}

.about-body > * + * {
  margin-top: 10px;
}

.engine-list-head {
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--text-muted);
  margin-top: 4px;
}

.engine-list {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--surface-sunken);
}

.engine-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 7px 10px;
  border-bottom: 1px solid var(--border);
}

.engine-item:last-child {
  border-bottom: 0;
}

.about-foot {
  padding: 12px 18px;
  border-top: 1px solid var(--border);
  display: flex;
  justify-content: flex-end;
}
</style>
