<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import AppIcon from "../../components/AppIcon.vue";
import { t } from "../../i18n";
import * as api from "../../lib/api";
import { formatPareError } from "../../lib/errors";
import { fileExtUpper, formatBytes, formatDelta, formatDimChange } from "../../lib/format";
import type { FileRow } from "../../stores/batch";

type ViewMode = "single" | "toggle" | "split" | "side";
type Backdrop = "checker" | "dark" | "light";

const props = defineProps<{ files: FileRow[]; currentId: string }>();
const emit = defineEmits<{ close: []; "update:currentId": [id: string] }>();

const viewable = computed(() => props.files.filter((file) => file.kind !== "other"));
const index = computed(() => viewable.value.findIndex((file) => file.id === props.currentId));
const file = computed(() => (index.value >= 0 ? viewable.value[index.value] : undefined));
const hasOutput = computed(() => !!file.value?.outputPath);

const viewMode = ref<ViewMode>("split");
const showingOriginal = ref(false);
const splitPct = ref(52);
const backdrop = ref<Backdrop>("checker");

const originalSrc = ref("");
const outputSrc = ref("");
const loading = ref(false);
const error = ref("");
const naturalW = ref(0);
const naturalH = ref(0);

const zoomMode = ref<"fit" | "manual">("fit");
const scale = ref(1);
const panX = ref(0);
const panY = ref(0);
const stageTick = ref(0);
const panning = ref(false);
const draggingSplit = ref(false);

const stage = ref<HTMLElement | null>(null);
const dialog = ref<HTMLElement | null>(null);

let reqSeq = 0;
let panDragging = false;
let startX = 0;
let startY = 0;
let panStartX = 0;
let panStartY = 0;
let observer: ResizeObserver | undefined;

const effectiveMode = computed<ViewMode>(() => (hasOutput.value ? viewMode.value : "single"));

const activeSingleSrc = computed(() => {
  if (!hasOutput.value) return originalSrc.value;
  if (effectiveMode.value === "single") return showingOriginal.value ? originalSrc.value : outputSrc.value;
  return showingOriginal.value ? originalSrc.value : outputSrc.value;
});

const hasPrev = computed(() => index.value > 0);
const hasNext = computed(() => index.value >= 0 && index.value < viewable.value.length - 1);

const formatBadge = computed(() => {
  const cur = file.value;
  if (!cur) return "";
  const inExt = fileExtUpper(cur.inputPath);
  if (!cur.outputPath) return inExt;
  const outExt = fileExtUpper(cur.outputPath);
  return inExt === outExt ? inExt : `${inExt} → ${outExt}`;
});

const sizeDiffText = computed(() => {
  const cur = file.value;
  if (!cur) return "";
  if (!cur.outputPath || cur.outputBytes == null) return formatBytes(cur.inputBytes);
  return `${formatBytes(cur.inputBytes)} → ${formatBytes(cur.outputBytes)} · ${formatDelta(cur.deltaRatio)}`;
});

const dimsText = computed(() => {
  const cur = file.value;
  if (!cur) return "";
  return formatDimChange(cur.width ?? naturalW.value, cur.height ?? naturalH.value, cur.outputWidth, cur.outputHeight);
});

const deltaTone = computed(() => {
  const r = file.value?.deltaRatio;
  if (r == null || Math.round(r * 100) === 0) return "";
  return r < 0 ? "color: var(--success)" : "color: var(--warning)";
});

function stageSize() {
  const el = stage.value;
  return el ? { w: el.clientWidth, h: el.clientHeight } : { w: 0, h: 0 };
}

function fitScale() {
  void stageTick.value;
  if (!naturalW.value || !naturalH.value) return 1;
  const { w, h } = stageSize();
  if (w < 4 || h < 4) return 1;
  const paneW = effectiveMode.value === "side" ? Math.max(4, (w - 1) / 2) : w;
  const pad = effectiveMode.value === "side" ? 24 : 32;
  return Math.min(1, (paneW - pad) / naturalW.value, (h - pad) / naturalH.value);
}

