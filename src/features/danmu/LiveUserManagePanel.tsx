import { useEffect } from "react";
import { Ban, RefreshCw, Shield, ShieldX, UserX, X } from "lucide-react";
import { useAppShell } from "../../contexts/AppShellContext";
import { useI18n } from "../../contexts/I18nContext";
import { useDanmuModeration } from "./DanmuModerationContext";
import { LiveUserAvatar } from "./LiveUserAvatar";

type UserManageTab = "silent" | "blacklist" | "room_admin";

type NormalizedRow = {
  key: string;
  uid: number;
  name: string;
  face: string;
  timeText: string;
  onRemove: () => Promise<void>;
};

const TAB_CONFIGS: Array<{
  id: UserManageTab;
  labelKey: string;
  countKey: string;
  activeClass: string;
  icon: typeof Ban;
}> = [
  {
    id: "silent",
    labelKey: "ui.danmu.user_manage.tab.silent",
    countKey: "ui.danmu.user_manage.silent_count",
    activeClass: "border-rose-300/28 bg-rose-500/18 text-rose-100",
    icon: Ban,
  },
  {
    id: "blacklist",
    labelKey: "ui.danmu.user_manage.tab.blacklist",
    countKey: "ui.danmu.user_manage.black_count",
    activeClass: "border-amber-300/28 bg-amber-500/16 text-amber-100",
    icon: UserX,
  },
  {
    id: "room_admin",
    labelKey: "ui.danmu.user_manage.tab.room_admin",
    countKey: "ui.danmu.user_manage.room_admin_count",
    activeClass: "border-cyan-300/28 bg-cyan-500/16 text-cyan-100",
    icon: Shield,
  },
];

const resolveDisplayRank = (page: number, pageSize: number, index: number) => {
  const safePage = Number.isFinite(page) ? Math.max(Math.floor(page), 1) : 1;
  const safePageSize = Number.isFinite(pageSize) ? Math.max(Math.floor(pageSize), 1) : 1;
  return (safePage - 1) * safePageSize + index + 1;
};

