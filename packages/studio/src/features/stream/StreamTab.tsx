import { useI18n } from "../../contexts/I18nContext";
import { useStudio } from "../../contexts/StudioContext";
import {
  Compass,
  Loader2,
  Radio,
  Trash2,
} from "lucide-react";
import { resolveSessionLiveState } from "../../utils/liveStatus";

import { CoverPanel } from "./components/CoverPanel";
import { TitlePanel } from "./components/TitlePanel";
import { RoomNewsPanel } from "./components/RoomNewsPanel";
import { LiveReservePanel } from "./components/LiveReservePanel";
import { PartitionPanel } from "./components/PartitionPanel";
import { TagsPanel } from "./components/TagsPanel";
import { StreamTimeShiftPanel } from "./components/StreamTimeShiftPanel";
import { StreamEndpointsPanel } from "./components/StreamEndpointsPanel";
import { LinkageStatusPanel } from "./components/LinkageStatusPanel";

function SectionBadge({
  label,
  state,
}: {
  label: string;
  state: { tone: "green" | "yellow" | "red"; label: string; detail: string };
}) {
  const toneClass =
    state.tone === "green"
      ? "border-emerald-500/25 bg-emerald-500/10 text-emerald-300"
      : state.tone === "red"
        ? "border-rose-500/25 bg-rose-500/10 text-rose-300"
        : "border-amber-500/25 bg-amber-500/10 text-amber-300";
  const dotClass =
    state.tone === "green"
      ? "bg-emerald-400"
      : state.tone === "red"
        ? "bg-rose-400"
        : "bg-amber-400";

  return (
    <div className={`rounded-xl border px-3 py-2 ${toneClass}`}>
      <div className="flex items-center gap-2 text-[11px] font-bold">
        <span className={`h-2 w-2 rounded-full ${dotClass}`} />
        <span>{label}</span>
        <span className="opacity-90">{state.label}</span>
      </div>
      <p className="mt-1 text-[10px] leading-relaxed opacity-90">{state.detail}</p>
    </div>
  );
}

