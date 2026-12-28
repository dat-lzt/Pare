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

function deltaClass(ratio: number | null) {
  if (ratio == null || Math.round(ratio * 100) === 0) return "delta-flat";
  return ratio < 0 ? "delta-down" : "delta-up";
}

function subtitle(file: FileRow): { text: string; tone: "" | "err" | "warn" } {
  if (file.error) {
    return { text: formatPareError(file.error), tone: "err" };
  }
  const parts = [file.kind.toUpperCase()];
  if (file.animated) parts.push("ANIM");
  if (file.hasAlpha && file.kind !== "jpeg") parts.push("α");
  if (file.engine) parts.push(file.engine);
  if (file.warningCode) {
    return { text: `${parts.join(" · ")} · ${warningLabel(file.warningCode)}`, tone: "warn" };
  }
  return { text: parts.join(" · "), tone: "" };
}
</script>

<template>
  <section class="table-card">
    <div class="summary-strip">
      <div class="summary-left">
        <strong class="mono-num">
          {{ t("summaryTotal", { count: store.summary.total, size: formatBytes(store.summary.inputTotal) }) }}
        </strong>
        <span v-if="store.running" class="badge badge-info mono-num">
          {{ t("summaryRunning", { done: store.summary.finished, total: store.summary.processableTotal }) }}
        </span>
        <span v-if="store.summary.done > 0" class="badge badge-success mono-num">
          {{ t("summaryDoneCount", { count: store.summary.done }) }}
        </span>
        <span v-if="store.summary.unchanged > 0" class="badge mono-num">
          {{ t("summaryUnchangedCount", { count: store.summary.unchanged }) }}
        </span>
        <span v-if="store.summary.failed > 0" class="badge badge-danger mono-num">
          {{ t("summaryFailedCount", { count: store.summary.failed }) }}
        </span>
        <span v-if="store.summary.cancelled > 0" class="badge mono-num">
          {{ t("summaryCancelledCount", { count: store.summary.cancelled }) }}
        </span>
      </div>
      <div class="summary-right">
        <span v-if="store.summary.larger > 0" class="larger-text mono-num">
          {{ t("summaryLarger", { count: store.summary.larger }) }}
        </span>
        <span v-if="store.summary.saved > 0" class="saved-text mono-num">
          {{ t("summarySaved", { size: formatBytes(store.summary.saved) }) }}
        </span>
        <button
          v-if="!store.running && store.undoableJobs.length > 0"
          type="button"
          class="btn btn-sm"
          @click="store.undoOutputs()"
        >
          <AppIcon name="undo" :size="12" />
          {{ t("undoAll", { count: store.undoableJobs.length }) }}
        </button>
        <button
          v-if="!store.running && store.hasCompletedRerunnable"
          type="button"
          class="btn btn-sm"
          @click="store.rerun()"
        >
          <AppIcon name="retry" :size="12" />
          {{ t("rerunAll", { count: store.rerunnableJobs.length }) }}
        </button>
        <button
          v-else-if="!store.running && store.retryableJobs.length > 0"
          type="button"
          class="btn btn-sm"
          @click="store.retry()"
        >
          <AppIcon name="retry" :size="12" />
          {{ t("retryFailed", { count: store.retryableJobs.length }) }}
        </button>
      </div>
    </div>

    <div v-if="store.running" class="progress-track" aria-label="Progress">
      <div class="progress-fill" :style="{ width: `${store.summary.progressPct}%` }" />
    </div>

    <div class="table-scroll">
      <table class="queue-table">
        <thead>
          <tr>
            <th class="col-check">
              <input
                type="checkbox"
                class="check-box"
                :title="t('checkTitle')"
                :checked="allChecked"
                :disabled="!downloadable.length"
                @change="store.toggleAllDownloadable(($event.target as HTMLInputElement).checked)"
              />
            </th>
            <th>{{ t("colFile") }}</th>
            <th class="col-dims">{{ t("colDims") }}</th>
            <th class="col-size">{{ t("colInput") }}</th>
            <th class="col-size">{{ t("colResult") }}</th>
            <th class="col-delta">{{ t("colDelta") }}</th>
            <th class="col-status">{{ t("colStatus") }}</th>
            <th class="col-actions">{{ t("colActions") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="file in store.files" :key="file.id">
            <td class="col-check">
              <input
                type="checkbox"
                class="check-box"
                :disabled="!file.outputPath"
                :checked="!!file.outputPath && store.selected.includes(file.id)"
                @change="store.toggleSelected(file.id, ($event.target as HTMLInputElement).checked)"
              />
            </td>
            <td>
              <div class="file-cell">
                <button
                  type="button"
                  class="thumb-btn"
                  :disabled="file.kind === 'other'"
                  :title="file.kind !== 'other' ? t('previewOpenHint') : undefined"
                  @click="emit('preview', file.id)"
                >
                  <img v-if="thumbs.get(file.inputPath)" :src="thumbs.get(file.inputPath)" alt="" />
                  <AppIcon v-else :name="kindIcon(file.kind)" :size="14" />
                </button>
                <div class="file-meta">
                  <button
                    type="button"
                    class="file-open"
                    :disabled="file.kind === 'other'"
                    :title="file.relativePath"
                    @click="emit('preview', file.id)"
                  >
                    {{ file.relativePath }}
                  </button>
                  <span class="file-sub" :class="subtitle(file).tone" :title="subtitle(file).text">
                    {{ subtitle(file).text }}
                  </span>
                </div>
              </div>
            </td>
            <td class="dims-cell mono-num" :title="formatDimChange(file.width, file.height, file.outputWidth, file.outputHeight)">
              {{ formatDimChange(file.width, file.height, file.outputWidth, file.outputHeight) }}
            </td>
            <td class="num-cell mono-num">{{ formatBytes(file.inputBytes) }}</td>
            <td class="num-cell mono-num">{{ formatBytes(file.outputBytes) }}</td>
            <td class="num-cell mono-num" :class="deltaClass(file.deltaRatio)">
              {{ formatDelta(file.deltaRatio) }}
            </td>
            <td>
              <span class="status-pill" :class="file.status">
                <AppIcon :name="statusIcon(file.status)" :size="12" :class="{ spin: file.status === 'running' }" />
                {{ statusLabel(file.status) }}
              </span>
            </td>
            <td class="col-actions">
              <div class="row-actions">
                <button
                  v-if="file.status === 'waiting' && file.kind !== 'other' && !store.running"
                  type="button"
                  class="row-btn primary"
                  @click="store.startOne(file.id)"
                >
                  {{ t("rowStart") }}
                </button>
                <button
                  v-if="(file.status === 'failed' || file.status === 'cancelled') && !store.running"
                  type="button"
                  class="row-btn primary"
                  @click="store.retryOne(file.id)"
                >
                  {{ t("rowRetry") }}
                </button>
                <button
                  v-if="file.outputPath && !store.running"
                  type="button"
                  class="row-btn"
                  :title="t('rowCompare')"
                  @click="emit('preview', file.id)"
                >
                  {{ t("rowCompare") }}
                </button>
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
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
