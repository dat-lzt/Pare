<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import type { ControlMode, OutputFormat, Preset, ResizeMode, SmartGoal, SmartStrength } from "@pare/contracts";
import AppIcon from "../../components/AppIcon.vue";
import { t } from "../../i18n";
import { useEngineGroups } from "../../lib/engineGroups";
import { useBatchStore } from "../../stores/batch";

const store = useBatchStore();
const engineGroups = useEngineGroups();
const enginesOpen = ref(false);

const engineReadySummary = computed(() => {
  if (store.engines.length > 0) {
    const ok = store.engines.filter((item) => item.available).length;
    return `${ok} / ${store.engines.length}`;
  }
  const vals = Object.values(store.settings.engines);
  return `${vals.filter(Boolean).length} / ${vals.length}`;
});
const resizeMenuOpen = ref(false);
const resizeWrap = ref<HTMLElement | null>(null);

const smartGoals = computed<Array<{ id: SmartGoal; label: string }>>(() => [
  { id: "smaller", label: t("smartGoalSmaller") },
  { id: "original", label: t("smartGoalOriginal") },
  { id: "compatible", label: t("smartGoalCompatible") },
]);

const smartStrengths = computed<Array<{ id: SmartStrength; label: string }>>(() => [
  { id: "compact", label: t("smartStrengthCompact") },
  { id: "balanced", label: t("smartStrengthBalanced") },
  { id: "high", label: t("smartStrengthHigh") },
]);

const smartDetail = computed(() => {
  const { goal, strength } = store.settings.smart;
  if (goal === "original") {
    const note =
      strength === "high"
        ? t("smartDetailOriginalHigh")
        : strength === "compact"
          ? t("smartDetailOriginalCompact")
          : t("smartDetailOriginalBalanced");
    return t("smartDetailOriginal", { note });
  }
  if (goal === "compatible") {
    const q = strength === "compact" ? 75 : strength === "high" ? 94 : 85;
    return t("smartDetailCompatible", { q });
  }
  const q = strength === "compact" ? 75 : strength === "high" ? 92 : 85;
  return t("smartDetailSmaller", { q });
});

const formats = computed<Array<{ id: OutputFormat; label: string }>>(() => [
  { id: "original", label: t("formatOriginal") },
  { id: "webp", label: t("formatWebp") },
  { id: "jpeg", label: t("formatJpeg") },
  { id: "png", label: t("formatPng") },
]);

const isConvert = computed(() => store.settings.outputFormat !== "original");

const presets = computed<Array<{ id: Preset; icon: string; label: string; detail: string }>>(() => [
  {
    id: "photo",
    icon: "photo",
    label: t("presetPhoto"),
    detail: isConvert.value ? t("presetPhotoConvert") : t("presetPhotoSame"),
  },
  {
    id: "ui",
    icon: "display",
    label: t("presetUi"),
    detail: isConvert.value ? t("presetUiConvert") : t("presetUiSame"),
  },
  {
    id: "lossless",
    icon: "swap",
    label: isConvert.value ? t("presetLosslessConvert") : t("presetLosslessSame"),
    detail: isConvert.value ? t("presetLosslessConvertDetail") : t("presetLosslessSameDetail"),
  },
]);

const activeDetail = computed(
  () => presets.value.find((p) => p.id === store.settings.preset)?.detail ?? "",
);

const resizeModes = computed<Array<{ id: ResizeMode; label: string }>>(() => [
  { id: "none", label: t("resizeNone") },
  { id: "maxWidth", label: t("resizeMaxWidth") },
  { id: "maxHeight", label: t("resizeMaxHeight") },
  { id: "maxEdge", label: t("resizeMaxEdge") },
  { id: "percent", label: t("resizePercent") },
]);

const activeResizeLabel = computed(
  () => resizeModes.value.find((m) => m.id === store.settings.resize.mode)?.label ?? t("resizeNone"),
);

const sliderDisabled = computed(
  () =>
    store.running ||
    store.settings.preset === "lossless" ||
    store.settings.outputFormat === "png",
);

function setControlMode(mode: ControlMode) {
  if (store.running) return;
  store.settings.controlMode = mode;
  void store.persist();
}

function setSmartGoal(goal: SmartGoal) {
  if (store.running) return;
  store.settings.smart.goal = goal;
  void store.persist();
}

function setSmartStrength(strength: SmartStrength) {
  if (store.running) return;
  store.settings.smart.strength = strength;
  void store.persist();
}

function setFormat(format: OutputFormat) {
  if (store.running) return;
  store.settings.outputFormat = format;
  void store.persist();
}

