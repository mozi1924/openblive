export const TOP_NOTICE_DURATION_MS = 3_600;
export const TOP_NOTICE_ENTER_MS = 280;
export const TOP_NOTICE_EXIT_MS = 220;

export type TopNoticeTone = "success" | "warning" | "error";

export const TOP_NOTICE_DURATION_BY_TONE: Record<TopNoticeTone, number> = {
  success: TOP_NOTICE_DURATION_MS,
  warning: 5_000,
  error: 5_500,
};

export type TopNoticeItem = {
  id: number;
  text: string;
  tone: TopNoticeTone;
  durationMs?: number;
  revision?: number;
};
