<script setup lang="ts">
import { computed, watch } from "vue";
import type { FileStatus, Kind } from "@pare/contracts";
import AppIcon from "../../components/AppIcon.vue";
import { useThumbnails } from "../../composables/useThumbnails";
import { statusLabel, t, warningLabel } from "../../i18n";
import { formatPareError } from "../../lib/errors";
import { formatBytes, formatDelta, formatDimChange } from "../../lib/format";
import { useBatchStore, type FileRow } from "../../stores/batch";

const emit = defineEmits<{ preview: [id: string] }>();
const store = useBatchStore();
const thumbs = useThumbnails();

watch(
  () => store.files.map((f) => f.inputPath).join("\n"),
  () => {
    for (const file of store.files) {
      if (file.kind !== "other") thumbs.ensure(file.inputPath);
    }
  },
  { immediate: true },
);

const downloadable = computed(() => store.files.filter((file) => !!file.outputPath));
const allChecked = computed(
  () =>
    downloadable.value.length > 0 &&
    downloadable.value.every((file) => store.selected.includes(file.id)),
);

function statusIcon(status: FileStatus) {
  if (status === "done" || status === "unchanged" || status === "first-frame") return "check";
  if (status === "failed") return "x";
  if (status === "running") return "spinner";
  if (status === "cancelled") return "minus";
  if (status === "unsupported") return "alert";
  return "clock";
}

function kindIcon(kind: Kind) {
  return kind === "other" ? "file" : "image";
}

function deltaBadgeClass(ratio: number | null) {
  if (ratio == null || Math.round(ratio * 100) === 0) return "flat";
  return ratio < 0 ? "down" : "up";
}

function rowMeta(file: FileRow): { text: string; tone: "" | "err" | "warn" } {
  if (file.error) {
    return { text: formatPareError(file.error), tone: "err" };
  }
  const parts: string[] = [];
  const inExt = file.kind.toUpperCase();
  const outExt = file.outputPath ? file.outputPath.split(".").pop()?.toUpperCase() || inExt : inExt;
  if (file.outputPath && outExt !== inExt) {
    parts.push(`${inExt} → ${outExt}`);
  } else {
    parts.push(inExt);
  }
  if (file.animated) parts.push("ANIM");
  if (file.hasAlpha && file.kind !== "jpeg") parts.push("α");
  if (file.engine) parts.push(file.engine);
  const dims = formatDimChange(file.width, file.height, file.outputWidth, file.outputHeight);
  if (dims !== "—") parts.push(dims);
  if (file.status === "waiting" || file.status === "running") {
    parts.push(formatBytes(file.inputBytes));
  }
  if (file.warningCode) {
    parts.push(warningLabel(file.warningCode));
    return { text: parts.join(" · "), tone: "warn" };
  }
  return { text: parts.join(" · "), tone: "" };
}
</script>