export function LiveUserManagePanel() {
  const { locale, t, tf } = useI18n();
  const { activeTab: appTab } = useAppShell();
  const {
    showUserManagePanel,
    closeUserManagePanel: onClose,
    state: {
      userManageActiveTab: activeTab,
      liveSilentUserList,
      liveSilentUserListLoading: silentListLoading,
      liveBlackUserList,
      liveBlackUserListLoading: blackListLoading,
      liveRoomAdminList,
      liveRoomAdminListLoading: roomAdminListLoading,
    },
    actions: {
      changeUserManageTab: onChangeTab,
      refreshSilentUserList: onRefreshSilentList,
      changeSilentUserPage: onChangeSilentPage,
      requestRemoveSilentUser: onRequestRemoveSilentUser,
      refreshBlackUserList: onRefreshBlackList,
      changeBlackUserPage: onChangeBlackPage,
      requestRemoveBlackUser: onRequestRemoveBlackUser,
      refreshRoomAdminList: onRefreshRoomAdminList,
      changeRoomAdminPage: onChangeRoomAdminPage,
      requestRemoveRoomAdmin: onRequestRemoveRoomAdmin,
    },
  } = useDanmuModeration();

  const visible = appTab === "danmu" && showUserManagePanel;

  useEffect(() => {
    if (!visible) {
      return;
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose, visible]);

  if (!visible) {
    return null;
  }

  const silentList = liveSilentUserList?.items || [];
  const silentTotal = liveSilentUserList?.total || 0;
  const silentPage = liveSilentUserList?.page || 1;
  const silentPageSize = liveSilentUserList?.page_size || 20;
  const silentTotalPage = liveSilentUserList?.total_page || 1;

  const blackList = liveBlackUserList?.items || [];
  const blackTotal = liveBlackUserList?.total || 0;
  const blackPage = liveBlackUserList?.page || 1;
  const blackPageSize = liveBlackUserList?.page_size || 50;
  const blackTotalPage = liveBlackUserList?.total_page || 1;

  const roomAdminList = liveRoomAdminList?.items || [];
  const roomAdminTotal = liveRoomAdminList?.total || 0;
  const roomAdminPage = liveRoomAdminList?.page || 1;
  const roomAdminPageSize = liveRoomAdminList?.page_size || 20;
  const roomAdminTotalPage = liveRoomAdminList?.total_page || 1;

  const anonymousLabel = t("ui.danmu.sender.anonymous");
  const formatBlackMtime = (value: number) => {
    if (!Number.isFinite(value) || value <= 0) {
      return "-";
    }
    return new Date(value * 1000).toLocaleString(locale === "en-US" ? "en-US" : "zh-CN", {
      hour12: false,
    });
  };

  const activeConfig = TAB_CONFIGS.find((tab) => tab.id === activeTab) ?? TAB_CONFIGS[0];

  const view = (() => {
    if (activeTab === "silent") {
      return {
        loading: silentListLoading,
        total: silentTotal,
        page: silentPage,
        pageSize: silentPageSize,
        totalPage: silentTotalPage,
        onRefresh: onRefreshSilentList,
        onChangePage: onChangeSilentPage,
        rankKey: "ui.danmu.user_manage.silent.rank",
        timeKey: "ui.danmu.user_manage.silent.time",
        actionKey: "ui.danmu.user_manage.silent.action",
        loadingKey: "ui.danmu.user_manage.silent.loading",
        emptyKey: "ui.danmu.user_manage.silent.empty",
        removeKey: "ui.danmu.user_manage.silent.unmute",
        rows: silentList.map<NormalizedRow>((item, index) => ({
          key: `${item.id}-${item.tuid}-${index}`,
          uid: item.tuid,
          name: item.tname.trim() || anonymousLabel,
          face: item.face,
          timeText: item.ctime || "-",
          onRemove: () => onRequestRemoveSilentUser(item),
        })),
      };
    }
    if (activeTab === "blacklist") {
      return {
        loading: blackListLoading,
        total: blackTotal,
        page: blackPage,
        pageSize: blackPageSize,
        totalPage: blackTotalPage,
        onRefresh: onRefreshBlackList,
        onChangePage: onChangeBlackPage,
        rankKey: "ui.danmu.user_manage.black.rank",
        timeKey: "ui.danmu.user_manage.black.time",
        actionKey: "ui.danmu.user_manage.black.action",
        loadingKey: "ui.danmu.user_manage.black.loading",
        emptyKey: "ui.danmu.user_manage.black.empty",
        removeKey: "ui.danmu.user_manage.black.unblock",
        rows: blackList.map<NormalizedRow>((item, index) => ({
          key: `${item.mid}-${index}`,
          uid: item.mid,
          name: item.uname.trim() || anonymousLabel,
          face: item.face,
          timeText: formatBlackMtime(item.mtime),
          onRemove: () => onRequestRemoveBlackUser(item),
        })),
      };
    }
    return {
      loading: roomAdminListLoading,
      total: roomAdminTotal,
      page: roomAdminPage,
      pageSize: roomAdminPageSize,
      totalPage: roomAdminTotalPage,
      onRefresh: onRefreshRoomAdminList,
      onChangePage: onChangeRoomAdminPage,
      rankKey: "ui.danmu.user_manage.room_admin.rank",
      timeKey: "ui.danmu.user_manage.room_admin.time",
      actionKey: "ui.danmu.user_manage.room_admin.action",
      loadingKey: "ui.danmu.user_manage.room_admin.loading",
      emptyKey: "ui.danmu.user_manage.room_admin.empty",
      removeKey: "ui.danmu.user_manage.room_admin.remove",
      rows: roomAdminList.map<NormalizedRow>((item, index) => ({
        key: `${item.uid}-${index}`,
        uid: item.uid,
        name: item.uname.trim() || anonymousLabel,
        face: item.face,
        timeText: item.ctime || "-",
        onRemove: () => onRequestRemoveRoomAdmin(item),
      })),
    };
  })();

  return (
    <div
      className="absolute inset-0 z-40 flex items-start justify-center bg-black/55 px-6 py-16 backdrop-blur-[2px]"
      onClick={onClose}
    >
      <div
        className="w-full max-w-5xl overflow-hidden rounded-3xl border border-white/10 bg-[#0b1018] shadow-[0_24px_80px_rgba(0,0,0,0.5)]"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="flex items-center justify-between border-b border-white/8 px-5 py-4">
          <div>
            <p className="text-sm font-semibold text-white">{t("ui.danmu.user_manage.panel_title")}</p>
            <p className="mt-1 text-[10px] text-gray-500">{t("ui.danmu.user_manage.panel_desc")}</p>
          </div>
          <div className="flex items-center gap-2">
            <span className="rounded-full border border-rose-400/20 bg-rose-500/10 px-2 py-1 text-[10px] font-mono text-rose-200">
              {tf(activeConfig.countKey, { count: view.total })}
            </span>
            <button
              type="button"
              onClick={() => void view.onRefresh()}
              disabled={view.loading}
              className="flex items-center gap-1 rounded-xl border border-white/8 bg-white/5 px-2.5 py-1.5 text-[10px] font-semibold text-gray-300 transition-all hover:border-white/15 hover:bg-white/8 hover:text-white disabled:cursor-not-allowed disabled:opacity-60"
            >
              <RefreshCw className={`h-3 w-3 ${view.loading ? "animate-spin" : ""}`} />
              {t("ui.danmu.user_manage.refresh")}
            </button>
            <button
              type="button"
              onClick={onClose}
              className="rounded-xl border border-white/8 bg-white/5 p-1.5 text-gray-300 transition-all hover:border-white/15 hover:bg-white/8 hover:text-white"
              title={t("ui.log.close")}
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <div className="flex items-center gap-2 border-b border-white/8 px-5 py-3">
          {TAB_CONFIGS.map((tab) => {
            const Icon = tab.icon;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => onChangeTab(tab.id)}
                className={`inline-flex items-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-semibold transition-all ${
                  activeTab === tab.id
                    ? tab.activeClass
                    : "border-white/8 bg-white/5 text-gray-300 hover:border-white/15 hover:bg-white/8 hover:text-white"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                <span>{t(tab.labelKey)}</span>
              </button>
            );
          })}
        </div>

        <div className="max-h-[60vh] overflow-y-auto p-5 app-scrollbar">
          <div className="grid grid-cols-[4.5rem_3.75rem_minmax(0,1.1fr)_minmax(0,0.8fr)_7.5rem] items-center gap-2 rounded-xl border border-white/6 bg-white/[0.03] px-3 py-2 text-[10px] font-semibold uppercase tracking-[0.08em] text-gray-500">
            <span>{t(view.rankKey)}</span>
            <span>{t("ui.danmu.online_rank.avatar")}</span>
            <span>{t("ui.danmu.online_rank.username")}</span>
            <span>{t(view.timeKey)}</span>
            <span>{t(view.actionKey)}</span>
          </div>

          {view.loading ? (
            <div className="mt-3 flex items-center justify-center rounded-2xl border border-dashed border-white/8 bg-white/[0.02] px-4 py-12 text-xs text-gray-400">
              {t(view.loadingKey)}
            </div>
          ) : view.rows.length === 0 ? (
            <div className="mt-3 flex items-center justify-center rounded-2xl border border-dashed border-white/8 bg-white/[0.02] px-4 py-12 text-xs text-gray-400">
              {t(view.emptyKey)}
            </div>
          ) : (
            <div className="mt-3 space-y-2">
              {view.rows.map((row, index) => (
                <div
                  key={row.key}
                  className="grid grid-cols-[4.5rem_3.75rem_minmax(0,1.1fr)_minmax(0,0.8fr)_7.5rem] items-center gap-2 rounded-xl border border-white/6 bg-[#070b11]/70 px-3 py-2"
                >
                  <span className="text-sm font-semibold text-white">
                    #{resolveDisplayRank(view.page, view.pageSize, index)}
                  </span>
                  <LiveUserAvatar face={row.face} name={row.name} />
                  <div className="min-w-0">
                    <p className="truncate text-sm text-gray-100">{row.name}</p>
                    <p className="truncate text-[10px] text-gray-500">UID: {row.uid}</p>
                  </div>
                  <p className="truncate text-xs text-gray-300">{row.timeText}</p>
                  <div className="flex items-center justify-end">
                    <button
                      type="button"
                      onClick={() => void row.onRemove()}
                      className="inline-flex items-center gap-1 rounded-lg border border-emerald-300/25 bg-emerald-500/10 px-2 py-1 text-[11px] font-semibold text-emerald-200 transition-all hover:bg-emerald-500/18"
                    >
                      <ShieldX className="h-3.5 w-3.5" />
                      <span>{t(view.removeKey)}</span>
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}

          {view.totalPage > 1 && (
            <div className="mt-4 flex items-center justify-end gap-2 text-xs text-gray-300">
              <button
                type="button"
                disabled={view.page <= 1 || view.loading}
                onClick={() => view.onChangePage(view.page - 1)}
                className="rounded-lg border border-white/10 bg-white/5 px-2.5 py-1 transition-all hover:border-white/20 hover:bg-white/10 disabled:cursor-not-allowed disabled:opacity-50"
              >
                {t("ui.danmu.user_manage.page.prev")}
              </button>
              <span className="rounded-lg border border-white/8 bg-white/5 px-2.5 py-1 font-mono text-[11px] text-gray-200">
                {view.page} / {view.totalPage}
              </span>
              <button
                type="button"
                disabled={view.page >= view.totalPage || view.loading}
                onClick={() => view.onChangePage(view.page + 1)}
                className="rounded-lg border border-white/10 bg-white/5 px-2.5 py-1 transition-all hover:border-white/20 hover:bg-white/10 disabled:cursor-not-allowed disabled:opacity-50"
              >
                {t("ui.danmu.user_manage.page.next")}
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
