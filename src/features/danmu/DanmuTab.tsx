import { useEffect, useMemo, useRef, useState } from "react";
import {
  Ban,
  BarChart3,
  Send,
  Shield,
  SmilePlus,
  Terminal,
  UserX,
} from "lucide-react";
import { useI18n } from "../../contexts/I18nContext";
import { useDanmuModeration } from "./DanmuModerationContext";
import { DanmuCard } from "./DanmuMessageCard";
import { EmoticonPickerPanel } from "./EmoticonPickerPanel";
import type {
  AppConfig,
  DanmuMsg,
  LiveEmoticonPackage,
  LiveVoteInfo,
  LiveVotePanelData,
  User,
} from "../../types/studio";
import { isSelfMessage, shouldFilterDanmuMessage } from "../../utils/danmu";
import { LiveVotePanel } from "./LiveVotePanel";

type DanmuTabProps = {
  appConfig?: AppConfig | null;
  currentUser: User | null;

  danmuEndRef: React.RefObject<HTMLDivElement | null>;
  danmuText: string;
  danmus: DanmuMsg[];
  liveEmoticonPackages: LiveEmoticonPackage[];
  liveEmoticonsLoading: boolean;
  liveVotePanel: LiveVotePanelData | null;
  liveVoteHistory: LiveVoteInfo[];
  liveVoteLoading: boolean;
  liveVoteSubmitting: boolean;
  liveVoteTerminating: boolean;
  liveVoteQuestion: string;
  liveVoteOptionA: string;
  liveVoteOptionB: string;
  liveVoteDuration: number;
  liveVoteSelectedTemplateId: number | null;
  onChangeDanmuText: React.Dispatch<React.SetStateAction<string>>;
  onRefreshLiveVoteData: () => Promise<void>;
  onApplyLiveVoteTemplate: (templateId: number) => void;
  onClearLiveVoteDraft: () => void;
  onChangeLiveVoteQuestion: (value: string) => void;
  onChangeLiveVoteOptionA: (value: string) => void;
  onChangeLiveVoteOptionB: (value: string) => void;
  onChangeLiveVoteDuration: React.Dispatch<React.SetStateAction<number>>;
  onCreateLiveVote: () => Promise<void>;
  onTerminateLiveVote: (interactionId: number) => Promise<void>;
  onSendDanmu: (event: React.FormEvent) => Promise<void>;
};