function setPreset(preset: Preset) {
  if (store.running) return;
  store.settings.preset = preset;
  if (preset === "lossless") {
    store.settings.lossy = false;
    store.settings.quality.enabled = false;
  }
  void store.persist();
}

function toggleFlip(axis: "horizontal" | "vertical") {
  if (store.running) return;
  store.settings.flip[axis] = !store.settings.flip[axis];
  void store.persist();
}

const activeFlipAxes = computed(() => {
  const axes: string[] = [];
  if (store.settings.flip.horizontal) axes.push(t("flipHorizontal"));
  if (store.settings.flip.vertical) axes.push(t("flipVertical"));
  return axes.join(" + ");
});

function clearFlip() {
  if (store.running) return;
  store.settings.flip.horizontal = false;
  store.settings.flip.vertical = false;
  void store.persist();
}

function selectResizeMode(next: ResizeMode) {
  store.settings.resize.mode = next;
  resizeMenuOpen.value = false;
  if (next === "percent" && (store.settings.resize.value > 100 || store.settings.resize.value < 10)) {
    store.settings.resize.value = 80;
  } else if (next !== "percent" && next !== "none" && store.settings.resize.value <= 100) {
    store.settings.resize.value = 1600;
  }
  void store.persist();
}

function onDocPointerDown(event: PointerEvent) {
  if (!resizeMenuOpen.value) return;
  if (resizeWrap.value && !resizeWrap.value.contains(event.target as Node)) {
    resizeMenuOpen.value = false;
  }
}

function onDocKeyDown(event: KeyboardEvent) {
  if (event.key === "Escape" && resizeMenuOpen.value) {
    resizeMenuOpen.value = false;
  }
}

onMounted(() => {
  document.addEventListener("pointerdown", onDocPointerDown);
  document.addEventListener("keydown", onDocKeyDown);
});

onUnmounted(() => {
  document.removeEventListener("pointerdown", onDocPointerDown);
  document.removeEventListener("keydown", onDocKeyDown);
});
</script>

