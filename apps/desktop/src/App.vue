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
import { useBatchStore } from "./stores/batch";
import markUrl from "./assets/mark.png";

const store = useBatchStore();
const previewId = ref("");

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
</script>

<template>
  <main class="shell">
    <header class="topbar">
      <div class="brand">
        <img class="brand-mark" :src="markUrl" alt="" />
        <strong>Pare</strong>
        <span class="badge">
          <AppIcon name="shield" :size="11" />
          {{ t("privacyPill") }}
        </span>
      </div>
      <div class="topbar-actions">
        <button type="button" class="btn btn-ghost" @click="store.settingsOpen = true">
          <AppIcon name="gear" :size="14" />
          {{ t("settings") }}
        </button>
        <button type="button" class="btn btn-ghost" @click="store.aboutOpen = true">
          <AppIcon name="info" :size="14" />
          {{ t("about") }}
        </button>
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
