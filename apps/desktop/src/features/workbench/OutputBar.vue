<script setup lang="ts">
import { computed } from "vue";
import AppIcon from "../../components/AppIcon.vue";
import { t } from "../../i18n";
import { isMacOS } from "../../lib/platform";
import { useBatchStore } from "../../stores/batch";

const store = useBatchStore();
const macos = isMacOS();

const modeLabel = computed(() => {
  if (store.outputMode === "autoSibling") return t("outputModeAuto");
  if (store.outputMode === "manual") return t("outputModeManual");
  return t("outputModeDefault");
});

const modeClass = computed(() => {
  if (store.outputMode === "autoSibling") return "badge-info";
  if (store.outputMode === "manual") return "badge-accent";
  return "";
});

const displayText = computed(() => {
  if (store.outputErrorText) return store.outputErrorText;
  if (store.outputMode === "autoSibling" && store.autoHintName) {
    return `${t("outputAutoHint", { name: store.autoHintName })}`;
  }
  return store.outputDir || t("outputMissing");
});

const showRerunCta = computed(
  () => !store.running && store.waitingJobs.length === 0 && store.hasCompletedRerunnable,
);
</script>

<template>
  <footer class="actionbar">
    <div class="output-info">
      <span class="badge" :class="modeClass">{{ modeLabel }}</span>
      <span
        class="output-path"
        :class="{ error: !!store.outputErrorText }"
        :title="store.outputErrorText || store.outputDir"
      >
        {{ displayText }}
      </span>
      <button
        v-if="store.outputMode !== 'default'"
        type="button"
        class="link-btn subtle"
        :disabled="store.running"
        @click="store.resetOutput()"
      >
        {{ t("outputReset") }}
      </button>
      <button
        type="button"
        class="link-btn subtle"
        :disabled="store.running || !store.desktop"
        @click="store.chooseOutput()"
      >
        {{ t("outputChange") }}
      </button>
      <button
        type="button"
        class="btn btn-pill btn-sm"
        :class="{ 'btn-opened': store.folderOpenedHint }"
        :disabled="!store.outputDir || !store.desktop"
        @click="store.openOutputDir()"
      >
        <AppIcon v-if="store.folderOpenedHint" name="folder" :size="12" />
        {{
          store.folderOpenedHint
            ? (macos ? t("openedInFinder") : t("openedInExplorer"))
            : t("open")
        }}
      </button>
    </div>

    <div class="actionbar-buttons">
      <button
        type="button"
        class="btn btn-pill"
        :class="{ 'btn-primary': store.lastExportedCount != null }"
        :disabled="!store.selected.length"
        @click="store.downloadZip()"
      >
        <AppIcon v-if="store.lastExportedCount != null" name="check" :size="12" />
        {{
          store.lastExportedCount != null
            ? t("zipExportedCount", { count: store.lastExportedCount })
            : store.selected.length
              ? t("zipCount", { count: store.selected.length })
              : t("zip")
        }}
      </button>
      <button
        type="button"
        class="btn btn-ghost"
        :disabled="store.running || !store.files.length"
        @click="store.clear()"
      >
        {{ t("clear") }}
      </button>

      <template v-if="store.running">
        <button type="button" class="btn btn-pill btn-danger" @click="store.cancel()">
          {{ t("cancel") }}
        </button>
        <button type="button" class="btn btn-pill btn-primary" disabled>
          {{ t("summaryRunning", { done: store.summary.finished, total: store.summary.processableTotal }) }}
        </button>
      </template>
      <button
        v-else-if="showRerunCta"
        type="button"
        class="btn btn-pill btn-primary"
        :disabled="!store.outputDir || !!store.outputError"
        @click="store.rerun()"
      >
        {{ t("rerunAllFooter", { count: store.rerunnableJobs.length }) }}
      </button>
      <button
        v-else
        type="button"
        class="btn btn-pill btn-primary"
        :disabled="!store.canStart"
        @click="store.start()"
      >
        <AppIcon name="play" :size="11" />
        {{
          store.waitingJobs.length
            ? t("startCount", { count: store.waitingJobs.length })
            : t("start")
        }}
      </button>
    </div>
  </footer>
</template>