<template>
  <aside class="control-rail">
    <div v-if="store.running" class="rail-lock-note">
      {{ t("railLocked") }}
    </div>
    <div v-if="activeFlipAxes" class="rail-flip-note">
      <span>{{ t("flipActiveHint", { axes: activeFlipAxes }) }}</span>
      <button type="button" class="link-btn" :disabled="store.running" @click="clearFlip">
        {{ t("flipTurnOff") }}
      </button>
    </div>

    <section class="rail-section">
      <div class="seg" role="tablist">
        <button
          type="button"
          class="seg-btn"
          :class="{ active: store.settings.controlMode === 'smart' }"
          :disabled="store.running"
          @click="setControlMode('smart')"
        >
          {{ t("modeSmart") }}
        </button>
        <button
          type="button"
          class="seg-btn"
          :class="{ active: store.settings.controlMode === 'pro' }"
          :disabled="store.running"
          @click="setControlMode('pro')"
        >
          {{ t("modePro") }}
        </button>
      </div>
    </section>

    <template v-if="store.settings.controlMode === 'smart'">
      <section class="rail-section">
        <div class="rail-label">{{ t("smartGoal") }}</div>
        <div class="seg" role="radiogroup">
          <button
            v-for="item in smartGoals"
            :key="item.id"
            type="button"
            class="seg-btn"
            :class="{ active: store.settings.smart.goal === item.id }"
            :disabled="store.running"
            @click="setSmartGoal(item.id)"
          >
            {{ item.label }}
          </button>
        </div>
        <div class="rail-label" style="margin-top: 4px">{{ t("smartStrength") }}</div>
        <div class="seg" role="radiogroup">
          <button
            v-for="item in smartStrengths"
            :key="item.id"
            type="button"
            class="seg-btn"
            :class="{ active: store.settings.smart.strength === item.id }"
            :disabled="store.running"
            @click="setSmartStrength(item.id)"
          >
            {{ item.label }}
          </button>
        </div>
        <p class="rail-hint">{{ smartDetail }}</p>
        <p class="rail-hint">{{ t("smartSummary") }}</p>
      </section>
    </template>

    <template v-else>
      <section class="rail-section">
        <div class="rail-label">{{ t("format") }}</div>
        <div class="seg" role="radiogroup">
          <button
            v-for="item in formats"
            :key="item.id"
            type="button"
            class="seg-btn"
            :class="{ active: store.settings.outputFormat === item.id }"
            :disabled="store.running"
            @click="setFormat(item.id)"
          >
            {{ item.label }}
          </button>
        </div>
      </section>

      <section class="rail-section">
        <div class="rail-label">{{ t("quality") }}</div>
        <div class="preset-grid">
          <button
            v-for="item in presets"
            :key="item.id"
            type="button"
            class="preset-card"
            :class="{ active: store.settings.preset === item.id }"
            :disabled="store.running"
            @click="setPreset(item.id)"
          >
            <AppIcon :name="item.icon" :size="15" />
            <span>{{ item.label }}</span>
          </button>
        </div>
        <p class="rail-hint">{{ activeDetail }}</p>
        <p
          v-if="store.settings.outputFormat === 'jpeg' && store.settings.preset === 'lossless'"
          class="rail-hint"
          style="color: var(--warning)"
        >
          {{ t("jpegMaxQualityHint") }}
        </p>

        <div class="inline-row" style="margin-top: 2px">
          <label style="display: inline-flex; align-items: center; gap: 6px; font-size: 12px; cursor: pointer">
            <input
              v-model="store.settings.quality.enabled"
              class="switch"
              type="checkbox"
              :disabled="sliderDisabled"
              @change="store.persist()"
            />
            <span>{{ t("customQuality") }}</span>
          </label>
          <span class="mono-num" style="font-size: 11px; color: var(--text-secondary); flex-shrink: 0; padding-right: 2px">
            {{ store.settings.quality.enabled ? store.settings.quality.value : t("customQualityOff") }}
          </span>
        </div>
        <input
          v-if="store.settings.quality.enabled"
          v-model.number="store.settings.quality.value"
          class="slider"
          type="range"
          min="1"
          max="100"
          :disabled="sliderDisabled"
          @change="store.persist()"
        />
        <p v-if="store.settings.outputFormat === 'png'" class="rail-hint">
          {{ t("customQualityPngHint") }}
        </p>
      </section>
    </template>

    <section class="rail-section">
      <div class="rail-label">
        <span>{{ t("resize") }}</span>
        <span style="color: var(--text-muted); font-weight: 400">{{ t("resizeNeverUpscale") }}</span>
      </div>
      <div class="resize-row">
        <div ref="resizeWrap" class="custom-select-wrap">
          <button
            type="button"
            class="custom-select-trigger"
            :disabled="store.running"
            aria-haspopup="listbox"
            :aria-expanded="resizeMenuOpen"
            @click="resizeMenuOpen = !resizeMenuOpen"
          >
            <span class="truncate">{{ activeResizeLabel }}</span>
            <AppIcon
              name="chevron"
              :size="13"
              :style="{
                color: 'var(--text-secondary)',
                flexShrink: 0,
                transform: resizeMenuOpen ? 'rotate(180deg)' : 'rotate(0deg)',
                transition: 'transform 120ms ease-out',
              }"
            />
          </button>
          <div v-if="resizeMenuOpen" class="custom-select-menu" role="listbox">
            <button
              v-for="m in resizeModes"
              :key="m.id"
              type="button"
              role="option"
              class="custom-select-option"
              :class="{ active: store.settings.resize.mode === m.id }"
              :aria-selected="store.settings.resize.mode === m.id"
              @click="selectResizeMode(m.id)"
            >
              <span>{{ m.label }}</span>
              <AppIcon v-if="store.settings.resize.mode === m.id" name="check" :size="12" style="color: var(--accent)" />
            </button>
          </div>
        </div>
        <div class="num-field">
          <input
            v-model.number="store.settings.resize.value"
            class="num-input"
            type="number"
            :min="store.settings.resize.mode === 'percent' ? 10 : 1"
            :max="store.settings.resize.mode === 'percent' ? 100 : 16384"
            :disabled="store.running || store.settings.resize.mode === 'none'"
            @change="store.persist()"
          />
          <span class="num-unit">{{ store.settings.resize.mode === "percent" ? "%" : "px" }}</span>
        </div>
      </div>
    </section>

    <section class="rail-section">
      <div class="rail-label">{{ t("flip") }}</div>
      <div class="flip-grid">
        <button
          type="button"
          class="flip-btn"
          :class="{ active: store.settings.flip.horizontal }"
          :disabled="store.running"
          :aria-pressed="store.settings.flip.horizontal"
          @click="toggleFlip('horizontal')"
        >
          <AppIcon name="flip-h" :size="14" />
          <span>{{ t("flipHorizontal") }}</span>
        </button>
        <button
          type="button"
          class="flip-btn"
          :class="{ active: store.settings.flip.vertical }"
          :disabled="store.running"
          :aria-pressed="store.settings.flip.vertical"
          @click="toggleFlip('vertical')"
        >
          <AppIcon name="flip-v" :size="14" />
          <span>{{ t("flipVertical") }}</span>
        </button>
      </div>
      <p v-if="store.settings.flip.horizontal && store.settings.flip.vertical" class="rail-hint">
        {{ t("flipBothHint") }}
      </p>
    </section>

    <section v-if="store.showLossy" class="rail-section">
      <div class="inline-row">
        <span style="font-size: 12px; font-weight: 500">{{ t("lossy") }}</span>
        <label style="display: inline-flex; align-items: center; gap: 6px; font-size: 11px; color: var(--text-secondary)">
          <input
            v-model="store.settings.lossy"
            class="switch"
            type="checkbox"
            :disabled="store.running || store.settings.preset === 'lossless'"
            @change="store.persist()"
          />
          <span>{{ store.settings.lossy ? t("on") : t("off") }}</span>
        </label>
      </div>
      <p class="rail-hint">{{ t("lossyHint") }}</p>
    </section>

    <section
      v-if="
        store.jpegAlphaWarn ||
        store.pngFromJpegWarn ||
        store.animatedWebpWarn ||
        store.animatedWebpFlipWarn ||
        store.resizeOriginalWarn ||
        store.svgVectorKeptWarn
      "
      class="rail-section"
      style="gap: 6px"
    >
      <div v-if="store.jpegAlphaWarn" class="callout callout-warn">
        <AppIcon name="alert" :size="13" />
        <span>{{ t("warnAlpha") }}</span>
      </div>
      <div v-if="store.pngFromJpegWarn" class="callout callout-warn">
        <AppIcon name="alert" :size="13" />
        <span>{{ t("warnJpegPng") }}</span>
      </div>
      <div v-if="store.animatedWebpWarn" class="callout callout-info">
        <AppIcon name="info" :size="13" />
        <span>{{ t("warnAnimatedWebp") }}</span>
      </div>
      <div v-if="store.animatedWebpFlipWarn" class="callout callout-warn">
        <AppIcon name="alert" :size="13" />
        <span>{{ t("warnAnimatedWebpFlip") }}</span>
      </div>
      <div v-if="store.resizeOriginalWarn" class="callout callout-info">
        <AppIcon name="info" :size="13" />
        <span>{{ t("warnResizeOriginal") }}</span>
      </div>
      <div v-if="store.svgVectorKeptWarn" class="callout callout-info">
        <AppIcon name="info" :size="13" />
        <span>{{ t("warnSvgVectorKept") }}</span>
      </div>
    </section>

    <section v-if="store.settings.controlMode === 'pro'" class="rail-section">
      <button
        type="button"
        class="rail-label"
        style="border: 0; background: transparent; padding: 0; width: 100%"
        @click="enginesOpen = !enginesOpen"
      >
        <span>{{ t("engines") }}</span>
        <span style="display: inline-flex; align-items: center; gap: 6px">
          <span class="mono-num engine-ready-pill">
            <span class="dot dot-ok" />
            {{ engineReadySummary }}
          </span>
          <AppIcon
            name="chevron"
            :size="14"
            :style="{ transform: enginesOpen ? 'rotate(180deg)' : 'rotate(0deg)', transition: 'transform 120ms ease-out' }"
          />
        </span>
      </button>
      <div v-show="enginesOpen" style="display: flex; flex-direction: column; gap: 4px">
        <template v-for="group in engineGroups" :key="group.title">
          <div class="engine-group-title">{{ group.title }}</div>
          <label v-for="eng in group.items" :key="eng.key" class="engine-row">
            <div class="engine-row-info">
              <span class="engine-row-title">
                <span
                  class="dot"
                  :class="store.engineMap[eng.bin]?.available === false ? 'dot-miss' : 'dot-ok'"
                />
                <span>{{ eng.label }}</span>
                <span
                  v-if="store.engineMap[eng.bin]?.available === false"
                  class="badge badge-warning"
                  style="height: 16px; padding: 0 5px; font-size: 10px"
                >
                  {{ t("engineMissingTag") }}
                </span>
              </span>
              <span class="engine-row-sub">{{ eng.hint }}</span>
            </div>
            <input
              v-model="store.settings.engines[eng.key]"
              class="switch"
              type="checkbox"
              :disabled="store.running"
              @change="store.persist()"
            />
          </label>
        </template>
      </div>
    </section>
  </aside>
</template>