function displayScale() {
  return zoomMode.value === "fit" ? fitScale() : scale.value;
}

const percentLabel = computed(() => (naturalW.value ? `${Math.round(displayScale() * 100)}%` : "—"));

const imgBaseStyle = computed(() => ({
  transform: `translate(calc(-50% + ${panX.value}px), calc(-50% + ${panY.value}px)) scale(${displayScale()})`,
}));

const splitBoxStyle = computed(() => {
  const base = imgBaseStyle.value;
  if (!naturalW.value || !naturalH.value) return base;
  return {
    ...base,
    width: `${naturalW.value}px`,
    height: `${naturalH.value}px`,
    objectFit: "fill" as const,
  };
});

const splitOutputStyle = computed(() => ({
  ...splitBoxStyle.value,
  clipPath: `inset(0 0 0 ${splitPct.value}%)`,
}));

const splitOriginalStyle = computed(() => ({
  ...splitBoxStyle.value,
  clipPath: `inset(0 ${100 - splitPct.value}% 0 0)`,
}));

const sideImgStyle = computed(() => splitBoxStyle.value);

const backdropLabel = computed(() => {
  if (backdrop.value === "dark") return t("previewDark");
  if (backdrop.value === "light") return t("previewLight");
  return t("previewChecker");
});

function resetView() {
  zoomMode.value = "fit";
  scale.value = 1;
  panX.value = 0;
  panY.value = 0;
  naturalW.value = 0;
  naturalH.value = 0;
  showingOriginal.value = false;
}

async function load() {
  const cur = file.value;
  const mine = ++reqSeq;
  originalSrc.value = "";
  outputSrc.value = "";
  error.value = "";
  resetView();
  if (!cur) return;
  loading.value = true;
  try {
    const tasks: Array<Promise<void>> = [
      api.readPreview(cur.inputPath).then((res) => {
        if (mine !== reqSeq) return;
        originalSrc.value = `data:${res.mime};base64,${res.base64}`;
        if (res.width && res.height) {
          naturalW.value = res.width;
          naturalH.value = res.height;
        }
      }),
    ];
    if (cur.outputPath) {
      tasks.push(
        api.readPreview(cur.outputPath).then((res) => {
          if (mine !== reqSeq) return;
          outputSrc.value = `data:${res.mime};base64,${res.base64}`;
        }),
      );
    }
    await Promise.all(tasks);
  } catch (err) {
    if (mine !== reqSeq) return;
    error.value = formatPareError(err);
  } finally {
    if (mine === reqSeq) loading.value = false;
  }
}

function onImgLoad(event: Event) {
  const img = event.target as HTMLImageElement;
  if (!naturalW.value && img.naturalWidth) naturalW.value = img.naturalWidth;
  if (!naturalH.value && img.naturalHeight) naturalH.value = img.naturalHeight;
}

function fit() {
  zoomMode.value = "fit";
  panX.value = 0;
  panY.value = 0;
}

function actual() {
  zoomMode.value = "manual";
  scale.value = 1;
  panX.value = 0;
  panY.value = 0;
}

function zoomBy(factor: number, origin?: { x: number; y: number }) {
  const current = displayScale() || 1;
  const next = Math.min(8, Math.max(0.05, current * factor));
  if (origin && stage.value) {
    const rect = stage.value.getBoundingClientRect();
    const mx = origin.x - rect.left - rect.width / 2;
    const my = origin.y - rect.top - rect.height / 2;
    panX.value = mx - ((mx - panX.value) * next) / current;
    panY.value = my - ((my - panY.value) * next) / current;
  }
  zoomMode.value = "manual";
  scale.value = next;
}

function onWheel(event: WheelEvent) {
  if (!originalSrc.value && !outputSrc.value) return;
  zoomBy(event.deltaY < 0 ? 1.12 : 1 / 1.12, { x: event.clientX, y: event.clientY });
}

function onStagePointerDown(event: PointerEvent) {
  if (event.button !== 0 || draggingSplit.value) return;
  panDragging = true;
  panning.value = true;
  startX = event.clientX;
  startY = event.clientY;
  panStartX = panX.value;
  panStartY = panY.value;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
}

