import { watch, type Ref } from "vue";
import type { Appearance, Language } from "@pare/contracts";
import { languageSetting, locale } from "../i18n";

export function useThemeAndLocale(appearance: Ref<Appearance>, language: Ref<Language>) {
  watch(
    appearance,
    (mode) => {
      const root = document.documentElement;
      if (!mode || mode === "system") root.removeAttribute("data-theme");
      else root.setAttribute("data-theme", mode);
    },
    { immediate: true },
  );

  watch(
    language,
    (mode) => {
      languageSetting.value = mode || "system";
    },
    { immediate: true },
  );

  watch(
    locale,
    (val) => {
      document.documentElement.lang = val;
    },
    { immediate: true },
  );
}
