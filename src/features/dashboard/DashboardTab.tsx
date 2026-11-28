import { useEffect, useRef } from "react";
import type { LocaleSetting } from "../../utils/i18n";
import { t, tf } from "../../utils/i18n";
import { formatDateTime } from "./formatters";
import { useDashboardData } from "./useDashboardData";
import { DashboardEmptyState } from "./components/DashboardEmptyState";
import { HistoricalTrendPanel } from "./components/HistoricalTrendPanel";
import { LastStopSummaryPanel } from "./components/LastStopSummaryPanel";
import { LatestSessionPanel } from "./components/LatestSessionPanel";
import { OverviewRadarPanel } from "./components/OverviewRadarPanel";

type DashboardTabProps = {
  locale: LocaleSetting;
  currentUid: string | null;
  refreshToken?: number;
  onRefreshingChange?: (refreshing: boolean) => void;
};

export function DashboardTab({
  locale,
  currentUid,
  refreshToken = 0,
  onRefreshingChange,
}: DashboardTabProps) {
  const { snapshot, loading, refreshing, error, reload } =
    useDashboardData(currentUid);
  const reloadRef = useRef(reload);
  reloadRef.current = reload;

  useEffect(() => {
    onRefreshingChange?.(refreshing);
  }, [onRefreshingChange, refreshing]);

  useEffect(() => {
    return () => {
      onRefreshingChange?.(false);
    };
  }, [onRefreshingChange]);

  useEffect(() => {
    if (refreshToken > 0) {
      void reloadRef.current();
    }
  }, [refreshToken]);

  const activeSnapshot =
    snapshot && snapshot.current_uid === currentUid ? snapshot : null;

  if (loading && !activeSnapshot) {
    return (
      <DashboardEmptyState
        title={t(locale, "ui.dashboard.refreshing")}
        description={t(locale, "ui.header.desc.dashboard")}
      />
    );
  }

  if (!activeSnapshot && error) {
    return (
      <DashboardEmptyState
        title={t(locale, "ui.dashboard.error.title")}
        description={t(locale, "ui.dashboard.error.desc")}
      />
    );
  }

  if (
    !activeSnapshot ||
    (activeSnapshot.sessions.length === 0 &&
      activeSnapshot.overview.length === 0 &&
      !activeSnapshot.last_stop_live)
  ) {
    return (
      <DashboardEmptyState
        title={t(locale, "ui.dashboard.empty.title")}
        description={t(locale, "ui.dashboard.empty.desc")}
      />
    );
  }

  return (
    <div className="mx-auto max-w-7xl space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <p className="text-sm text-gray-400">
            {tf(locale, "ui.dashboard.updated_at", {
              value: formatDateTime(activeSnapshot.fetched_at, locale),
            })}
          </p>
          {error ? (
            <p className="mt-2 text-sm text-amber-300">
              {t(locale, "ui.dashboard.error.desc")}
            </p>
          ) : null}
        </div>
      </div>

      {activeSnapshot.last_stop_live ? (
        <LastStopSummaryPanel locale={locale} summary={activeSnapshot.last_stop_live} />
      ) : null}

      <div className="grid gap-6 2xl:grid-cols-[minmax(0,1.05fr)_minmax(0,1.25fr)]">
        <OverviewRadarPanel locale={locale} metrics={activeSnapshot.overview} />
        {activeSnapshot.sessions.length > 0 ? (
          <HistoricalTrendPanel locale={locale} sessions={activeSnapshot.sessions} />
        ) : (
          <DashboardEmptyState
            title={t(locale, "ui.dashboard.section.trend")}
            description={t(locale, "ui.dashboard.empty.desc")}
          />
        )}
      </div>

      {activeSnapshot.latest_session ? (
        <LatestSessionPanel locale={locale} session={activeSnapshot.latest_session} />
      ) : (
        <DashboardEmptyState
          title={t(locale, "ui.dashboard.section.latest")}
          description={t(locale, "ui.dashboard.latest.no_detail")}
        />
      )}
    </div>
  );
}
