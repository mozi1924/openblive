import type { TopNoticeTone } from "../types/topNotice";

export type AppLogLevel = "info" | "success" | "warn" | "error";

export type AppLogOptions = {
  notify?: boolean;
};

export type AppLogFn = (
  line: string,
  level?: AppLogLevel,
  options?: AppLogOptions,
) => void;

const LOG_TAG_BY_LEVEL: Record<AppLogLevel, string> = {
  info: "INFO",
  success: "OK",
  warn: "WARN",
  error: "ERROR",
};

const LEVEL_BY_LOG_TAG: Record<string, AppLogLevel> = {
  INFO: "info",
  OK: "success",
  WARN: "warn",
  ERROR: "error",
};

const NOTICE_TONE_BY_LOG_LEVEL: Record<AppLogLevel, TopNoticeTone | null> = {
  info: null,
  success: "success",
  warn: "warning",
  error: "error",
};

const LEADING_LEVEL_TAG_RE = /^\[(INFO|OK|WARN|ERROR)\]\s+/;
const LOG_LINE_WITH_TIMESTAMP_RE = /^\[(\d{2}:\d{2}(?::\d{2})?)\]\s*(.*)$/;
const LOG_LINE_WITH_LEVEL_RE = /^\[(INFO|OK|WARN|ERROR)\]\s*(.*)$/;

export function formatAppLogPayload(
  message: string,
  level: AppLogLevel = "info",
): string {
  const trimmed = message.trim();
  if (!trimmed) {
    return "";
  }
  if (LEADING_LEVEL_TAG_RE.test(trimmed)) {
    return trimmed;
  }
  return `[${LOG_TAG_BY_LEVEL[level]}] ${trimmed}`;
}

export function resolveNoticeToneForLogLevel(
  level: AppLogLevel,
): TopNoticeTone | null {
  return NOTICE_TONE_BY_LOG_LEVEL[level];
}

export type ParsedAppLogLine = {
  timestamp: string;
  level: AppLogLevel;
  message: string;
};

export function parseAppLogLine(rawLine: string): ParsedAppLogLine {
  let rest = rawLine.trim();
  let timestamp = "";

  const tsMatch = rest.match(LOG_LINE_WITH_TIMESTAMP_RE);
  if (tsMatch && !LEVEL_BY_LOG_TAG[tsMatch[1]]) {
    timestamp = tsMatch[1].trim();
    rest = tsMatch[2].trim();
  }

  let level: AppLogLevel = "info";
  const levelMatch = rest.match(LOG_LINE_WITH_LEVEL_RE);
  if (levelMatch) {
    level = LEVEL_BY_LOG_TAG[levelMatch[1]] ?? "info";
    rest = levelMatch[2].trim();
  }

  return {
    timestamp,
    level,
    message: rest,
  };
}
