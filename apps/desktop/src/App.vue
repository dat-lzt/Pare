<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import AppIcon from "./components/AppIcon.vue";
import { useThemeAndLocale } from "./composables/useThemeAndLocale";
import { useWorkbenchShortcuts } from "./composables/useWorkbenchShortcuts";
import AboutPanel from "./features/about/AboutPanel.vue";
import PreviewDialog from "./features/preview/PreviewDialog.vue";
import SettingsPanel from "./features/settings/SettingsPanel.vue";
import ControlRail from "./features/workbench/ControlRail.vue";
import DropZone from "./features/workbench/DropZone.vue";
import FileTable from "./features/workbench/FileTable.vue";
import OutputBar from "./features/workbench/OutputBar.vue";
import PreflightBanner from "./features/workbench/PreflightBanner.vue";
import { t } from "./i18n";
import { isMacOS } from "./lib/platform";
import { useBatchStore } from "./stores/batch";
import markUrl from "./assets/mark.png";

const store = useBatchStore();
const previewId = ref("");
const macos = isMacOS();

useThemeAndLocale(
  computed(() => store.settings.appearance),
  computed(() => store.settings.language),
);

useWorkbenchShortcuts({
  openFiles: () => void store.pickFiles(),
  openFolder: () => void store.pickFolder(),
  start: () => {
    if (store.canStart) void store.start();
  },
  hasModalOpen: () => !!previewId.value || store.settingsOpen || store.aboutOpen,
});

onMounted(() => {
  void store.init();
});

function openPreview(id: string) {
  const row = store.files.find((file) => file.id === id);
  if (!row || row.kind === "other") return;
  previewId.value = id;
}

const activeTab = computed(() => {
  if (store.settingsOpen) return "settings";
  if (store.aboutOpen) return "about";
  return "workbench";
});
</script>

<template>
  <main class="shell" :class="{ 'is-macos': macos }">
    <div v-if="macos" class="titlebar-strip" data-tauri-drag-region aria-hidden="true" />

    <header class="topbar" data-tauri-drag-region>
      <div class="brand" data-tauri-drag-region>
        <img class="brand-mark" :src="markUrl" alt="" />
        <strong>Pare</strong>
      </div>

      <nav class="nav-pill" :aria-label="t('privacyPill')">
        <button
          type="button"
          class="nav-pill-btn"
          :class="{ active: activeTab === 'workbench' }"
          @click="
            store.settingsOpen = false;
            store.aboutOpen = false;
          "
        >
          {{ t("workbench") }}
        </button>
        <button
          type="button"
          class="nav-pill-btn"
          :class="{ active: activeTab === 'settings' }"
          @click="store.settingsOpen = true"
        >
          {{ t("settings") }}
        </button>
        <button
          type="button"
          class="nav-pill-btn"
          :class="{ active: activeTab === 'about' }"
          @click="store.aboutOpen = true"
        >
          {{ t("about") }}
        </button>
      </nav>

      <div class="topbar-status">
        <span class="status-chip">
          <span class="dot dot-ok" />
          <span>{{ t("privacyPill") }}</span>
        </span>
      </div>
    </header>

    <PreflightBanner />

    <div class="workspace">
      <div class="queue-pane">
        <template v-if="store.files.length === 0">
          <DropZone />
        </template>
        <template v-else>
          <DropZone compact />
          <FileTable @preview="openPreview" />
        </template>

        <div v-if="store.exportToast" class="export-toast" role="status" aria-live="polite">
          <AppIcon name="check" :size="14" class="export-toast-icon" />
          <span class="export-toast-text truncate">
            {{ t("exportToastDone", { count: store.exportToast.count, name: store.exportToast.fileName }) }}
            <template v-if="store.exportToast.savedBytes > 0">
              · {{ t("exportToastSaved", { size: store.exportToast.savedLabel }) }}
            </template>
          </span>
          <button
            type="button"
            class="export-toast-btn"
            @click="store.revealExportedZip()"
          >
            {{ macos ? t("revealInFinder") : t("revealInExplorer") }}
          </button>
          <button
            type="button"
            class="export-toast-close"
            :aria-label="t('close')"
            @click="store.dismissExportToast()"
          >
            <AppIcon name="x" :size="12" />
          </button>
        </div>
      </div>

      <ControlRail />
    </div>

    <OutputBar />

    <PreviewDialog
      v-if="previewId"
      :files="store.files"
      :current-id="previewId"
      @close="previewId = ''"
      @update:current-id="previewId = $event"
    />
    <SettingsPanel v-if="store.settingsOpen" />
    <AboutPanel v-if="store.aboutOpen" />
  </main>
</template>
