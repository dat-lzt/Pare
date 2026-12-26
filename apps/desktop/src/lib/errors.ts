import { isPareError, type PareError } from "@pare/contracts";
import { t } from "../i18n";

export function formatPareError(error: unknown): string {
  if (isPareError(error)) {
    return t(`errors.${error.code}`, {
      engine: error.engine ?? "",
      detail: error.detail ?? "",
    });
  }
  if (error instanceof Error) {
    return error.message;
  }
  return String(error);
}

export function normalizeThrownError(error: unknown): PareError | string {
  if (isPareError(error)) return error;
  return formatPareError(error);
}
