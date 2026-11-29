import { useCallback, useMemo, useState } from "react";
import type { MutableRefObject } from "react";
import { studioApi } from "../../services/studioApi";
import type { LiveEmoticonPackage } from "../../types/studio";
import { createLiveEmoticonIndex } from "../../utils/danmu";
import { resolveBackendMessage, tf, type LocaleSetting } from "../../utils/i18n";
import type { AppLogFn } from "../../utils/appLog";

type UseLiveEmoticonsParams = {
  activeUidRef: MutableRefObject<string | null>;
  localeSetting: LocaleSetting;
  append: AppLogFn;
};

export function useLiveEmoticons({
  activeUidRef,
  localeSetting,
  append,
}: UseLiveEmoticonsParams) {
  const [liveEmoticonPackages, setLiveEmoticonPackages] = useState<LiveEmoticonPackage[]>([]);
  const [liveEmoticonsLoading, setLiveEmoticonsLoading] = useState(false);

  const liveEmoticonMap = useMemo(
    () => createLiveEmoticonIndex(liveEmoticonPackages),
    [liveEmoticonPackages],
  );

  const clearLiveEmoticons = useCallback(() => {
    setLiveEmoticonPackages([]);
    setLiveEmoticonsLoading(false);
  }, []);

  const loadLiveEmoticons = useCallback(async () => {
    const requestUid = activeUidRef.current;
    setLiveEmoticonsLoading(true);
    try {
      const res = await studioApi.getLiveEmoticons();
      if (requestUid !== activeUidRef.current) {
        return;
      }
      if (res.code === 0 && res.data) {
        setLiveEmoticonPackages(res.data);
      } else {
        setLiveEmoticonPackages([]);
        append(
          tf(localeSetting, "ui.ctrl.danmu_emoticon_load_failed", {
            msg: resolveBackendMessage(res.msg, localeSetting),
          }),
          "warn",
          { notify: false },
        );
      }
    } catch (error) {
      if (requestUid !== activeUidRef.current) {
        return;
      }
      setLiveEmoticonPackages([]);
      append(
        tf(localeSetting, "ui.ctrl.danmu_emoticon_load_failed", {
          msg: resolveBackendMessage(String(error), localeSetting),
        }),
        "warn",
        { notify: false },
      );
    } finally {
      if (requestUid === activeUidRef.current) {
        setLiveEmoticonsLoading(false);
      }
    }
  }, [activeUidRef, append, localeSetting]);

  return {
    state: {
      liveEmoticonPackages,
      liveEmoticonsLoading,
      liveEmoticonMap,
    },
    actions: {
      loadLiveEmoticons,
      clearLiveEmoticons,
    },
  };
}
