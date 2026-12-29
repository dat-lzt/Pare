<script setup lang="ts">
import { computed } from "vue";
import AppIcon from "../../components/AppIcon.vue";
import { t } from "../../i18n";
import { useBatchStore } from "../../stores/batch";

defineProps<{ compact?: boolean }>();
const store = useBatchStore();

const ruleSummary = computed(() => {
  const parts: string[] = [];
  const s = store.settings;
  if (s.controlMode === "smart") {
    const goalLabel =
      s.smart.goal === "original"
        ? t("smartGoalOriginal")
        : s.smart.goal === "compatible"
          ? t("smartGoalCompatible")
          : t("smartGoalSmaller");
    const strengthLabel =
      s.smart.strength === "compact"
        ? t("smartStrengthCompact")
        : s.smart.strength === "high"
          ? t("smartStrengthHigh")
          : t("smartStrengthBalanced");
    parts.push(t("modeSmart"), goalLabel, strengthLabel);
  } else {
    const fmt =
      s.outputFormat === "original"
        ? t("formatOriginal")
        : s.outputFormat === "jpeg"
          ? t("formatJpeg")
          : s.outputFormat === "png"
            ? t("formatPng")
            : t("formatWebp");
    parts.push(fmt);
    if (s.quality.enabled && s.outputFormat !== "png" && s.preset !== "lossless") {
      parts.push(`Q${s.quality.value}`);
    } else if (s.preset === "photo") {
      parts.push(t("presetPhoto"));
    } else if (s.preset === "ui") {
      parts.push(t("presetUi"));
    } else {
      parts.push(s.outputFormat === "original" ? t("presetLosslessSame") : t("presetLosslessConvert"));
    }
  }
  if (s.resize.mode !== "none") {
    const unit = s.resize.mode === "percent" ? "%" : "px";
    const modeLabel =
      s.resize.mode === "maxWidth"
        ? t("resizeMaxWidth")
        : s.resize.mode === "maxHeight"
          ? t("resizeMaxHeight")
          : s.resize.mode === "maxEdge"
            ? t("resizeMaxEdge")
            : t("resizePercent");
    parts.push(`${modeLabel} ${s.resize.value}${unit}`);
  }
  if (s.flip.horizontal) parts.push(t("flipHorizontal"));
  if (s.flip.vertical) parts.push(t("flipVertical"));
  return parts.join(" · ");
});
</script>

<template>
  <section v-if="!compact" class="drop-empty" :class="{ over: store.dragging }">
    <div class="drop-focal" aria-hidden="true">
      <svg viewBox="0 0 160 160" class="drop-focal-svg" fill="none" xmlns="http://www.w3.org/2000/svg">
        <circle class="focal-ring" cx="80" cy="80" r="68" stroke-width="1.2" stroke-dasharray="4 4" />
        <rect class="focal-back" x="30" y="34" width="84" height="84" rx="18" stroke-width="1.5" />
        <rect class="focal-front" x="46" y="48" width="84" height="84" rx="16" stroke-width="1.5" />
        <path class="focal-mountain" d="M60 108L80 82L96 100L106 88L118 108H60Z" stroke-width="1.5" stroke-linejoin="round" />
        <circle class="focal-dot" cx="72" cy="70" r="6" />
      </svg>
    </div>

    <h2>{{ store.dragging ? t("dropReleaseTitle") : t("dropTitle") }}</h2>
    <p>{{ store.dragging ? t("dropReleaseHint") : t("dropHint") }}</p>

    <div v-if="store.dragging" class="drop-rule-pill mono-num">
      <span class="dot dot-accent" />
      <span>{{ t("dropRulePreview", { rule: ruleSummary }) }}</span>
    </div>

    <div v-else class="drop-actions">
      <button type="button" class="btn btn-pill btn-primary" :disabled="!store.desktop" @click="store.pickFiles()">
        <AppIcon name="file" :size="14" />
        {{ t("pickFiles") }}
      </button>
      <button type="button" class="btn btn-pill" :disabled="!store.desktop" @click="store.pickFolder()">
        <AppIcon name="folder" :size="14" />
        {{ t("pickFolder") }}
      </button>
    </div>

    <p v-if="!store.desktop" class="callout callout-warn" style="margin-top: 8px">
      {{ t("browserWarn") }}
    </p>
  </section>

  <section v-else-if="store.dragging" class="drop-compact over">
    <div class="drop-compact-drag">
      <span class="dot dot-accent" />
      <strong>{{ t("dropReleaseTitle") }}</strong>
      <span class="drop-compact-rule truncate mono-num">{{ t("dropRulePreview", { rule: ruleSummary }) }}</span>
    </div>
  </section>
</template>
