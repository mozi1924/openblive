import { useEffect, useRef, useState } from "react";
import { useAppShell } from "../../../contexts/AppShellContext";
import { useI18n } from "../../../contexts/I18nContext";
import { useTopNotice } from "../../../contexts/TopNoticeContext";
import { studioApi } from "../../../services/studioApi";

type LiveReservePanelProps = {
  currentUid?: string | null;
};

export function LiveReservePanel({ currentUid }: LiveReservePanelProps) {
  const { t, tf, resolveBackendMessage } = useI18n();
  const { pushTopNotice } = useTopNotice();
  const { appendLog } = useAppShell();

  const [liveReserveTitle, setLiveReserveTitle] = useState("");
  const [liveReserveStartAt, setLiveReserveStartAt] = useState("");
  const [liveReserveCreateDynamic, setLiveReserveCreateDynamic] = useState(true);
  const activeUidRef = useRef(currentUid);
  activeUidRef.current = currentUid;

  useEffect(() => {
    if (!currentUid) {
      setLiveReserveTitle("");
      setLiveReserveStartAt("");
      setLiveReserveCreateDynamic(true);
    }
  }, [currentUid]);

  const handleSubmitLiveReserve = async (event: React.FormEvent) => {
    event.preventDefault();
    const requestUid = activeUidRef.current;
    if (!requestUid) {
      return;
    }
    const title = liveReserveTitle.trim();
    if (!title) {
      const message = t("ui.ctrl.live_reserve_missing_title");
      appendLog(message);
      pushTopNotice({ text: message, tone: "error" });
      return;
    }
    if (!liveReserveStartAt.trim()) {
      const message = t("ui.ctrl.live_reserve_missing_time");
      appendLog(message);
      pushTopNotice({ text: message, tone: "error" });
      return;
    }
    const startAt = new Date(liveReserveStartAt);
    const startSeconds = Math.floor(startAt.getTime() / 1000);
    if (!Number.isFinite(startSeconds) || startSeconds <= Math.floor(Date.now() / 1000)) {
      const message = t("ui.ctrl.live_reserve_invalid_time");
      appendLog(message);
      pushTopNotice({ text: message, tone: "error" });
      return;
    }

    try {
      const res = await studioApi.createLiveReserve(title, startSeconds, liveReserveCreateDynamic);
      if (requestUid !== activeUidRef.current) {
        return;
      }
      if (res.code !== 0 || !res.data) {
        throw new Error(res.msg || t("ui.ctrl.live_reserve_create_failed_default"));
      }
      const message = tf("ui.ctrl.live_reserve_created", {
        title,
        time: new Date(startSeconds * 1000).toLocaleString(),
      });
      appendLog(message);
      pushTopNotice({ text: message, tone: "success" });
    } catch (error) {
      if (requestUid !== activeUidRef.current) {
        return;
      }
      const message = resolveBackendMessage(String(error));
      const line = tf("ui.ctrl.live_reserve_create_failed", { msg: message });
      appendLog(line);
      pushTopNotice({ text: line, tone: "error" });
    }
  };

  return (
    <form onSubmit={(event) => void handleSubmitLiveReserve(event)} className="space-y-3">
      <label className="text-[10px] font-extrabold tracking-wider text-gray-500 uppercase">
        {t("ui.stream.reserve.label")}
      </label>
      <div className="space-y-2">
        <input
          type="text"
          value={liveReserveTitle}
          onChange={(event) => setLiveReserveTitle(event.target.value)}
          placeholder={t("ui.stream.reserve.title_placeholder")}
          className="w-full rounded-lg border border-white/8 bg-white/1.5 px-3.5 py-2 text-xs text-white transition-all focus:border-bili-blue/40 focus:bg-white/3 focus:outline-none hover:border-white/12"
        />
        <div className="grid gap-2 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-center">
          <input
            type="datetime-local"
            value={liveReserveStartAt}
            onChange={(event) => setLiveReserveStartAt(event.target.value)}
            className="h-9 w-full rounded-lg border border-white/8 bg-white/1.5 px-3 text-xs text-white transition-all focus:border-bili-blue/40 focus:bg-white/3 focus:outline-none hover:border-white/12"
          />
          <label className="inline-flex items-center gap-2 rounded-lg border border-white/8 bg-white/3 px-3 py-2 text-xs text-gray-200">
            <input
              type="checkbox"
              checked={liveReserveCreateDynamic}
              onChange={(event) => setLiveReserveCreateDynamic(event.target.checked)}
              className="h-3.5 w-3.5 rounded border-white/20 bg-transparent accent-bili-blue"
            />
            <span>{t("ui.stream.reserve.dynamic")}</span>
          </label>
        </div>
      </div>
      <div className="flex items-center justify-between gap-2">
        <p className="text-[10px] text-gray-500">{t("ui.stream.reserve.hint")}</p>
        <button
          type="submit"
          className="flex h-9 items-center justify-center rounded-lg border border-bili-blue/20 bg-bili-blue/10 px-4 text-xs font-bold text-bili-blue transition-all hover:bg-bili-blue hover:text-white active:scale-95"
        >
          {t("ui.stream.reserve.publish")}
        </button>
      </div>
    </form>
  );
}
