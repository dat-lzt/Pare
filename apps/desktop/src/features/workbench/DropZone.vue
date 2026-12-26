<script setup lang="ts">
import AppIcon from "../../components/AppIcon.vue";
import { t } from "../../i18n";
import { useBatchStore } from "../../stores/batch";

defineProps<{ compact?: boolean }>();
const store = useBatchStore();
</script>

<template>
  <section v-if="!compact" class="drop-empty" :class="{ over: store.dragging }">
    <div class="drop-empty-icon">
      <AppIcon name="image" :size="22" />
    </div>
    <h2>{{ t("dropTitle") }}</h2>
    <p>{{ t("dropHint") }}</p>
    <div class="drop-actions">
      <button type="button" class="btn btn-primary" :disabled="!store.desktop" @click="store.pickFiles()">
        <AppIcon name="image" :size="14" />
        {{ t("pickFiles") }}
      </button>
      <button type="button" class="btn" :disabled="!store.desktop" @click="store.pickFolder()">
        <AppIcon name="folder" :size="14" />
        {{ t("pickFolder") }}
      </button>
    </div>
    <p v-if="!store.desktop" class="callout callout-warn" style="margin-top: 8px">
      {{ t("browserWarn") }}
    </p>
  </section>

  <section v-else class="drop-compact" :class="{ over: store.dragging }">
    <span class="truncate">{{ t("dropMore") }}</span>
    <div style="display: flex; gap: 6px; flex-shrink: 0">
      <button type="button" class="btn btn-sm" :disabled="!store.desktop" @click="store.pickFiles()">
        <AppIcon name="image" :size="13" />
        {{ t("pickFiles") }}
      </button>
      <button type="button" class="btn btn-sm" :disabled="!store.desktop" @click="store.pickFolder()">
        <AppIcon name="folder" :size="13" />
        {{ t("pickFolder") }}
      </button>
    </div>
  </section>
</template>
