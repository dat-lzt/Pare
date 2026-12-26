import { computed, ref } from "vue";
import type { FileStatus, Language, WarningCode } from "@pare/contracts";
import zhCN from "./messages/zh-CN.json";
import en from "./messages/en.json";

export const languageSetting = ref<Language>("system");

function detectSystemLocale(): "zh-CN" | "en" {
  if (typeof navigator === "undefined") return "zh-CN";
  const lang = navigator.language.toLowerCase();
  return lang.startsWith("zh") ? "zh-CN" : "en";
}

export const locale = computed<"zh-CN" | "en">(() => {
  if (languageSetting.value === "zh-CN" || languageSetting.value === "en") {
    return languageSetting.value;
  }
  return detectSystemLocale();
});

const dictionaries = {
  "zh-CN": zhCN as Record<string, unknown>,
  en: en as Record<string, unknown>,
};

function lookup(dict: Record<string, unknown>, key: string): string | undefined {
  const parts = key.split(".");
  let cursor: unknown = dict;
  for (const part of parts) {
    if (cursor && typeof cursor === "object" && part in cursor) {
      cursor = (cursor as Record<string, unknown>)[part];
    } else {
      return undefined;
    }
  }
  return typeof cursor === "string" ? cursor : undefined;
}

export function t(key: string, params?: Record<string, string | number>): string {
  const value = lookup(dictionaries[locale.value], key) ?? lookup(dictionaries.en, key) ?? key;
  if (!params) return value;
  return value.replace(/\{(\w+)\}/g, (_, name: string) =>
    name in params ? String(params[name]) : `{${name}}`,
  );
}

export function statusLabel(status: FileStatus): string {
  return t(`status.${status}`);
}

export function warningLabel(code: WarningCode | null | undefined): string {
  return code ? t(`warnings.${code}`) : "";
}
