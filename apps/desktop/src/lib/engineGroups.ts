import type { EngineKey } from "@pare/contracts";
import { computed } from "vue";
import { t } from "../i18n";

export interface EngineItem {
  key: EngineKey;
  bin: string;
  label: string;
  hint: string;
}

export interface EngineGroup {
  title: string;
  items: EngineItem[];
}

export function useEngineGroups() {
  return computed<EngineGroup[]>(() => [
    {
      title: t("engineGroupPng"),
      items: [
        { key: "oxipng", bin: "oxipng", label: t("engineOxipng"), hint: t("engineOxipngHint") },
        { key: "pngquant", bin: "pngquant", label: t("enginePngquant"), hint: t("enginePngquantHint") },
        { key: "zopflipng", bin: "zopflipng", label: t("engineZopflipng"), hint: t("engineZopflipngHint") },
      ],
    },
    {
      title: t("engineGroupJpeg"),
      items: [
        { key: "jpegtran", bin: "jpegtran", label: t("engineJpegtran"), hint: t("engineJpegtranHint") },
        { key: "jpegoptim", bin: "jpegoptim", label: t("engineJpegoptim"), hint: t("engineJpegoptimHint") },
      ],
    },
    {
      title: t("engineGroupOther"),
      items: [
        { key: "gifsicle", bin: "gifsicle", label: t("engineGifsicle"), hint: t("engineGifsicleHint") },
        { key: "svgcleaner", bin: "svgcleaner", label: t("engineSvgcleaner"), hint: t("engineSvgcleanerHint") },
      ],
    },
  ]);
}
