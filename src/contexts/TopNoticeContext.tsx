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
  TOP_NOTICE_DURATION_MS,
  type TopNoticeItem,
  type TopNoticeTone,
} from "../types/topNotice";

type TopNoticeApi = {
  pushTopNotice: (payload: { text: string; tone: TopNoticeTone }) => void;
  dismissTopNotice: (id: number) => void;
};

const noopTopNotice: TopNoticeApi = {
  pushTopNotice: () => undefined,
  dismissTopNotice: () => undefined,
};

const TopNoticeContext = createContext<TopNoticeApi>(noopTopNotice);

export function TopNoticeProvider({ children }: { children: ReactNode }) {
  const [topNotices, setTopNotices] = useState<TopNoticeItem[]>([]);
  const topNoticeSeqRef = useRef(0);
  const topNoticeTimersRef = useRef<Map<number, number>>(new Map());

  const dismissTopNotice = useCallback((id: number) => {
    const timerId = topNoticeTimersRef.current.get(id);
    if (timerId) {
      window.clearTimeout(timerId);
      topNoticeTimersRef.current.delete(id);
    }
    setTopNotices((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const pushTopNotice = useCallback(
    (payload: { text: string; tone: TopNoticeTone }) => {
      const text = payload.text.trim();
      if (!text) {
        return;
      }
      const id = ++topNoticeSeqRef.current;
      setTopNotices((prev) => [...prev.slice(-2), { id, text, tone: payload.tone }]);
      const timer = window.setTimeout(() => {
        dismissTopNotice(id);
      }, TOP_NOTICE_DURATION_MS);
      topNoticeTimersRef.current.set(id, timer);
    },
    [dismissTopNotice],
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
