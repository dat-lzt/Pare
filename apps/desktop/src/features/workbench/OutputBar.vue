<script setup lang="ts">
import { computed } from "vue";
import AppIcon from "../../components/AppIcon.vue";
import { t } from "../../i18n";
import { useBatchStore } from "../../stores/batch";

const store = useBatchStore();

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
    return `${t("outputAutoHint", { name: store.autoHintName })} · ${store.outputDir}`;
  }
  return store.outputDir || t("outputMissing");
});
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
    </div>

    <div class="actionbar-buttons">
      <button type="button" class="btn" :disabled="store.running || !store.desktop" @click="store.chooseOutput()">
        {{ t("outputChange") }}
      </button>
      <button type="button" class="btn" :disabled="!store.outputDir || !store.desktop" @click="store.openOutputDir()">
        {{ t("open") }}
      </button>
      <button type="button" class="btn" :disabled="!store.selected.length" @click="store.downloadZip()">
        {{ store.selected.length ? t("zipCount", { count: store.selected.length }) : t("zip") }}
      </button>
      <button type="button" class="btn" :disabled="store.running || !store.files.length" @click="store.clear()">
        {{ t("clear") }}
      </button>
      <button v-if="store.running" type="button" class="btn btn-danger" @click="store.cancel()">
        {{ t("cancel") }}
      </button>
      <button
        v-else
        type="button"
        class="btn btn-primary"
        :disabled="!store.canStart"
        @click="store.start()"
      >
        <AppIcon name="play" :size="12" />
        {{
          store.waitingJobs.length
            ? t("startCount", { count: store.waitingJobs.length })
            : t("start")
        }}
      </button>
    </div>
  </footer>
</template>
