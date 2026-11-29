import { useCallback, useMemo, useState } from "react";
import { studioApi } from "../../services/studioApi";
import type {
  Resp,
  DanmuMsg,
  LiveBlackUserItem,
  LiveBlackUserListData,
  LiveRoomAdminItem,
  LiveRoomAdminListData,
  LiveSilentUserItem,
  LiveSilentUserListData,
} from "../../types/studio";
import { resolveBackendMessage, t, tf, type LocaleSetting } from "../../utils/i18n";

type ConfirmModalTone = "primary" | "danger";
type ConfirmModalSelectOption = {
  value: string;
  label: string;
};

type ConfirmRequestPayload = {
  title: string;
  description: string;
  confirmText: string;
  tone: ConfirmModalTone;
  selectLabel?: string;
  selectOptions?: ConfirmModalSelectOption[];
  selectValue?: string;
};

type UserManageNoticeTone = "success" | "error";

type UseLiveUserManageControllerParams = {
  localeSetting: LocaleSetting;
  append: (line: string) => void;
  currentUserUid?: string;
  showUserManagePanel: boolean;
  requestConfirm: (payload: ConfirmRequestPayload) => Promise<boolean>;
  getConfirmSelectValue: () => string;
  notifyActionResult?: (payload: { text: string; tone: UserManageNoticeTone }) => void;
};

type RefreshListOptions = {
  silent?: boolean;
  page?: number;
  pageSize?: number;
};

/**
 * Shared paginated list loader for moderation tables (silent / blacklist / room admin).
 */
function usePagedUserList<TData extends { page: number; page_size: number }>(params: {
  fetcher: (page: number, pageSize: number) => Promise<Resp<TData>>;
  defaultPageSize: number;
  loadFailedKey: string;
  includeCode?: boolean;
  localeSetting: LocaleSetting;
  append: (line: string) => void;
}) {
  const { fetcher, defaultPageSize, loadFailedKey, includeCode, localeSetting, append } = params;
  const [loading, setLoading] = useState(false);
  const [data, setData] = useState<TData | null>(null);

  const refresh = useCallback(
    async (options?: RefreshListOptions) => {
      const page = Math.max(options?.page ?? data?.page ?? 1, 1);
      const pageSize = Math.max(options?.pageSize ?? data?.page_size ?? defaultPageSize, 1);
      setLoading(true);
      try {
        const res = await fetcher(page, pageSize);
        if (res.code === 0 && res.data) {
          setData(res.data);
          return;
        }
        if (!options?.silent) {
          const msg = resolveBackendMessage(res.msg, localeSetting);
          append(
            tf(localeSetting, loadFailedKey, {
              msg: includeCode ? `${msg} (code: ${res.code})` : msg,
            }),
          );
        }
      } catch (error) {
        if (!options?.silent) {
          append(
            tf(localeSetting, loadFailedKey, {
              msg: resolveBackendMessage(String(error), localeSetting),
            }),
          );
        }
      } finally {
        setLoading(false);
      }
    },
    [append, data?.page, data?.page_size, defaultPageSize, fetcher, includeCode, loadFailedKey, localeSetting],
  );

  const changePage = useCallback(
    (page: number) => {
      void refresh({ page, silent: true });
    },
    [refresh],
  );

  return { loading, data, refresh, changePage };
}

