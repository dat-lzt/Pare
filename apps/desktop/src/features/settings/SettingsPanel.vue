<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import type { Appearance, Language } from "@pare/contracts";
import AppIcon from "../../components/AppIcon.vue";
import { t } from "../../i18n";
import { useEngineGroups } from "../../lib/engineGroups";
import { useBatchStore } from "../../stores/batch";

const store = useBatchStore();
const groups = useEngineGroups();

const languages: Array<{ id: Language; label: string }> = [
  { id: "system", label: "langSystem" },
  { id: "zh-CN", label: "langZh" },
  { id: "en", label: "langEn" },
];

const appearances: Array<{ id: Appearance; label: string }> = [
  { id: "system", label: "themeSystem" },
  { id: "light", label: "themeLight" },
  { id: "dark", label: "themeDark" },
];

function setAppearance(mode: Appearance) {
  store.settings.appearance = mode;
  void store.persist();
}

function setLanguage(mode: Language) {
  store.settings.language = mode;
  void store.persist();
}

function close() {
  void store.persist();
  store.settingsOpen = false;
}

function onKey(event: KeyboardEvent) {
  if (event.key === "Escape") close();
}

onMounted(() => window.addEventListener("keydown", onKey));
onUnmounted(() => window.removeEventListener("keydown", onKey));
</script>

<template>
  <div class="modal-overlay" @click.self="close">
    <div class="modal-sheet sheet-settings" role="dialog" aria-modal="true">
      <header class="sheet-head">
        <div>
          <h3>{{ t("settings") }}</h3>
          <p class="rail-hint">{{ t("settingsHint") }}</p>
        </div>
        <button type="button" class="btn btn-ghost btn-icon" :title="t('close')" @click="close">
          <AppIcon name="x" :size="15" />
        </button>
      </header>

      <div class="sheet-body">
        <section class="sheet-section">
          <h4>{{ t("appearance") }}</h4>
          <div class="field-block">
            <span class="field-label">{{ t("theme") }}</span>
            <div class="seg">
              <button
                v-for="item in appearances"
                :key="item.id"
                type="button"
                class="seg-btn"
                :class="{ active: store.settings.appearance === item.id }"
                @click="setAppearance(item.id)"
              >
                {{ t(item.label) }}
              </button>
            </div>
          </div>
          <div class="field-block">
            <span class="field-label">{{ t("language") }}</span>
            <div class="seg">
              <button
                v-for="item in languages"
                :key="item.id"
                type="button"
                class="seg-btn"
                :class="{ active: store.settings.language === item.id }"
                @click="setLanguage(item.id)"
              >
                {{ t(item.label) }}
              </button>
            </div>
          </div>
        </section>

        <section class="sheet-section">
          <h4>{{ t("preferences") }}</h4>
          <label class="setting-row">
            <div class="setting-text">
              <span class="mono-num">{{ t("concurrency", { count: store.settings.concurrency }) }}</span>
              <small>{{ t("concurrencyHint") }}</small>
            </div>
            <input
              v-model.number="store.settings.concurrency"
              class="slider"
              style="width: 140px"
              type="range"
              min="1"
              max="8"
              @change="store.persist()"
            />
          </label>
          <label class="setting-row">
            <div class="setting-text">
              <span class="mono-num">{{ t("timeout", { count: store.settings.timeoutSecs }) }}</span>
              <small>{{ t("timeoutHint") }}</small>
            </div>
            <input
              v-model.number="store.settings.timeoutSecs"
              class="slider"
              style="width: 140px"
              type="range"
              min="10"
              max="300"
              step="10"
              @change="store.persist()"
            />
          </label>
          <label class="setting-row">
            <div class="setting-text">
              <span>{{ t("gifFirst") }}</span>
              <small>{{ t("gifFirstHint") }}</small>
            </div>
            <input
              v-model="store.settings.gifFirstFrame"
              class="switch"
              type="checkbox"
              @change="store.persist()"
            />
          </label>
        </section>

        <section class="sheet-section">
          <h4>{{ t("engines") }}</h4>
          <template v-for="group in groups" :key="group.title">
            <div class="engine-group-title">{{ group.title }}</div>
            <label v-for="eng in group.items" :key="eng.key" class="engine-row">
              <div class="engine-row-info">
                <span class="engine-row-title">
                  <span
                    class="dot"
                    :class="store.engineMap[eng.bin]?.available === false ? 'dot-miss' : 'dot-ok'"
                  />
                  <span>{{ eng.label }}</span>
                </span>
                <span class="engine-row-sub">{{ eng.hint }}</span>
              </div>
              <input
                v-model="store.settings.engines[eng.key]"
                class="switch"
                type="checkbox"
                @change="store.persist()"
              />
            </label>
          </template>
        </section>

        <section class="sheet-section">
          <h4>{{ t("debug") }}</h4>
          <label class="setting-row">
            <div class="setting-text">
              <span>{{ t("debugLog") }}</span>
              <small>{{ t("debugHint") }}</small>
            </div>
            <input
              v-model="store.settings.debugLog"
              class="switch"
              type="checkbox"
              @change="store.persist()"
            />
          </label>
        </section>
      </div>

      <footer class="sheet-foot">
        <button type="button" class="btn btn-ghost" @click="store.resetSettings()">
          {{ t("resetDefaults") }}
        </button>
        <button type="button" class="btn btn-pill btn-primary" @click="close">{{ t("done") }}</button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.sheet-settings {
  width: min(520px, 92vw);
}

.sheet-head {
  padding: 16px 18px;
  border-bottom: 1px solid var(--border);
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.sheet-head h3 {
  margin: 0 0 2px;
  font-size: 15px;
  font-weight: 600;
}

.sheet-body {
  padding: 4px 18px 14px;
  overflow-y: auto;
  overflow-x: hidden;
  display: block;
  min-height: 0;
  flex: 1 1 auto;
}

.sheet-section {
  padding: 14px 0;
  border-bottom: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  gap: 10px;
  flex-shrink: 0;
}

.sheet-section:last-child {
  border-bottom: 0;
}

.sheet-section h4 {
  margin: 0;
  font-size: 11px;
  font-weight: 600;
  color: var(--text-secondary);
  letter-spacing: 0.04em;
  text-transform: uppercase;
}

.field-block {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.field-label {
  font-size: 12px;
  color: var(--text-primary);
}

.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
}

.setting-text {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.setting-text span {
  font-size: 12px;
  font-weight: 500;
}

.setting-text small {
  font-size: 11px;
  color: var(--text-muted);
}

.sheet-foot {
  padding: 12px 18px;
  border-top: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
}
</style>