export function StreamTab() {
  const { t, tf } = useI18n();
  const { state, actions } = useStudio();
  const {
    child,
    children,
    cover,
    coverRenderSrc,
    coverAdvice,
    coverAdviceLoading,
    coverHistory,
    coverHistoryLoading,
    parent,
    partitions,
    pendingCoverUpload,
    rtmp,
    liveFlowPending,
    session,
    linkageStatus,
    tagInput,
    tags,
    title,
    roomNews,
    recentAreas,
    hasUnsavedChanges,
    hasAttentionStatus,
    profileState,
    sectionStatus,
    unsavedItems,
  } = state;

  const {
    setActiveTab: onSelectTab,
    setChild: onChangeChild,
    changeParent: onChangeParent,
    setTagInput: onChangeTagInput,
    setTitle: onChangeTitle,
    setRoomNews: onChangeRoomNews,
    addTag: onAddTag,
    selectCoverFile: onSelectCoverFile,
    selectHistoryCover: onSelectHistoryCover,
    removeTag: onRemoveTag,
    startLive: onStartLive,
    stopLive: onStopLive,
    applyRecentArea: onApplyRecentArea,
    submitArea: onSubmitArea,
    submitCover: onSubmitCover,
    submitTitle: onSubmitTitle,
    submitRoomNews: onSubmitRoomNews,
  } = actions;
  const liveSessionState = resolveSessionLiveState(session);
  const isLive = liveSessionState.isLive;
  const isRoundPlay = liveSessionState.isRound;
  const statusLabel = isLive
    ? t("ui.stream.status.live")
    : isRoundPlay
      ? t("ui.stream.status.round")
      : t("ui.stream.status.off");
  
  const statusHint = isLive
    ? t("ui.stream.status.hint.live")
    : isRoundPlay
      ? t("ui.stream.status.hint.round")
      : t("ui.stream.status.hint.off");

  const statusColorPill = isLive
    ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-400"
    : isRoundPlay
      ? "border-amber-500/30 bg-amber-500/10 text-amber-400"
      : "border-gray-500/30 bg-white/5 text-gray-400";

  // Reactor ring color/animations
  const reactorRingClass = isLive
    ? "border-emerald-500/30 bg-emerald-500/5 text-emerald-400 shadow-[0_0_30px_rgba(16,185,129,0.2)] animate-pulse-glow"
    : isRoundPlay
      ? "border-amber-500/30 bg-amber-500/5 text-amber-400 shadow-[0_0_30px_rgba(245,158,11,0.15)]"
      : "border-white/5 bg-white/2 text-gray-500";

  const handleLiveToggle = async () => {
    if (isLive) {
      await onStopLive();
      return;
    }
    await onStartLive();
  };

  return (
    <>
      <div className="mx-auto grid max-w-6xl grid-cols-1 gap-6 lg:grid-cols-12">
        {/* Parameters Setup */}
        <div className="space-y-6 lg:col-span-7">
          <div className="flat-panel rounded-xl p-5">
            <div className="mb-5 flex items-center justify-between gap-4">
              <div className="flex items-center space-x-2">
                <Compass className="h-4 w-4 text-bili-blue" />
                <span className="text-[10px] font-extrabold tracking-widest text-gray-400 uppercase">
                  ROOM MANAGEMENT
                </span>
              </div>
            </div>

            <div className="space-y-5">
              <CoverPanel
                cover={cover}
                coverRenderSrc={coverRenderSrc}
                coverAdvice={coverAdvice}
                coverAdviceLoading={coverAdviceLoading}
                coverHistory={coverHistory}
                coverHistoryLoading={coverHistoryLoading}
                pendingCoverUpload={pendingCoverUpload}
                sectionStatus={sectionStatus.cover}
                onSelectCoverFile={onSelectCoverFile}
                onSelectHistoryCover={onSelectHistoryCover}
                onSubmitCover={onSubmitCover}
              />

              <div className="h-px bg-white/5" />

              <TitlePanel
                title={title}
                sectionStatus={sectionStatus.title}
                profileState={profileState}
                onChangeTitle={onChangeTitle}
                onSubmitTitle={onSubmitTitle}
              />

              <div className="h-px bg-white/5" />

              <RoomNewsPanel
                roomNews={roomNews}
                onChangeRoomNews={onChangeRoomNews}
                onSubmitRoomNews={onSubmitRoomNews}
              />

              <div className="h-px bg-white/5" />

              <LiveReservePanel
                currentUid={session?.uid ? String(session.uid) : null}
              />

              <div className="h-px bg-white/5" />

              <PartitionPanel
                parent={parent}
                child={child}
                children={children}
                partitions={partitions}
                recentAreas={recentAreas}
                sectionStatus={sectionStatus.area}
                onChangeParent={onChangeParent}
                onChangeChild={onChangeChild}
                onApplyRecentArea={onApplyRecentArea}
                onSubmitArea={onSubmitArea}
              />

              <div className="h-px bg-white/5" />

              <TagsPanel
                tags={tags}
                tagInput={tagInput}
                sectionStatus={sectionStatus.tags}
                onChangeTagInput={onChangeTagInput}
                onAddTag={onAddTag}
                onRemoveTag={onRemoveTag}
              />

              <div className="h-px bg-white/5" />

              <StreamTimeShiftPanel
                uid={session?.uid ?? 0}
                roomId={session?.room_id}
              />
            </div>
          </div>
        </div>

        {/* Right Column: Live cockpit control */}
        <div className="lg:col-span-5 lg:self-start">
          <div className="flat-panel flex flex-col rounded-xl text-center lg:fixed lg:right-[calc(2rem+max(0px,((100vw-20rem-72rem)/2)))] lg:top-[5rem] lg:z-20 lg:w-[min(29.125rem,calc(((100vw-20rem)*0.4166667)-0.875rem))] lg:max-h-[calc(100vh-7rem)] lg:overflow-hidden">
            <div className="flex-1 min-h-0 p-5 pb-6 lg:overflow-y-auto app-scrollbar">
              <div className="mb-5 flex items-center justify-between">
                <span className="text-[10px] font-extrabold tracking-widest text-gray-400 uppercase">
                  LIVE CONTROLLER
                </span>
                <span
                  className={`rounded border px-2.5 py-0.5 text-[9px] font-bold tracking-wide ${statusColorPill}`}
                >
                  {statusLabel}
                </span>
              </div>

              {/* Reactor Core Indicator */}
              <div className="flex flex-col items-center py-4">
                <div
                  className={`flex h-24 w-24 items-center justify-center rounded-full border-2 transition-all duration-300 ${reactorRingClass}`}
                >
                  <div className={`flex h-20 w-20 items-center justify-center rounded-full border border-white/5 bg-[#0a0d14] ${isLive ? "shadow-[inset_0_0_15px_rgba(16,185,129,0.1)]" : ""}`}>
                    <Radio className={`h-10 w-10 ${isLive ? "text-emerald-400 animate-pulse" : "text-gray-600"}`} />
                  </div>
                </div>
                <h4 className="mt-3 text-[11px] font-bold text-white tracking-wide">
                  {tf("ui.stream.live_status", { status: statusLabel })}
                </h4>
                <p className="mt-1 max-w-[17rem] text-[10px] leading-tight text-gray-500 font-medium">
                  {statusHint}
                </p>
                
                <StreamEndpointsPanel rtmp={rtmp} />
                
                {(hasUnsavedChanges || hasAttentionStatus) && (
                  <div className="mt-3.5 w-full max-w-sm rounded-lg border border-white/8 bg-white/2.5 p-3 text-left">
                    {hasUnsavedChanges ? (
                      <div className="mb-2.5 rounded border border-amber-500/20 bg-amber-500/10 px-2.5 py-2 text-[10px] leading-relaxed text-amber-300 font-medium">
                        <p>{tf("ui.stream.unsaved.detected", { items: unsavedItems.join("、") })}</p>
                      </div>
                    ) : (
                      <p className="mb-2.5 text-[10px] leading-relaxed text-gray-400 font-medium">
                        {t("ui.stream.pending_desc")}
                      </p>
                    )}
                    <div className="space-y-2">
                      <SectionBadge label={t("ui.stream.section.cover")} state={sectionStatus.cover} />
                      <SectionBadge label={t("ui.stream.section.title")} state={sectionStatus.title} />
                      <SectionBadge label={t("ui.stream.section.area")} state={sectionStatus.area} />
                      <SectionBadge label={t("ui.stream.section.tags")} state={sectionStatus.tags} />
                    </div>
                  </div>
                )}
              </div>

              {/* Linkage status dashboards */}
              <LinkageStatusPanel
                linkageStatus={linkageStatus}
                onSelectTab={onSelectTab}
              />
            </div>

            {/* Pinned / floating action bar */}
            <div className="shrink-0 sticky bottom-0 z-20 rounded-b-xl border-t border-white/8 bg-[#0b1018]/92 px-5 py-3.5 backdrop-blur-md lg:static">
              <button
                onClick={() => void handleLiveToggle()}
                disabled={Boolean(liveFlowPending)}
                className={`flex h-11 w-full items-center justify-center rounded-lg border text-xs font-bold transition-all duration-200 active:scale-98 disabled:cursor-not-allowed disabled:opacity-60 ${
                  isLive
                    ? "border-rose-500/20 bg-rose-500/8 text-rose-400 hover:bg-rose-500/15"
                    : "border-emerald-500/20 bg-gradient-to-r from-emerald-500 to-teal-400 text-white shadow-md shadow-emerald-500/10 hover:opacity-95 hover:shadow-emerald-500/20"
                }`}
              >
                {liveFlowPending ? (
                  <Loader2 className="mr-2 h-4 w-4 shrink-0 animate-spin" />
                ) : isLive ? (
                  <Trash2 className="mr-2 h-4 w-4 shrink-0" />
                ) : (
                  <Radio className="mr-2 h-4 w-4 shrink-0" />
                )}
                {liveFlowPending === "start"
                  ? t("ui.stream.starting")
                  : liveFlowPending === "stop"
                    ? t("ui.stream.stopping")
                    : isLive
                      ? t("ui.stream.stop")
                      : t("ui.stream.start")}
              </button>
            </div>
          </div>
        </div>
      </div>
    </>
  );
}