function onStagePointerMove(event: PointerEvent) {
  if (draggingSplit.value && stage.value) {
    const rect = stage.value.getBoundingClientRect();
    const pct = ((event.clientX - rect.left) / rect.width) * 100;
    splitPct.value = Math.min(98, Math.max(2, pct));
    return;
  }
  if (!panDragging) return;
  panX.value = panStartX + (event.clientX - startX);
  panY.value = panStartY + (event.clientY - startY);
}

function onStagePointerUp() {
  panDragging = false;
  panning.value = false;
  draggingSplit.value = false;
}

function onSplitHandleDown(event: PointerEvent) {
  event.stopPropagation();
  draggingSplit.value = true;
  stage.value?.setPointerCapture(event.pointerId);
}

function cycleBackdrop() {
  const order: Backdrop[] = ["checker", "dark", "light"];
  backdrop.value = order[(order.indexOf(backdrop.value) + 1) % order.length];
}

function cycleViewMode() {
  if (!hasOutput.value) return;
  const order: ViewMode[] = ["single", "toggle", "split", "side"];
  viewMode.value = order[(order.indexOf(viewMode.value) + 1) % order.length];
}

function go(step: number) {
  const next = viewable.value[index.value + step];
  if (next) emit("update:currentId", next.id);
}

function onKey(event: KeyboardEvent) {
  const target = event.target as HTMLElement | null;
  if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;
  if (event.key === "Escape") {
    event.preventDefault();
    emit("close");
  } else if (event.key === "ArrowLeft") {
    event.preventDefault();
    go(-1);
  } else if (event.key === "ArrowRight") {
    event.preventDefault();
    go(1);
  } else if (event.key === " " && hasOutput.value) {
    event.preventDefault();
    if (viewMode.value === "split" || viewMode.value === "side") viewMode.value = "toggle";
    showingOriginal.value = !showingOriginal.value;
  } else if (event.key.toLowerCase() === "c") {
    event.preventDefault();
    cycleViewMode();
  } else if (event.key === "0") {
    event.preventDefault();
    fit();
  } else if (event.key === "1") {
    event.preventDefault();
    actual();
  } else if (event.key === "+" || event.key === "=") {
    event.preventDefault();
    zoomBy(1.25);
  } else if (event.key === "-") {
    event.preventDefault();
    zoomBy(1 / 1.25);
  }
}

watch([() => props.currentId, () => file.value?.outputPath], () => void load(), { immediate: true });
watch(file, (val) => {
  if (!val) emit("close");
});

onMounted(() => {
  window.addEventListener("keydown", onKey);
  dialog.value?.focus();
  if (stage.value) {
    observer = new ResizeObserver(() => {
      stageTick.value += 1;
    });
    observer.observe(stage.value);
  }
});

onUnmounted(() => {
  reqSeq += 1;
  window.removeEventListener("keydown", onKey);
  observer?.disconnect();
});
</script>

