<script setup lang="ts">
import AppIcon from "../../components/AppIcon.vue";
import { t } from "../../i18n";
import { useBatchStore } from "../../stores/batch";

const store = useBatchStore();
</script>

<template>
  <div
    v-if="store.desktop && store.missingEngines.length > 0 && !store.preflightDismissed"
    class="preflight-bar"
    role="status"
  >
    <span style="display: inline-flex; align-items: center; gap: 6px; min-width: 0">
      <AppIcon name="alert" :size="14" />
      <span class="truncate">
        {{
          t("preflightMissing", {
            engines: store.missingEngines.map((item) => item.name).join(", "),
          })
        }}
      </span>
    </span>
    <button
      type="button"
      class="link-btn subtle"
      @click="store.preflightDismissed = true"
    >
      {{ t("dismiss") }}
    </button>
  </div>
  <div v-else style="height: 0; overflow: hidden" aria-hidden="true" />
</template>
