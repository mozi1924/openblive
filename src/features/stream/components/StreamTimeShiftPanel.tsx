import { useEffect, useState } from "react";
import { Timer } from "lucide-react";
import { studioApi } from "../../../services/studioApi";
import type { LocaleSetting } from "../../../utils/i18n";
import { resolveBackendMessage, t, tf } from "../../../utils/i18n";

type StreamTimeShiftPanelProps = {
  locale: LocaleSetting;
  uid: number;
  roomId?: string;
};

export function StreamTimeShiftPanel({ locale, uid, roomId }: StreamTimeShiftPanelProps) {
  const [timeShift, setTimeShift] = useState(0);
  const [minTimeShift, setMinTimeShift] = useState(0);
  const [maxTimeShift, setMaxTimeShift] = useState(300);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [statusMessage, setStatusMessage] = useState<{ tone: "ok" | "err"; text: string } | null>(
    null,
  );

  const canQuery = uid > 0 && Boolean(roomId && roomId.trim().length > 0);

  useEffect(() => {
    if (!canQuery) {
      return;
    }
    let cancelled = false;
    setLoading(true);
    setStatusMessage(null);
    void studioApi
      .getStreamTimeShift()
      .then((res) => {
        if (cancelled) {
          return;
        }
        if (res.code === 0 && res.data) {
          setTimeShift(res.data.time_shift);
          setMinTimeShift(res.data.min_time_shift);
          setMaxTimeShift(Math.max(res.data.min_time_shift, res.data.max_time_shift));
        }
      })
      .catch((error) => {
        if (!cancelled) {
          setStatusMessage({
            tone: "err",
            text: tf(locale, "ui.stream.time_shift.load_failed", {
              msg: resolveBackendMessage(String(error), locale),
            }),
          });
        }
      })
      .finally(() => {
        if (!cancelled) {
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [canQuery, locale, roomId, uid]);

  const handleSave = async () => {
    if (!canQuery || saving) {
      return;
    }
    const clamped = Math.min(maxTimeShift, Math.max(minTimeShift, Math.round(timeShift)));
    setSaving(true);
    setStatusMessage(null);
    try {
      const res = await studioApi.setStreamTimeShift(clamped);
      if (res.code !== 0) {
        throw new Error(res.msg || "failed");
      }
      setTimeShift(clamped);
      setStatusMessage({
        tone: "ok",
        text: tf(locale, "ui.stream.time_shift.saved", { value: String(clamped) }),
      });
    } catch (error) {
      setStatusMessage({
        tone: "err",
        text: tf(locale, "ui.stream.time_shift.save_failed", {
          msg: resolveBackendMessage(String(error), locale),
        }),
      });
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-1.5">
          <Timer className="h-3.5 w-3.5 text-bili-blue" />
          <label className="text-[10px] font-extrabold tracking-wider text-gray-500 uppercase">
            {t(locale, "ui.stream.time_shift.label")}
          </label>
        </div>
        <span className="text-[10px] font-mono font-bold text-gray-300">
          {tf(locale, "ui.stream.time_shift.unit", { value: String(timeShift) })}
        </span>
      </div>

      <p className="text-[11px] text-gray-500">{t(locale, "ui.stream.time_shift.desc")}</p>

      <div className="flex flex-wrap items-center gap-3">
        <input
          type="range"
          min={minTimeShift}
          max={maxTimeShift}
          step={1}
          disabled={!canQuery || loading}
          value={timeShift}
          onChange={(event) => setTimeShift(Number(event.target.value))}
          className="h-1.5 flex-1 cursor-pointer accent-bili-blue disabled:cursor-not-allowed disabled:opacity-40"
        />
        <input
          type="number"
          min={minTimeShift}
          max={maxTimeShift}
          disabled={!canQuery || loading}
          value={timeShift}
          onChange={(event) => setTimeShift(Number(event.target.value || 0))}
          className="h-9 w-20 rounded-lg border border-white/8 bg-[#0b111c] px-2.5 text-center text-xs font-mono text-white outline-none focus:border-bili-blue/40 disabled:opacity-40"
        />
        <button
          type="button"
          disabled={!canQuery || loading || saving}
          onClick={() => void handleSave()}
          className="flex h-9 items-center justify-center rounded-lg border border-bili-blue/20 bg-bili-blue/10 px-4 text-xs font-bold text-bili-blue transition-all hover:bg-bili-blue hover:text-white active:scale-95 disabled:cursor-not-allowed disabled:opacity-40"
        >
          {t(locale, "ui.stream.time_shift.save")}
        </button>
      </div>

      <div className="flex items-center justify-between text-[10px] text-gray-500">
        <span>
          {tf(locale, "ui.stream.time_shift.range", {
            min: String(minTimeShift),
            max: String(maxTimeShift),
          })}
        </span>
        {statusMessage && (
          <span className={statusMessage.tone === "ok" ? "text-emerald-400" : "text-rose-400"}>
            {statusMessage.text}
          </span>
        )}
      </div>
    </div>
  );
}