<template>
  <div class="modal-overlay" @click.self="emit('close')">
    <div ref="dialog" class="modal-sheet preview-sheet" role="dialog" aria-modal="true" tabindex="-1">
      <header class="preview-head">
        <div class="preview-meta">
          <strong class="truncate" :title="file?.relativePath">{{ file?.relativePath }}</strong>
          <span class="badge mono-num">{{ formatBadge }}</span>
          <span class="mono-num" style="font-size: 12px" :style="deltaTone">{{ sizeDiffText }}</span>
          <span v-if="dimsText !== '—'" class="mono-num" style="font-size: 11px; color: var(--text-muted)">
            {{ dimsText }}
          </span>
          <span v-if="file?.hasAlpha && file?.kind !== 'jpeg'" class="badge badge-info">
            {{ t("previewTransparent") }}
          </span>
        </div>
        <div class="preview-nav">
          <span class="mono-num" style="font-size: 11px; color: var(--text-muted)">
            {{ t("previewIndex", { current: Math.max(index, 0) + 1, total: viewable.length }) }}
          </span>
          <button type="button" class="btn btn-ghost btn-icon" :title="t('previewPrev')" :disabled="!hasPrev" @click="go(-1)">
            <AppIcon name="chevron-left" :size="15" />
          </button>
          <button type="button" class="btn btn-ghost btn-icon" :title="t('previewNext')" :disabled="!hasNext" @click="go(1)">
            <AppIcon name="chevron-right" :size="15" />
          </button>
          <button type="button" class="btn btn-ghost btn-icon" :title="t('close')" @click="emit('close')">
            <AppIcon name="x" :size="15" />
          </button>
        </div>
      </header>

      <div
        ref="stage"
        class="preview-stage"
        :class="[backdrop, { panning }]"
        @wheel.prevent="onWheel"
        @dblclick="fit"
        @pointerdown="onStagePointerDown"
        @pointermove="onStagePointerMove"
        @pointerup="onStagePointerUp"
        @pointercancel="onStagePointerUp"
      >
        <p v-if="error" class="callout callout-danger" style="position: relative; z-index: 4">{{ error }}</p>
        <p v-else-if="loading" class="preview-loading">{{ t("previewLoading") }}</p>

        <template v-else-if="effectiveMode === 'side' && originalSrc && outputSrc">
          <div class="side-grid">
            <div class="side-pane">
              <img
                class="stage-img"
                :src="originalSrc"
                :style="sideImgStyle"
                alt=""
                draggable="false"
                @load="onImgLoad"
              />
              <span class="stage-tag left">{{ t("previewOriginal") }}</span>
            </div>
            <div class="side-pane">
              <img
                class="stage-img"
                :src="outputSrc"
                :style="sideImgStyle"
                alt=""
                draggable="false"
              />
              <span class="stage-tag left">{{ t("previewOutput") }}</span>
            </div>
          </div>
        </template>

        <template v-else-if="effectiveMode === 'split' && originalSrc && outputSrc">
          <img
            class="stage-img"
            :src="originalSrc"
            :style="splitOriginalStyle"
            alt=""
            draggable="false"
            @load="onImgLoad"
          />
          <img
            class="stage-img"
            :src="outputSrc"
            :style="splitOutputStyle"
            alt=""
            draggable="false"
          />
          <div class="split-line" :style="{ left: `${splitPct}%` }" @pointerdown="onSplitHandleDown">
            <div class="split-handle">
              <AppIcon name="split-arrows" :size="14" />
            </div>
          </div>
          <span class="stage-tag left">{{ t("previewOriginal") }}</span>
          <span class="stage-tag right">{{ t("previewOutput") }}</span>
        </template>

        <template v-else-if="activeSingleSrc">
          <img
            class="stage-img"
            :src="activeSingleSrc"
            :style="imgBaseStyle"
            alt=""
            draggable="false"
            @load="onImgLoad"
          />
          <span v-if="hasOutput" class="stage-tag left">
            {{ showingOriginal ? t("previewOriginal") : t("previewOutput") }}
          </span>
          <span v-else class="stage-tag left">{{ t("previewNoOutput") }}</span>
        </template>
      </div>

      <footer class="preview-foot">
        <div class="preview-zoom">
          <button type="button" class="btn btn-ghost btn-sm btn-pill" :disabled="!naturalW" @click="zoomBy(1 / 1.25)">−</button>
          <span class="mono-num" style="min-width: 44px; text-align: center; font-size: 12px">{{ percentLabel }}</span>
          <button type="button" class="btn btn-ghost btn-sm btn-pill" :disabled="!naturalW" @click="zoomBy(1.25)">+</button>
          <button type="button" class="btn btn-sm btn-pill" :disabled="!naturalW" @click="fit">{{ t("previewFit") }}</button>
          <button type="button" class="btn btn-sm btn-pill" :disabled="!naturalW" @click="actual">{{ t("previewActualShort") }}</button>
        </div>

        <div class="preview-tools">
          <div v-if="hasOutput" class="seg">
            <button
              type="button"
              class="seg-btn"
              :class="{ active: effectiveMode === 'single' }"
              @click="viewMode = 'single'"
            >
              {{ t("previewModeSingle") }}
            </button>
            <button
              type="button"
              class="seg-btn"
              :class="{ active: effectiveMode === 'toggle' }"
              @click="viewMode = 'toggle'"
            >
              {{ t("previewModeToggle") }}
            </button>
            <button
              type="button"
              class="seg-btn"
              :class="{ active: effectiveMode === 'split' }"
              @click="viewMode = 'split'"
            >
              {{ t("previewModeSplit") }}
            </button>
            <button
              type="button"
              class="seg-btn"
              :class="{ active: effectiveMode === 'side' }"
              @click="viewMode = 'side'"
            >
              {{ t("previewModeSide") }}
            </button>
          </div>
          <button
            v-if="hasOutput && (effectiveMode === 'single' || effectiveMode === 'toggle')"
            type="button"
            class="btn btn-sm"
            :title="t('previewHintSpace')"
            @click="showingOriginal = !showingOriginal"
          >
            {{ showingOriginal ? t("previewOriginal") : t("previewOutput") }}
          </button>
          <button type="button" class="btn btn-sm btn-pill" @click="cycleBackdrop">{{ backdropLabel }}</button>
        </div>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.preview-sheet {
  width: min(92vw, 1320px);
  height: min(88vh, 860px);
}

