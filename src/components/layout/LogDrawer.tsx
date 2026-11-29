import { Terminal } from "lucide-react";
import { useI18n } from "../../contexts/I18nContext";
import { useStudio } from "../../contexts/StudioContext";
import { parseAppLogLine, type AppLogLevel } from "../../utils/appLog";

const LEVEL_BADGE_MAP: Record<
  AppLogLevel,
  { label: string; badgeClass: string; textClass: string }
> = {
  info: {
    label: "INFO",
    badgeClass: "border-slate-500/30 bg-slate-500/10 text-slate-300",
    textClass: "text-[#b8c9e3]",
  },
  success: {
    label: "OK",
    badgeClass: "border-emerald-400/30 bg-emerald-500/15 text-emerald-300",
    textClass: "text-emerald-200/95",
  },
  warn: {
    label: "WARN",
    badgeClass: "border-amber-400/35 bg-amber-500/15 text-amber-300",
    textClass: "text-amber-200/95",
  },
  error: {
    label: "ERROR",
    badgeClass: "border-rose-400/35 bg-rose-500/15 text-rose-300",
    textClass: "text-rose-200/95",
  },
};

export function LogDrawer() {
  const { t } = useI18n();
  const {
    state: { showLogs, logs },
    actions: { clearLogs: onClearLogs, closeLogs: onClose },
  } = useStudio();
  if (!showLogs) {
    return null;
  }
  return (
    <div className="absolute inset-x-0 bottom-0 z-20 flex h-72 flex-col border-t border-[#1a2336] bg-[#090c13]/98 shadow-2xl">
      <div className="flex shrink-0 items-center justify-between border-b border-[#1b253b] bg-[#0c0f1a] px-6 py-3">
        <div className="flex items-center space-x-2 text-xs font-bold text-gray-400">
          <Terminal className="h-4 w-4 text-bili-blue" />
          <span>APP RUNTIME EVENT LOG</span>
        </div>
        <div className="no-drag flex space-x-4 text-xs">
          <button
            onClick={onClearLogs}
            className="text-gray-500 transition-colors hover:text-white"
          >
            {t("ui.log.clear")}
          </button>
          <button
            onClick={onClose}
            className="font-bold text-gray-500 transition-colors hover:text-rose-400"
          >
            {t("ui.log.close")}
          </button>
        </div>
      </div>

      <div className="selectable-text flex-1 space-y-1.5 overflow-y-auto bg-[#05070a]/90 p-6 font-mono text-xs text-[#b8c9e3] app-scrollbar">
        {logs.length === 0 ? (
          <p className="py-10 text-center text-gray-600">{t("ui.log.empty")}</p>
        ) : (
          logs.map((line, index) => {
            const parsed = parseAppLogLine(line);
            const style = LEVEL_BADGE_MAP[parsed.level];
            return (
              <div
                key={`${line}-${index}`}
                className="flex items-start gap-2 rounded px-2 py-0.5 leading-relaxed transition-colors hover:bg-white/5"
              >
                {parsed.timestamp ? (
                  <span className="shrink-0 text-gray-500">[{parsed.timestamp}]</span>
                ) : null}
                <span
                  className={`mt-0.5 shrink-0 rounded border px-1 py-0 text-[10px] font-bold leading-4 ${style.badgeClass}`}
                >
                  {style.label}
                </span>
                <span className={`min-w-0 flex-1 break-words ${style.textClass}`}>
                  {parsed.message}
                </span>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
