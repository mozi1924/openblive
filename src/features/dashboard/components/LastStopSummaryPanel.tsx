import type { StopLiveSummaryRecord } from "../../../types/studio";
import type { LocaleSetting } from "../../../utils/i18n";
import { resolveBackendMessage, t, tf } from "../../../utils/i18n";
import {
  formatCurrency,
  formatDateTime,
  formatDuration,
  formatNumber,
} from "../formatters";
import { DashboardKpiCard } from "./DashboardKpiCard";

type LastStopSummaryPanelProps = {
  locale: LocaleSetting;
  summary: StopLiveSummaryRecord;
};

export function LastStopSummaryPanel({ locale, summary }: LastStopSummaryPanelProps) {
  const reasonBadge = (() => {
    switch (summary.end_reason) {
      case "cut_off":
        return {
          label: t(locale, "ui.dashboard.last_stop.reason.cut_off"),
          cls: "border-rose-500/35 bg-rose-500/15 text-rose-300",
        };
      case "remote_stop":
        return {
          label: t(locale, "ui.dashboard.last_stop.reason.remote_stop"),
          cls: "border-amber-500/35 bg-amber-500/15 text-amber-300",
        };
      case "manual":
        return {
          label: t(locale, "ui.dashboard.last_stop.reason.manual"),
          cls: "border-emerald-500/35 bg-emerald-500/15 text-emerald-300",
        };
      default:
        return {
          label: t(locale, "ui.dashboard.last_stop.reason.unknown"),
          cls: "border-white/15 bg-white/5 text-gray-300",
        };
    }
  })();

  const stats = summary.stats;
  const fallbackDuration =
    summary.start_time > 0 && summary.end_time > summary.start_time
      ? summary.end_time - summary.start_time
      : 0;
  const displayDuration = stats?.live_time && stats.live_time > 0 ? stats.live_time : fallbackDuration;

  return (
    <section className="flat-panel rounded-3xl p-5">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="min-w-0 space-y-2">
          <div className="flex flex-wrap items-center gap-2.5">
            <p className="text-[11px] font-semibold tracking-[0.24em] text-gray-500 uppercase">
              {t(locale, "ui.dashboard.section.last_stop")}
            </p>
            <span className={`rounded-full border px-2.5 py-0.5 text-xs font-semibold ${reasonBadge.cls}`}>
              {reasonBadge.label}
            </span>
          </div>
          <h3 className="truncate text-xl font-semibold tracking-tight text-white">
            {summary.title || summary.live_key || "-"}
          </h3>
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-gray-400">
            {summary.end_time > 0 && (
              <span>
                {tf(locale, "ui.dashboard.last_stop.ended_at", {
                  time: formatDateTime(summary.end_time, locale),
                })}
              </span>
            )}
            {summary.start_time > 0 && (
              <span>
                {tf(locale, "ui.dashboard.last_stop.started_at", {
                  time: formatDateTime(summary.start_time, locale),
                })}
              </span>
            )}
            {displayDuration > 0 && <span>{formatDuration(displayDuration, locale)}</span>}
          </div>
          {summary.cut_off_reason && (
            <p className="rounded-xl border border-rose-500/25 bg-rose-500/10 px-3 py-2 text-xs text-rose-200">
              {tf(locale, "ui.dashboard.last_stop.cut_off_detail", {
                reason: resolveBackendMessage(summary.cut_off_reason, locale),
              })}
            </p>
          )}
        </div>

        {summary.live_key && (
          <div className="rounded-2xl border border-white/8 bg-white/[0.03] px-4 py-3 text-right">
            <p className="text-[11px] tracking-[0.24em] text-gray-500 uppercase">live_key</p>
            <p className="mt-1 font-mono text-xs text-gray-300">{summary.live_key}</p>
          </div>
        )}
      </div>

      {stats ? (
        <div className="mt-5 grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
          <DashboardKpiCard
            label={t(locale, "ui.dashboard.kpi.revenue")}
            value={formatCurrency(stats.revenue ?? 0, locale)}
            accentClass="text-bili-blue"
          />
          <DashboardKpiCard
            label={t(locale, "ui.dashboard.kpi.watched")}
            value={formatNumber(stats.watched_count ?? 0, locale)}
            accentClass="text-emerald-300"
          />
          <DashboardKpiCard
            label={t(locale, "ui.dashboard.kpi.danmu")}
            value={formatNumber(stats.danmu_num ?? 0, locale)}
            accentClass="text-rose-300"
          />
          <DashboardKpiCard
            label={t(locale, "ui.dashboard.kpi.fans")}
            value={formatNumber(stats.add_fans ?? 0, locale)}
            accentClass="text-amber-300"
          />
          <DashboardKpiCard
            label={t(locale, "ui.dashboard.kpi.duration")}
            value={formatDuration(displayDuration, locale)}
            accentClass="text-violet-300"
          />
          <DashboardKpiCard
            label={t(locale, "ui.dashboard.kpi.max_online")}
            value={formatNumber(stats.max_online ?? 0, locale)}
            accentClass="text-cyan-300"
          />
          <DashboardKpiCard
            label={t(locale, "ui.dashboard.kpi.new_fans_club")}
            value={formatNumber(stats.new_fans_club ?? 0, locale)}
            accentClass="text-pink-300"
          />
        </div>
      ) : (
        <p className="mt-4 text-xs text-gray-400">
          {t(locale, "ui.dashboard.last_stop.stats_pending")}
        </p>
      )}
    </section>
  );
}