.preview-head {
  height: 48px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 0 12px 0 16px;
  border-bottom: 1px solid var(--border);
  flex-shrink: 0;
}

.preview-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  overflow: hidden;
}

.preview-nav {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

.preview-stage {
  flex: 1 1 auto;
  min-height: 0;
  position: relative;
  overflow: hidden;
  display: grid;
  place-items: center;
  cursor: grab;
  user-select: none;
}

.preview-stage.panning {
  cursor: grabbing;
}

.preview-stage.checker {
  background-color: var(--checker-b);
  background-image:
    linear-gradient(45deg, var(--checker-a) 25%, transparent 25%),
    linear-gradient(-45deg, var(--checker-a) 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, var(--checker-a) 75%),
    linear-gradient(-45deg, transparent 75%, var(--checker-a) 75%);
  background-size: 20px 20px;
  background-position: 0 0, 0 10px, 10px -10px, -10px 0;
}

.preview-stage.dark {
  background: #07080a;
}

.preview-stage.light {
  background: #f5f6f8;
}

.stage-img {
  position: absolute;
  top: 50%;
  left: 50%;
  max-width: none;
  max-height: none;
  transform-origin: center center;
  pointer-events: none;
}

.side-grid {
  position: absolute;
  inset: 0;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 1px;
  background: var(--border);
}

.side-pane {
  position: relative;
  overflow: hidden;
  min-width: 0;
  min-height: 0;
}

.split-line {
  position: absolute;
  top: 0;
  bottom: 0;
  width: 2px;
  background: rgba(255, 255, 255, 0.85);
  box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.35);
  transform: translateX(-50%);
  cursor: ew-resize;
  z-index: 3;
}

.split-handle {
  position: absolute;
  top: 50%;
  left: 50%;
  width: 28px;
  height: 28px;
  transform: translate(-50%, -50%);
  border-radius: 50%;
  background: var(--active);
  color: var(--on-active);
  border: 2px solid var(--surface);
  display: grid;
  place-items: center;
}

.stage-tag {
  position: absolute;
  top: 12px;
  z-index: 3;
  padding: 3px 8px;
  border-radius: var(--radius-pill);
  font-size: 11px;
  font-weight: 500;
  background: rgba(9, 10, 13, 0.72);
  color: #f2f4f7;
  border: 1px solid rgba(255, 255, 255, 0.14);
  pointer-events: none;
}

.stage-tag.left {
  left: 12px;
}

.stage-tag.right {
  right: 12px;
}

.preview-loading {
  color: var(--text-secondary);
  font-size: 12px;
}

.preview-foot {
  height: 48px;
  border-top: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 0 14px;
  flex-shrink: 0;
}

.preview-zoom,
.preview-tools {
  display: flex;
  align-items: center;
  gap: 6px;
}
</style>