<template>
  <section class="queue-board">
    <div class="sub-toolbar">
      <div class="sub-toolbar-left">
        <div class="filter-pills" role="tablist">
          <button
            type="button"
            class="filter-pill"
            :class="{ active: store.queueFilter === 'all' }"
            @click="store.queueFilter = 'all'"
          >
            {{ t("filterAll", { count: store.filterCounts.all }) }}
          </button>
          <button
            type="button"
            class="filter-pill"
            :class="{ active: store.queueFilter === 'done' }"
            @click="store.queueFilter = 'done'"
          >
            {{ t("filterDone", { count: store.filterCounts.done }) }}
          </button>
          <button
            type="button"
            class="filter-pill danger-text"
            :class="{ active: store.queueFilter === 'failed' }"
            @click="store.queueFilter = 'failed'"
          >
            {{ t("filterFailed", { count: store.filterCounts.failed }) }}
          </button>
        </div>

        <label v-if="downloadable.length > 0" class="select-all-chip" :title="t('checkTitle')">
          <input
            type="checkbox"
            class="check-box"
            :checked="allChecked"
            @change="store.toggleAllDownloadable(($event.target as HTMLInputElement).checked)"
          />
          <span>{{ t("selectAll") }}</span>
        </label>
      </div>

      <div class="sub-toolbar-right">
        <span v-if="store.summary.larger > 0" class="larger-text mono-num">
          {{ t("summaryLarger", { count: store.summary.larger }) }}
        </span>
        <span v-if="store.summary.saved > 0" class="saved-text mono-num">
          {{ t("summarySaved", { size: formatBytes(store.summary.saved) }) }}
        </span>
        <button
          v-if="!store.running && store.undoableJobs.length > 0"
          type="button"
          class="btn btn-pill btn-sm"
          @click="store.undoOutputs()"
        >
          <AppIcon name="undo" :size="12" />
          {{ t("undoAll", { count: store.undoableJobs.length }) }}
        </button>
        <button
          v-if="!store.running && store.hasCompletedRerunnable"
          type="button"
          class="btn btn-pill btn-sm"
          @click="store.rerun()"
        >
          <AppIcon name="retry" :size="12" />
          {{ t("rerunAll", { count: store.rerunnableJobs.length }) }}
        </button>
        <button
          v-if="!store.running && store.retryableJobs.length > 0"
          type="button"
          class="btn btn-pill btn-sm btn-danger"
          @click="store.retry()"
        >
          <AppIcon name="retry" :size="12" />
          {{ t("retryFailed", { count: store.retryableJobs.length }) }}
        </button>
        <button
          type="button"
          class="btn btn-pill btn-sm"
          :disabled="!store.desktop"
          @click="store.pickFiles()"
        >
          + {{ t("addMore") }}
        </button>
      </div>
    </div>

    <div v-if="store.running" class="progress-track queue-progress" aria-label="Progress">
      <div class="progress-fill" :style="{ width: `${store.summary.progressPct}%` }" />
    </div>

    <div class="queue-list">
      <article
        v-for="file in store.filteredFiles"
        :key="file.id"
        class="queue-row"
        :class="{ running: file.status === 'running', failed: file.status === 'failed' }"
      >
        <button
          type="button"
          class="thumb-btn"
          :class="{ 'thumb-err': file.status === 'failed' }"
          :disabled="file.kind === 'other'"
          :title="file.kind !== 'other' ? t('previewOpenHint') : undefined"
          @click="emit('preview', file.id)"
        >
          <img v-if="thumbs.get(file.inputPath)" :src="thumbs.get(file.inputPath)" alt="" />
          <AppIcon v-else :name="kindIcon(file.kind)" :size="15" />
        </button>

        <div class="row-info">
          <button
            type="button"
            class="file-open"
            :disabled="file.kind === 'other'"
            :title="file.relativePath"
            @click="emit('preview', file.id)"
          >
            {{ file.relativePath }}
          </button>
          <span class="file-sub mono-num" :class="rowMeta(file).tone" :title="rowMeta(file).text">
            {{ rowMeta(file).text }}
          </span>
        </div>

        <div class="row-tail">
          <!-- Secondary actions: revealed on row hover or keyboard focus-within so dimensions never clip -->
          <div class="row-secondary-actions">
            <button
              v-if="file.outputPath && !store.running"
              type="button"
              class="row-btn"
              :title="t('rowRerun')"
              @click="store.rerunOne(file.id)"
            >
              {{ t("rowRerun") }}
            </button>
            <button
              v-if="file.outputPath && !store.running"
              type="button"
              class="row-btn"
              :title="t('rowUndo')"
              @click="store.undoOne(file.id)"
            >
              {{ t("rowUndo") }}
            </button>
            <button
              v-if="file.outputPath"
              type="button"
              class="row-btn icon-only"
              :title="t('rowReveal')"
              :aria-label="t('rowReveal')"
              @click="store.revealOutputFile(file.id)"
            >
              <AppIcon name="folder" :size="12" />
            </button>
            <button
              v-if="file.outputPath"
              type="button"
              class="row-btn icon-only"
              :title="t('rowSave')"
              :aria-label="t('rowSave')"
              @click="store.downloadOne(file.id)"
            >
              <AppIcon name="download" :size="12" />
            </button>
            <button
              type="button"
              class="row-btn icon-only danger"
              :disabled="file.status === 'running'"
              :title="t('rowRemove')"
              :aria-label="t('rowRemove')"
              @click="store.remove(file.id)"
            >
              <AppIcon name="x" :size="12" />
            </button>
          </div>

          <!-- Always-visible primary row action -->
          <button
            v-if="file.status === 'waiting' && file.kind !== 'other' && !store.running"
            type="button"
            class="row-btn pill-action"
            @click="store.startOne(file.id)"
          >
            {{ t("rowStart") }}
          </button>
          <button
            v-else-if="(file.status === 'failed' || file.status === 'cancelled') && !store.running"
            type="button"
            class="row-btn pill-action primary"
            @click="store.retryOne(file.id)"
          >
            {{ t("rowRetry") }}
          </button>
          <button
            v-else-if="file.outputPath && !store.running"
            type="button"
            class="row-btn pill-action"
            :title="t('rowCompare')"
            @click="emit('preview', file.id)"
          >
            {{ t("rowCompare") }}
          </button>

          <!-- Output size delta or status badge -->
          <div v-if="file.outputBytes != null && file.status !== 'unchanged' && file.status !== 'running'" class="row-delta mono-num">
            <span class="row-size-pair">
              <span class="size-in">{{ formatBytes(file.inputBytes) }}</span>
              <span class="size-arrow">→</span>
              <strong>{{ formatBytes(file.outputBytes) }}</strong>
            </span>
            <span class="delta-pill" :class="deltaBadgeClass(file.deltaRatio)">
              {{ formatDelta(file.deltaRatio) }}
            </span>
          </div>
          <span v-else class="status-pill-chip" :class="file.status">
            <AppIcon v-if="file.status === 'running'" :name="statusIcon(file.status)" :size="11" class="spin" />
            {{ statusLabel(file.status) }}
          </span>

          <!-- Right-aligned export selection checkbox -->
          <input
            type="checkbox"
            class="check-box row-check"
            :disabled="!file.outputPath"
            :checked="!!file.outputPath && store.selected.includes(file.id)"
            @change="store.toggleSelected(file.id, ($event.target as HTMLInputElement).checked)"
          />
        </div>
      </article>
    </div>
  </section>
</template>
