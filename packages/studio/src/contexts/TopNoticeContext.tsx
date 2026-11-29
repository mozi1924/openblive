import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { TopNoticeStack } from "../components/shared/TopNoticeStack";
import {
  TOP_NOTICE_DURATION_BY_TONE,
  type TopNoticeItem,
  type TopNoticeTone,
} from "../types/topNotice";

type TopNoticeApi = {
  pushTopNotice: (payload: { text: string; tone: TopNoticeTone; durationMs?: number }) => void;
  dismissTopNotice: (id: number) => void;
};

const noopTopNotice: TopNoticeApi = {
  pushTopNotice: () => undefined,
  dismissTopNotice: () => undefined,
};

const TopNoticeContext = createContext<TopNoticeApi>(noopTopNotice);

export function TopNoticeProvider({ children }: { children: ReactNode }) {
  const [topNotices, setTopNotices] = useState<TopNoticeItem[]>([]);
  const topNoticesRef = useRef<TopNoticeItem[]>([]);
  const topNoticeSeqRef = useRef(0);
  const topNoticeTimersRef = useRef<Map<number, number>>(new Map());

  const clearNoticeTimer = useCallback((id: number) => {
    const timerId = topNoticeTimersRef.current.get(id);
    if (timerId !== undefined) {
      window.clearTimeout(timerId);
      topNoticeTimersRef.current.delete(id);
    }
  }, []);

  const dismissTopNotice = useCallback(
    (id: number) => {
      clearNoticeTimer(id);
      const next = topNoticesRef.current.filter((item) => item.id !== id);
      topNoticesRef.current = next;
      setTopNotices(next);
    },
    [clearNoticeTimer],
  );

  const pushTopNotice = useCallback(
    (payload: { text: string; tone: TopNoticeTone; durationMs?: number }) => {
      const text = payload.text.trim();
      if (!text) {
        return;
      }
      const durationMs = payload.durationMs ?? TOP_NOTICE_DURATION_BY_TONE[payload.tone];
      const existing = topNoticesRef.current.find(
        (item) => item.text === text && item.tone === payload.tone,
      );

      if (existing) {
        clearNoticeTimer(existing.id);
        const timer = window.setTimeout(() => {
          dismissTopNotice(existing.id);
        }, durationMs);
        topNoticeTimersRef.current.set(existing.id, timer);
        const next = topNoticesRef.current.map((item) =>
          item.id === existing.id
            ? { ...item, durationMs, revision: (item.revision ?? 0) + 1 }
            : item,
        );
        topNoticesRef.current = next;
        setTopNotices(next);
        return;
      }

      const id = ++topNoticeSeqRef.current;
      const prev = topNoticesRef.current;
      const retained = prev.slice(-2);
      const retainedIds = new Set(retained.map((item) => item.id));
      for (const item of prev) {
        if (!retainedIds.has(item.id)) {
          clearNoticeTimer(item.id);
        }
      }

      const next = [
        ...retained,
        { id, text, tone: payload.tone, durationMs, revision: 0 },
      ];
      topNoticesRef.current = next;
      setTopNotices(next);

      const timer = window.setTimeout(() => {
        dismissTopNotice(id);
      }, durationMs);
      topNoticeTimersRef.current.set(id, timer);
    },
    [clearNoticeTimer, dismissTopNotice],
  );

  useEffect(
    () => () => {
      for (const timerId of topNoticeTimersRef.current.values()) {
        window.clearTimeout(timerId);
      }
      topNoticeTimersRef.current.clear();
    },
    [],
  );

  const api = useMemo(
    () => ({ pushTopNotice, dismissTopNotice }),
    [dismissTopNotice, pushTopNotice],
  );

  return (
    <TopNoticeContext.Provider value={api}>
      <TopNoticeStack notices={topNotices} onDismiss={dismissTopNotice} />
      {children}
    </TopNoticeContext.Provider>
  );
}

export function useTopNotice(): TopNoticeApi {
  return useContext(TopNoticeContext);
}