export function useLiveUserManageController({
  localeSetting,
  append,
  currentUserUid,
  showUserManagePanel,
  requestConfirm,
  getConfirmSelectValue,
  notifyActionResult,
}: UseLiveUserManageControllerParams) {
  const [userManageActiveTab, setUserManageActiveTab] = useState<
    "silent" | "blacklist" | "room_admin"
  >("silent");

  const silentListState = usePagedUserList<LiveSilentUserListData>({
    fetcher: (page) => studioApi.getSilentUserList(page),
    defaultPageSize: 20,
    loadFailedKey: "ui.ctrl.live_silent_user_list_load_failed",
    localeSetting,
    append,
  });

  const blackListState = usePagedUserList<LiveBlackUserListData>({
    fetcher: (page, pageSize) => studioApi.getBlackUserList(page, pageSize),
    defaultPageSize: 50,
    loadFailedKey: "ui.ctrl.live_black_user_list_load_failed",
    localeSetting,
    append,
  });

  const roomAdminListState = usePagedUserList<LiveRoomAdminListData>({
    fetcher: (page) => studioApi.getRoomAdminList(page),
    defaultPageSize: 20,
    loadFailedKey: "ui.ctrl.live_room_admin_list_load_failed",
    includeCode: true,
    localeSetting,
    append,
  });

  const muteDurationOptions = useMemo<ConfirmModalSelectOption[]>(
    () => [
      { value: "10", label: t(localeSetting, "ui.danmu.user_manage.duration.10m") },
      { value: "30", label: t(localeSetting, "ui.danmu.user_manage.duration.30m") },
      { value: "60", label: t(localeSetting, "ui.danmu.user_manage.duration.1h") },
      { value: "360", label: t(localeSetting, "ui.danmu.user_manage.duration.6h") },
      { value: "0", label: t(localeSetting, "ui.danmu.user_manage.duration.session") },
      { value: "-1", label: t(localeSetting, "ui.danmu.user_manage.duration.forever") },
    ],
    [localeSetting],
  );

  const emitActionResult = useCallback(
    (text: string, tone: UserManageNoticeTone) => {
      const message = text.trim();
      if (message) {
        notifyActionResult?.({ text: message, tone });
      }
    },
    [notifyActionResult],
  );

  const resolveDanmuTarget = useCallback(
    (message: DanmuMsg, invalidTargetKey: string): { uid: number; name: string } | null => {
      const senderUid = typeof message.sender_uid === "number" ? message.sender_uid : Number.NaN;
      const currentUid = currentUserUid ? Number(currentUserUid) : Number.NaN;
      if (!Number.isFinite(senderUid) || senderUid <= 0 || senderUid === currentUid) {
        const errorText = t(localeSetting, invalidTargetKey);
        append(errorText);
        emitActionResult(errorText, "error");
        return null;
      }
      const name =
        resolveBackendMessage(message.sender, localeSetting).trim() ||
        t(localeSetting, "ui.danmu.sender.anonymous");
      return { uid: senderUid, name };
    },
    [append, currentUserUid, emitActionResult, localeSetting],
  );

  const requestMuteUserByDanmu = useCallback(
    async (message: DanmuMsg) => {
      const target = resolveDanmuTarget(message, "ui.ctrl.live_silent_user_invalid_target");
      if (!target) {
        return;
      }
      const accepted = await requestConfirm({
        title: tf(localeSetting, "ui.danmu.user_manage.confirm.silent.title", { name: target.name }),
        description: tf(localeSetting, "ui.danmu.user_manage.confirm.silent.desc", {
          name: target.name,
          uid: target.uid,
        }),
        confirmText: t(localeSetting, "ui.danmu.user_manage.confirm.silent.confirm"),
        tone: "danger",
        selectLabel: t(localeSetting, "ui.danmu.user_manage.confirm.silent.duration"),
        selectOptions: muteDurationOptions,
        selectValue: "-1",
      });
      if (!accepted) {
        return;
      }

      const duration = Number.parseInt(getConfirmSelectValue() || "-1", 10);
      const muteHours = Number.isFinite(duration) ? duration : -1;
      const res = await studioApi.addSilentUser(
        target.uid,
        muteHours,
        resolveBackendMessage(message.content, localeSetting).trim() || undefined,
      );
      if (res.code === 0) {
        const durationLabel =
          muteDurationOptions.find((option) => option.value === String(muteHours))?.label ||
          String(muteHours);
        const okText = tf(localeSetting, "ui.ctrl.live_silent_user_added", {
          name: target.name,
          duration: durationLabel,
        });
        append(okText);
        emitActionResult(okText, "success");
        if (showUserManagePanel) {
          void silentListState.refresh({ silent: true });
        }
        return;
      }
      const failText = tf(localeSetting, "ui.ctrl.live_silent_user_add_failed", {
        msg: resolveBackendMessage(res.msg, localeSetting),
      });
      append(failText);
      emitActionResult(failText, "error");
    },
    [
      append,
      emitActionResult,
      getConfirmSelectValue,
      localeSetting,
      muteDurationOptions,
      requestConfirm,
      resolveDanmuTarget,
      showUserManagePanel,
      silentListState,
    ],
  );

  const requestBlackUserByDanmu = useCallback(
    async (message: DanmuMsg) => {
      const target = resolveDanmuTarget(message, "ui.ctrl.live_black_user_invalid_target");
      if (!target) {
        return;
      }
      const accepted = await requestConfirm({
        title: tf(localeSetting, "ui.danmu.user_manage.confirm.black.title", { name: target.name }),
        description: tf(localeSetting, "ui.danmu.user_manage.confirm.black.desc", {
          name: target.name,
          uid: target.uid,
        }),
        confirmText: t(localeSetting, "ui.danmu.user_manage.confirm.black.confirm"),
        tone: "danger",
      });
      if (!accepted) {
        return;
      }

      const res = await studioApi.addBlackUser(target.uid);
      if (res.code === 0) {
        const okText = tf(localeSetting, "ui.ctrl.live_black_user_added", { name: target.name });
        append(okText);
        emitActionResult(okText, "success");
        if (showUserManagePanel) {
          void blackListState.refresh({ silent: true });
        }
        return;
      }
      const failText = tf(localeSetting, "ui.ctrl.live_black_user_add_failed", {
        msg: resolveBackendMessage(res.msg, localeSetting),
      });
      append(failText);
      emitActionResult(failText, "error");
    },
    [
      append,
      blackListState,
      emitActionResult,
      localeSetting,
      requestConfirm,
      resolveDanmuTarget,
      showUserManagePanel,
    ],
  );

  const requestRoomAdminActionByDanmu = useCallback(
    async (
      message: DanmuMsg,
      options: {
        titleKey: string;
        descKey: string;
        confirmKey: string;
        tone: ConfirmModalTone;
        action: (uid: number) => Promise<Resp<unknown>>;
        okKey: string;
        failKey: string;
      },
    ) => {
      const target = resolveDanmuTarget(message, "ui.ctrl.live_room_admin_invalid_target");
      if (!target) {
        return;
      }
      const accepted = await requestConfirm({
        title: tf(localeSetting, options.titleKey, { name: target.name }),
        description: tf(localeSetting, options.descKey, {
          name: target.name,
          uid: target.uid,
        }),
        confirmText: t(localeSetting, options.confirmKey),
        tone: options.tone,
      });
      if (!accepted) {
        return;
      }

      const res = await options.action(target.uid);
      if (res.code === 0) {
        const okText = tf(localeSetting, options.okKey, { name: target.name });
        append(okText);
        emitActionResult(okText, "success");
        void roomAdminListState.refresh({ silent: true });
        return;
      }
      const failText = tf(localeSetting, options.failKey, {
        msg: `${resolveBackendMessage(res.msg, localeSetting)} (code: ${res.code})`,
      });
      append(failText);
      emitActionResult(failText, "error");
    },
    [append, emitActionResult, localeSetting, requestConfirm, resolveDanmuTarget, roomAdminListState],
  );

  const requestRoomAdminByDanmu = useCallback(
    (message: DanmuMsg) =>
      requestRoomAdminActionByDanmu(message, {
        titleKey: "ui.danmu.user_manage.confirm.room_admin.title",
        descKey: "ui.danmu.user_manage.confirm.room_admin.desc",
        confirmKey: "ui.danmu.user_manage.confirm.room_admin.confirm",
        tone: "danger",
        action: (uid) => studioApi.addRoomAdmin(uid),
        okKey: "ui.ctrl.live_room_admin_added",
        failKey: "ui.ctrl.live_room_admin_add_failed",
      }),
    [requestRoomAdminActionByDanmu],
  );

  const requestRemoveRoomAdminByDanmu = useCallback(
    (message: DanmuMsg) =>
      requestRoomAdminActionByDanmu(message, {
        titleKey: "ui.danmu.user_manage.confirm.unroom_admin.title",
        descKey: "ui.danmu.user_manage.confirm.unroom_admin.desc",
        confirmKey: "ui.danmu.user_manage.confirm.unroom_admin.confirm",
        tone: "primary",
        action: (uid) => studioApi.removeRoomAdmin(uid),
        okKey: "ui.ctrl.live_room_admin_removed",
        failKey: "ui.ctrl.live_room_admin_remove_failed",
      }),
    [requestRoomAdminActionByDanmu],
  );

  const removeFromList = useCallback(
    async (options: {
      rawName: string;
      uid: number;
      titleKey: string;
      descKey: string;
      confirmKey: string;
      action: () => Promise<Resp<unknown>>;
      okKey: string;
      failKey: string;
      includeCode?: boolean;
      refresh: () => Promise<void>;
    }) => {
      const name = options.rawName.trim() || t(localeSetting, "ui.danmu.sender.anonymous");
      const accepted = await requestConfirm({
        title: tf(localeSetting, options.titleKey, { name }),
        description: tf(localeSetting, options.descKey, { name, uid: options.uid }),
        confirmText: t(localeSetting, options.confirmKey),
        tone: "primary",
      });
      if (!accepted) {
        return;
      }

      const res = await options.action();
      if (res.code === 0) {
        append(tf(localeSetting, options.okKey, { name }));
        await options.refresh();
        return;
      }
      const msg = resolveBackendMessage(res.msg, localeSetting);
      append(
        tf(localeSetting, options.failKey, {
          msg: options.includeCode ? `${msg} (code: ${res.code})` : msg,
        }),
      );
    },
    [append, localeSetting, requestConfirm],
  );

  const requestRemoveSilentUser = useCallback(
    (item: LiveSilentUserItem) =>
      removeFromList({
        rawName: item.tname,
        uid: item.tuid,
        titleKey: "ui.danmu.user_manage.confirm.unsilent.title",
        descKey: "ui.danmu.user_manage.confirm.unsilent.desc",
        confirmKey: "ui.danmu.user_manage.confirm.unsilent.confirm",
        action: () => studioApi.removeSilentUser(item.id),
        okKey: "ui.ctrl.live_silent_user_removed",
        failKey: "ui.ctrl.live_silent_user_remove_failed",
        refresh: () => silentListState.refresh({ silent: true }),
      }),
    [removeFromList, silentListState],
  );

  const requestRemoveBlackUser = useCallback(
    (item: LiveBlackUserItem) =>
      removeFromList({
        rawName: item.uname,
        uid: item.mid,
        titleKey: "ui.danmu.user_manage.confirm.unblack.title",
        descKey: "ui.danmu.user_manage.confirm.unblack.desc",
        confirmKey: "ui.danmu.user_manage.confirm.unblack.confirm",
        action: () => studioApi.removeBlackUser(item.mid),
        okKey: "ui.ctrl.live_black_user_removed",
        failKey: "ui.ctrl.live_black_user_remove_failed",
        refresh: () => blackListState.refresh({ silent: true }),
      }),
    [blackListState, removeFromList],
  );

  const requestRemoveRoomAdmin = useCallback(
    (item: LiveRoomAdminItem) =>
      removeFromList({
        rawName: item.uname,
        uid: item.uid,
        titleKey: "ui.danmu.user_manage.confirm.unroom_admin.title",
        descKey: "ui.danmu.user_manage.confirm.unroom_admin.desc",
        confirmKey: "ui.danmu.user_manage.confirm.unroom_admin.confirm",
        action: () => studioApi.removeRoomAdmin(item.uid),
        okKey: "ui.ctrl.live_room_admin_removed",
        failKey: "ui.ctrl.live_room_admin_remove_failed",
        includeCode: true,
        refresh: () => roomAdminListState.refresh({ silent: true }),
      }),
    [removeFromList, roomAdminListState],
  );

  const changeUserManageTab = useCallback(
    (tab: "silent" | "blacklist" | "room_admin") => {
      setUserManageActiveTab(tab);
      if (tab === "silent") {
        void silentListState.refresh({ silent: true });
      } else if (tab === "blacklist") {
        void blackListState.refresh({ silent: true });
      } else {
        void roomAdminListState.refresh({ silent: true });
      }
    },
    [blackListState, roomAdminListState, silentListState],
  );

  return {
    state: {
      userManageActiveTab,
      liveSilentUserList: silentListState.data,
      liveSilentUserListLoading: silentListState.loading,
      liveBlackUserList: blackListState.data,
      liveBlackUserListLoading: blackListState.loading,
      liveRoomAdminList: roomAdminListState.data,
      liveRoomAdminListLoading: roomAdminListState.loading,
    },
    actions: {
      refreshSilentUserList: silentListState.refresh,
      refreshBlackUserList: blackListState.refresh,
      refreshRoomAdminList: roomAdminListState.refresh,
      requestMuteUserByDanmu,
      requestBlackUserByDanmu,
      requestRoomAdminByDanmu,
      requestRemoveRoomAdminByDanmu,
      requestRemoveSilentUser,
      requestRemoveBlackUser,
      requestRemoveRoomAdmin,
      changeRoomAdminPage: roomAdminListState.changePage,
      changeSilentUserPage: silentListState.changePage,
      changeBlackUserPage: blackListState.changePage,
      changeUserManageTab,
    },
  };
}