export function DanmuTab({
  appConfig,
  currentUser,
  danmuEndRef,
  danmuText,
  danmus,
  liveEmoticonPackages,
  liveEmoticonsLoading,
  liveVotePanel,
  liveVoteHistory,
  liveVoteLoading,
  liveVoteSubmitting,
  liveVoteTerminating,
  liveVoteQuestion,
  liveVoteOptionA,
  liveVoteOptionB,
  liveVoteDuration,
  liveVoteSelectedTemplateId,
  onChangeDanmuText,
  onRefreshLiveVoteData,
  onApplyLiveVoteTemplate,
  onClearLiveVoteDraft,
  onChangeLiveVoteQuestion,
  onChangeLiveVoteOptionA,
  onChangeLiveVoteOptionB,
  onChangeLiveVoteDuration,
  onCreateLiveVote,
  onTerminateLiveVote,
  onSendDanmu,
}: DanmuTabProps) {
  const { locale, t } = useI18n();
  const {
    state: { liveSilentUserList, liveBlackUserList, liveRoomAdminList },
    actions: {
      requestMuteUserByDanmu: onRequestMuteUser,
      requestBlackUserByDanmu: onRequestBlackUser,
      requestRoomAdminByDanmu: onRequestRoomAdmin,
      requestRemoveRoomAdminByDanmu: onRequestUnroomAdmin,
    },
  } = useDanmuModeration();
  const silentUserIds = useMemo(
    () => (liveSilentUserList?.items || []).map((item) => item.tuid),
    [liveSilentUserList],
  );
  const blackUserIds = useMemo(
    () => (liveBlackUserList?.items || []).map((item) => item.mid),
    [liveBlackUserList],
  );
  const roomAdminUserIds = useMemo(
    () => (liveRoomAdminList?.items || []).map((item) => item.uid),
    [liveRoomAdminList],
  );
  const [openPanel, setOpenPanel] = useState<"emoticon" | "vote" | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    message: DanmuMsg;
  } | null>(null);
  const composerRef = useRef<HTMLDivElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const floatingPanelRef = useRef<HTMLDivElement>(null);
  const silentUidSet = useMemo(() => new Set(silentUserIds), [silentUserIds]);
  const blackUidSet = useMemo(() => new Set(blackUserIds), [blackUserIds]);
  const roomAdminUidSet = useMemo(() => new Set(roomAdminUserIds), [roomAdminUserIds]);
  type DanmuGroupItem = {
    id: string;
    messages: DanmuMsg[];
  };

  const hasSameRenderMeta = (left: DanmuMsg, right: DanmuMsg) =>
    (left.sender_role || "viewer") === (right.sender_role || "viewer") &&
    (left.sender_guard_level ?? 0) === (right.sender_guard_level ?? 0) &&
    (left.sender_name_color || "") === (right.sender_name_color || "");

  const visibleDanmus = useMemo(
    () => danmus.filter((msg) => !shouldFilterDanmuMessage(msg, appConfig ?? null)),
    [danmus, appConfig],
  );

  const groupedDanmus = useMemo<DanmuGroupItem[]>(() => {
    const result: DanmuGroupItem[] = [];
    let currentGroup: DanmuGroupItem | null = null;

    // Build the groups chronologically (oldest to newest)
    for (let i = visibleDanmus.length - 1; i >= 0; i--) {
      const msg = visibleDanmus[i];
      const rawType = String(msg.type ?? "");


      const isEvent = (
        rawType === "system" ||
        rawType === "interact" ||
        rawType === "moderation" ||
        rawType === "live_state" ||
        rawType === "recall"
      );
      const isSpecial = (
        rawType === "superchat" ||
        rawType === "gift" ||
        rawType === "guard"
      );

      if (isEvent || isSpecial) {
        currentGroup = null;
        result.push({
          id: msg.id,
          messages: [msg],
        });
        continue;
      }

      // Standard chat message
      const isMe = isSelfMessage(msg, currentUser, locale);
      const groupIsMe = currentGroup && isSelfMessage(currentGroup.messages[0], currentUser, locale);
      
      const sameSender = currentGroup && (
        typeof currentGroup.messages[0].sender_uid === "number" && typeof msg.sender_uid === "number"
          ? currentGroup.messages[0].sender_uid === msg.sender_uid
          : currentGroup.messages[0].sender === msg.sender
      );
      const sameRenderMeta = currentGroup && hasSameRenderMeta(currentGroup.messages[0], msg);

      if (currentGroup && groupIsMe === isMe && sameSender && sameRenderMeta) {
        currentGroup.messages.push(msg);
      } else {
        currentGroup = {
          id: msg.id,
          messages: [msg],
        };
        result.push(currentGroup);
      }
    }

    return result.reverse().slice(0, 100);
  }, [danmus, currentUser, locale]);

  useEffect(() => {
    if (!openPanel) {
      return;
    }

    const onPointerDown = (event: MouseEvent) => {
      if (floatingPanelRef.current?.contains(event.target as Node)) {
        return;
      }
      if (composerRef.current?.contains(event.target as Node)) {
        return;
      }
      setOpenPanel(null);
    };

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpenPanel(null);
      }
    };

    document.addEventListener("mousedown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [openPanel]);

  useEffect(() => {
    if (!contextMenu) {
      return;
    }

    const onPointerDown = () => setContextMenu(null);
    const onScroll = () => setContextMenu(null);
    const onResize = () => setContextMenu(null);
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setContextMenu(null);
      }
    };

    document.addEventListener("mousedown", onPointerDown);
    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", onResize);
    window.addEventListener("keydown", onKeyDown);

    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      window.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("resize", onResize);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [contextMenu]);

  const insertEmoticon = (text: string) => {
    const input = textareaRef.current;
    const start = input?.selectionStart ?? danmuText.length;
    const end = input?.selectionEnd ?? danmuText.length;

    onChangeDanmuText((prev) => `${prev.slice(0, start)}${text}${prev.slice(end)}`);

    window.requestAnimationFrame(() => {
      const nextInput = textareaRef.current;
      if (!nextInput) {
        return;
      }
      const nextCursor = start + text.length;
      nextInput.focus();
      nextInput.setSelectionRange(nextCursor, nextCursor);
    });
  };

  const handleBubbleContextMenu = (
    event: React.MouseEvent<HTMLDivElement>,
    message: DanmuMsg,
  ) => {
    const rawType = String(message.type ?? "");
    if (rawType !== "danmu") {
      return;
    }
    const senderUid = typeof message.sender_uid === "number" ? message.sender_uid : Number.NaN;
    if (!Number.isFinite(senderUid) || senderUid <= 0 || isSelfMessage(message, currentUser, locale)) {
      return;
    }
    event.preventDefault();
    setContextMenu({
      x: event.clientX,
      y: event.clientY,
      message,
    });
  };

  return (
    <div className="flex h-full w-full flex-1 flex-col overflow-hidden bg-[#070a0f]">
      <div className="flex-1 overflow-y-auto p-6 app-scrollbar flex flex-col-reverse bg-[#06080d]/40" style={{ contain: "content" }}>
        <div ref={danmuEndRef} />

        {danmus.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center py-20 text-center flex-1">
            <div className="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl border border-white/5 bg-white/2 text-gray-700 animate-pulse">
              <Terminal className="h-6 w-6" />
            </div>
            <p className="text-xs text-gray-500 font-bold">{t("ui.danmu.empty.title")}</p>
            <p className="mt-1.5 text-[10px] text-gray-600 max-w-xs leading-relaxed">
              {t("ui.danmu.empty.desc")}
            </p>
          </div>
        ) : (
          groupedDanmus.map((item) => (
            <DanmuCard
              key={item.id}
              messages={item.messages}
              currentUser={currentUser}
              onBubbleContextMenu={handleBubbleContextMenu}
            />
          ))
        )}
      </div>
      {contextMenu ? (
        <div
          className="fixed z-50 min-w-[9rem] rounded-xl border border-white/12 bg-[#0a0f17]/95 p-1.5 shadow-[0_14px_36px_rgba(0,0,0,0.5)] backdrop-blur-md"
          style={{ top: contextMenu.y + 6, left: contextMenu.x + 6 }}
          onMouseDown={(event) => event.stopPropagation()}
        >
          {(() => {
            const senderUid =
              typeof contextMenu.message.sender_uid === "number"
                ? contextMenu.message.sender_uid
                : Number.NaN;
            const isMuted = Number.isFinite(senderUid) ? silentUidSet.has(senderUid) : false;
            const isBlocked = Number.isFinite(senderUid) ? blackUidSet.has(senderUid) : false;
            const isRoomAdminByRole = contextMenu.message.sender_role === "admin";
            const isRoomAdminByList = Number.isFinite(senderUid)
              ? roomAdminUidSet.has(senderUid)
              : false;
            const isRoomAdmin = isRoomAdminByRole || isRoomAdminByList;

            return (
              <>
          <button
            type="button"
            disabled={isMuted}
            onClick={() => {
              if (isMuted) {
                return;
              }
              const target = contextMenu.message;
              setContextMenu(null);
              void onRequestMuteUser(target);
            }}
            className={`flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-left text-xs font-semibold transition-all ${
              isMuted
                ? "cursor-not-allowed text-gray-500"
                : "text-rose-200 hover:bg-rose-500/14"
            }`}
          >
            <Ban className="h-3.5 w-3.5" />
            <span>{t("ui.danmu.user_manage.context.silent")}</span>
          </button>
          <button
            type="button"
            disabled={isBlocked}
            onClick={() => {
              if (isBlocked) {
                return;
              }
              const target = contextMenu.message;
              setContextMenu(null);
              void onRequestBlackUser(target);
            }}
            className={`mt-1 flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-left text-xs font-semibold transition-all ${
              isBlocked
                ? "cursor-not-allowed text-gray-500"
                : "text-amber-100 hover:bg-amber-500/14"
            }`}
          >
            <UserX className="h-3.5 w-3.5" />
            <span>{t("ui.danmu.user_manage.context.blacklist")}</span>
          </button>
          <button
            type="button"
            onClick={() => {
              const target = contextMenu.message;
              setContextMenu(null);
              if (isRoomAdmin) {
                void onRequestUnroomAdmin(target);
                return;
              }
              void onRequestRoomAdmin(target);
            }}
            className={`mt-1 flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-left text-xs font-semibold transition-all ${
              isRoomAdmin
                ? "text-emerald-100 hover:bg-emerald-500/14"
                : "text-cyan-100 hover:bg-cyan-500/14"
            }`}
          >
            <Shield className="h-3.5 w-3.5" />
            <span>
              {isRoomAdmin
                ? t("ui.danmu.user_manage.context.unroom_admin")
                : t("ui.danmu.user_manage.context.room_admin")}
            </span>
          </button>
              </>
            );
          })()}
        </div>
      ) : null}

      <div className="border-t border-white/5 bg-[#090d16]/80 p-4">
        <div ref={composerRef} className="relative">
          {openPanel === "emoticon" && (
            <EmoticonPickerPanel
              panelRef={floatingPanelRef}
              packages={liveEmoticonPackages}
              loading={liveEmoticonsLoading}
              onSelectEmoticon={insertEmoticon}
            />
          )}

          {openPanel === "vote" ? (
            <LiveVotePanel
              panelRef={floatingPanelRef}
              liveVotePanel={liveVotePanel}
              liveVoteHistory={liveVoteHistory}
              liveVoteLoading={liveVoteLoading}
              liveVoteSubmitting={liveVoteSubmitting}
              liveVoteTerminating={liveVoteTerminating}
              liveVoteQuestion={liveVoteQuestion}
              liveVoteOptionA={liveVoteOptionA}
              liveVoteOptionB={liveVoteOptionB}
              liveVoteDuration={liveVoteDuration}
              liveVoteSelectedTemplateId={liveVoteSelectedTemplateId}
              onRefreshLiveVoteData={onRefreshLiveVoteData}
              onApplyLiveVoteTemplate={onApplyLiveVoteTemplate}
              onClearLiveVoteDraft={onClearLiveVoteDraft}
              onChangeLiveVoteQuestion={onChangeLiveVoteQuestion}
              onChangeLiveVoteOptionA={onChangeLiveVoteOptionA}
              onChangeLiveVoteOptionB={onChangeLiveVoteOptionB}
              onChangeLiveVoteDuration={onChangeLiveVoteDuration}
              onCreateLiveVote={onCreateLiveVote}
              onTerminateLiveVote={onTerminateLiveVote}
            />
          ) : null}

          <form
            onSubmit={(event) => {
              setOpenPanel(null);
              void onSendDanmu(event);
            }}
          >
            <div className="flex items-center space-x-2 rounded-2xl border border-white/8 bg-[#06080d] p-2 focus-within:border-bili-blue/40 focus-within:bg-[#090c15] transition-all duration-200">
              <textarea
                ref={textareaRef}
                value={danmuText}
                onChange={(event) => onChangeDanmuText(event.target.value)}
                placeholder={t("ui.danmu.placeholder")}
                rows={1}
                className="selectable-text flex-1 resize-none bg-transparent px-3 py-2 text-xs text-white placeholder-gray-500 focus:outline-none max-h-24 app-scrollbar"
                onKeyDown={(event) => {
                  if (event.key === "Escape" && openPanel) {
                    event.preventDefault();
                    setOpenPanel(null);
                    return;
                  }
                  if (event.key === "Enter" && !event.shiftKey) {
                    event.preventDefault();
                    const form = event.currentTarget.form;
                    form?.requestSubmit();
                  }
                }}
              />
              <button
                type="button"
                onClick={() => setOpenPanel((prev) => (prev === "emoticon" ? null : "emoticon"))}
                className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border transition-all ${
                  openPanel === "emoticon"
                    ? "border-bili-blue/40 bg-bili-blue/15 text-bili-blue"
                    : "border-white/5 bg-white/3 text-gray-400 hover:border-white/10 hover:bg-white/5 hover:text-white"
                }`}
                title={t("ui.danmu.emoticon.toggle")}
              >
                <SmilePlus className="h-4 w-4" />
              </button>
              <button
                type="button"
                onClick={() => setOpenPanel((prev) => (prev === "vote" ? null : "vote"))}
                className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border transition-all ${
                  openPanel === "vote"
                    ? "border-bili-blue/40 bg-bili-blue/15 text-bili-blue"
                    : "border-white/5 bg-white/3 text-gray-400 hover:border-white/10 hover:bg-white/5 hover:text-white"
                }`}
                title={t("ui.danmu.vote.toggle")}
              >
                <BarChart3 className="h-4 w-4" />
              </button>
              <button
                type="submit"
                disabled={!danmuText.trim()}
                className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-xl transition-all ${
                  danmuText.trim()
                    ? "bg-bili-blue text-white hover:bg-bili-blue/90 active:scale-95 shadow-[0_2px_8px_rgba(0,174,236,0.3)]"
                    : "cursor-not-allowed bg-white/3 text-gray-600"
                }`}
                title={t("ui.danmu.send")}
              >
                <Send className="h-4 w-4" />
              </button>
            </div>
          </form>
        </div>
        <p className="mt-2 px-3 text-[10px] text-gray-500 leading-normal">
          {t("ui.danmu.fast_desc")}
        </p>
      </div>
    </div>
  );
}
