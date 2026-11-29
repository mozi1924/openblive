import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Dispatch, MutableRefObject, SetStateAction } from "react";
import { studioApi } from "../../services/studioApi";
import type { LiveProfileState, User } from "../../types/studio";
import type { TopNoticeTone } from "../../types/topNotice";
import { resolveBackendMessage, t, tf, type LocaleSetting } from "../../utils/i18n";
import {
  buildSectionStatus,
  normalizeCoverValue,
  tagsToKey,
  unsavedLabelMap,
} from "./controllerHelpers";
import type { PendingCoverUpload } from "./useLiveCoverController";

type UseLiveRoomMetaControllerParams = {
  localeSetting: LocaleSetting;
  append: (line: string) => void;
  pushTopNotice: (payload: { text: string; tone: TopNoticeTone }) => void;
  activeUidRef: MutableRefObject<string | null>;
  areaDirtyRef: MutableRefObject<boolean>;
  setCurrentUser: Dispatch<SetStateAction<User | null>>;
  cover: string;
  pendingCoverUpload: PendingCoverUpload | null;
  title: string;
  tags: string[];
  tagAuditStatusMap: Record<string, number>;
  profileState: LiveProfileState;
};

export function useLiveRoomMetaController({
  localeSetting,
  append,
  pushTopNotice,
  activeUidRef,
  areaDirtyRef,
  setCurrentUser,
  cover,
  pendingCoverUpload,
  title,
  tags,
  tagAuditStatusMap,
  profileState,
}: UseLiveRoomMetaControllerParams) {
  const [roomNews, setRoomNews] = useState("");
  const [partitions, setPartitions] = useState<Record<string, string[]>>({});
  const [parent, setParent] = useState("");
  const [child, setChild] = useState("");

  const roomNewsDirtyRef = useRef(false);
  const parentRef = useRef("");
  const childRef = useRef("");

  const children = useMemo(() => partitions[parent] || [], [parent, partitions]);

  useEffect(() => {
    parentRef.current = parent;
    childRef.current = child;
  }, [child, parent]);

  const dirtyStatus = useMemo(() => {
    const normalizedCover = normalizeCoverValue(cover);
    const normalizedSubmittedCover = normalizeCoverValue(profileState.cover.submitted);
    const normalizedEffectiveCover = normalizeCoverValue(profileState.cover.effective);
    const trimmedTitle = title.trim();
    const submittedTitle = profileState.title.submitted.trim();
    const effectiveTitle = profileState.title.effective.trim();
    const tagsKey = tagsToKey(tags);
    const submittedTagsKey = tagsToKey(profileState.tags.submitted);
    const effectiveTagsKey = tagsToKey(profileState.tags.effective);

    return {
      cover:
        Boolean(pendingCoverUpload) ||
        (normalizedCover !== normalizedSubmittedCover &&
          (!normalizedEffectiveCover || normalizedCover !== normalizedEffectiveCover)),
      title:
        trimmedTitle !== submittedTitle &&
        (!effectiveTitle || trimmedTitle !== effectiveTitle),
      area:
        (parent !== profileState.area.submitted_parent ||
          child !== profileState.area.submitted_child) &&
        (!profileState.area.effective_parent ||
          parent !== profileState.area.effective_parent ||
          child !== profileState.area.effective_child),
      tags: tagsKey !== submittedTagsKey && tagsKey !== effectiveTagsKey,
    };
  }, [child, cover, parent, pendingCoverUpload, profileState, tags, title]);

  const hasUnsavedChanges = useMemo(
    () => dirtyStatus.cover || dirtyStatus.title || dirtyStatus.area || dirtyStatus.tags,
    [dirtyStatus],
  );

  const unsavedItems = useMemo(() => {
    const items: Array<(typeof unsavedLabelMap)[keyof typeof unsavedLabelMap]> = [];
    if (dirtyStatus.cover) items.push(unsavedLabelMap.cover);
    if (dirtyStatus.title) items.push(unsavedLabelMap.title);
    if (dirtyStatus.area) items.push(unsavedLabelMap.area);
    if (dirtyStatus.tags) items.push(unsavedLabelMap.tags);
    return items.map((key) => t(localeSetting, key));
  }, [dirtyStatus, localeSetting]);

  const sectionStatus = useMemo(
    () => ({
      cover: buildSectionStatus(localeSetting, "cover", dirtyStatus.cover, profileState),
      title: buildSectionStatus(localeSetting, "title", dirtyStatus.title, profileState),
      area: buildSectionStatus(localeSetting, "area", dirtyStatus.area, profileState),
      tags: buildSectionStatus(localeSetting, "tags", dirtyStatus.tags, profileState),
    }),
    [dirtyStatus, localeSetting, profileState],
  );

  const hasAttentionStatus = useMemo(
    () =>
      sectionStatus.cover.tone !== "green" ||
      sectionStatus.title.tone !== "green" ||
      sectionStatus.area.tone !== "green" ||
      sectionStatus.tags.tone !== "green",
    [sectionStatus],
  );

  const hasPendingReviewOption = useMemo(
    () =>
      profileState.cover.review === "pending" ||
      profileState.title.review === "pending" ||
      profileState.area.review === "pending" ||
      profileState.tags.review === "pending",
    [profileState],
  );

  const needsTagAuditBootstrap = useMemo(
    () => tags.length > 0 && tags.some((tag) => !(tag in tagAuditStatusMap)),
    [tagAuditStatusMap, tags],
  );

  const needsTagReviewBootstrap = useMemo(
    () => tags.length > 0 && profileState.tags.review === "unknown",
    [profileState.tags.review, tags.length],
  );

  const loadPartitions = useCallback(async () => {
    const res = await studioApi.getPartitions();
    if (res.code !== 0 || !res.data) {
      return;
    }

    setPartitions(res.data);
    const keys = Object.keys(res.data);
    if (keys.length > 0) {
      const latestParent = parentRef.current;
      const latestChild = childRef.current;

      if (!latestParent || !Object.prototype.hasOwnProperty.call(res.data, latestParent)) {
        setParent(keys[0]);
        setChild((res.data[keys[0]] || [])[0] || "");
      } else {
        const childrenForParent = res.data[latestParent] || [];
        if (!latestChild || !childrenForParent.includes(latestChild)) {
          setChild(childrenForParent[0] || "");
        }
      }
    }
    append(t(localeSetting, "ui.ctrl.partitions_synced"));
  }, [append, localeSetting]);

  const submitRoomNews = useCallback(
    async (event: React.FormEvent) => {
      event.preventDefault();
      const requestUid = activeUidRef.current;
      if (!requestUid) {
        return;
      }
      if (roomNews.trim().length > 60) {
        const message = t(localeSetting, "ui.ctrl.room_news_too_long");
        append(message);
        pushTopNotice({ text: message, tone: "error" });
        return;
      }
      try {
        const res = await studioApi.updateRoomNews(roomNews.trim());
        if (requestUid !== activeUidRef.current) {
          return;
        }
        if (res.code !== 0) {
          throw new Error(res.msg || t(localeSetting, "ui.ctrl.room_news_set_failed_default"));
        }
        const persistedContent = res.data?.content ?? roomNews.trim();
        roomNewsDirtyRef.current = false;
        setRoomNews(persistedContent);
        setCurrentUser((prev) =>
          prev ? { ...prev, last_room_news: persistedContent } : prev,
        );
        const message = t(localeSetting, "ui.ctrl.room_news_set_ok");
        append(message);
        pushTopNotice({ text: message, tone: "success" });
      } catch (error) {
        if (requestUid !== activeUidRef.current) {
          return;
        }
        const message = resolveBackendMessage(String(error), localeSetting);
        const line = tf(localeSetting, "ui.ctrl.room_news_set_failed", { msg: message });
        append(line);
        pushTopNotice({ text: line, tone: "error" });
      }
    },
    [activeUidRef, append, localeSetting, pushTopNotice, roomNews, setCurrentUser],
  );

  const changeParent = useCallback(
    (newParent: string) => {
      areaDirtyRef.current = true;
      setParent(newParent);
      const subList = partitions[newParent] || [];
      setChild(subList[0] || "");
    },
    [areaDirtyRef, partitions],
  );

  const changeChild = useCallback((newChild: string) => {
    areaDirtyRef.current = true;
    setChild(newChild);
  }, [areaDirtyRef]);

  const changeRoomNews = useCallback((nextValue: React.SetStateAction<string>) => {
    roomNewsDirtyRef.current = true;
    setRoomNews(nextValue);
  }, []);

  const resetRoomNews = useCallback(() => {
    roomNewsDirtyRef.current = false;
    setRoomNews("");
  }, []);

  return {
    state: {
      roomNews,
      partitions,
      parent,
      child,
      children,
      dirtyStatus,
      hasUnsavedChanges,
      unsavedItems,
      sectionStatus,
      hasAttentionStatus,
      hasPendingReviewOption,
      needsTagAuditBootstrap,
      needsTagReviewBootstrap,
    },
    refs: {
      roomNewsDirtyRef,
    },
    actions: {
      setRoomNews,
      setParent,
      setChild,
      loadPartitions,
      submitRoomNews,
      changeParent,
      changeChild,
      changeRoomNews,
      resetRoomNews,
    },
  };
}
