import type { RefObject } from "react";
import type { LiveEmoticonPackage } from "../../types/studio";
import { resolveEmoticonStyle } from "../../utils/danmu";
import { t, type LocaleSetting } from "../../utils/i18n";

type EmoticonPickerPanelProps = {
  locale: LocaleSetting;
  panelRef: RefObject<HTMLDivElement | null>;
  packages: LiveEmoticonPackage[];
  loading: boolean;
  onSelectEmoticon: (text: string) => void;
  compact?: boolean;
};

/**
 * Floating emoticon picker shared between DanmuTab and DanmuOverlayApp.
 */
export function EmoticonPickerPanel({
  locale,
  panelRef,
  packages,
  loading,
  onSelectEmoticon,
  compact = false,
}: EmoticonPickerPanelProps) {
  const totalCount = packages.reduce((count, pkg) => count + pkg.emoticons.length, 0);
  const hasEmoticons = totalCount > 0;

  return (
    <div
      ref={panelRef}
      data-tauri-drag-region={compact ? "false" : undefined}
      className={`absolute right-0 z-20 overflow-hidden rounded-3xl border border-white/10 bg-[#0b1018]/95 shadow-[0_20px_60px_rgba(0,0,0,0.45)] ${
        compact
          ? "bottom-[calc(100%+10px)] w-[min(22rem,calc(100vw-1rem))]"
          : "bottom-[calc(100%+12px)] w-[min(30rem,calc(100vw-2rem))] backdrop-blur-xl"
      }`}
    >
      <div className="flex items-center justify-between border-b border-white/5 px-4 py-3">
        <div>
          <p className="text-sm font-semibold text-white">
            {t(locale, "ui.danmu.emoticon.panel_title")}
          </p>
          <p className="text-[10px] text-gray-500">
            {t(locale, "ui.danmu.emoticon.panel_desc")}
          </p>
        </div>
        <span className="rounded-full border border-white/5 bg-white/5 px-2 py-0.5 text-[10px] font-mono text-gray-400">
          {totalCount}
        </span>
      </div>

      <div
        className={`overflow-y-auto px-4 py-4 app-scrollbar ${
          compact ? "max-h-[18rem]" : "max-h-[24rem]"
        }`}
      >
        {loading ? (
          <div className="flex items-center justify-center rounded-2xl border border-dashed border-white/8 bg-white/[0.02] px-4 py-10 text-xs text-gray-400">
            {t(locale, "ui.danmu.emoticon.loading")}
          </div>
        ) : !hasEmoticons ? (
          <div className="flex items-center justify-center rounded-2xl border border-dashed border-white/8 bg-white/[0.02] px-4 py-10 text-center text-xs text-gray-400">
            {t(locale, "ui.danmu.emoticon.empty")}
          </div>
        ) : (
          <div className="space-y-4">
            {packages.map((pkg) => (
              <section key={pkg.pkg_id} className="space-y-2">
                <div className="flex items-center justify-between px-1">
                  <p className="text-xs font-semibold text-gray-200">{pkg.pkg_name}</p>
                  {pkg.pkg_descript ? (
                    <span className="text-[10px] text-gray-500">{pkg.pkg_descript}</span>
                  ) : null}
                </div>
                <div className={`grid grid-cols-4 gap-2 ${compact ? "" : "sm:grid-cols-5"}`}>
                  {pkg.emoticons.map((emoticon) => (
                    <button
                      key={emoticon.emoticon_unique || `${pkg.pkg_id}-${emoticon.emoticon_id}`}
                      type="button"
                      onClick={() => onSelectEmoticon(emoticon.text)}
                      className={`group flex flex-col items-center justify-between rounded-2xl border border-white/6 bg-white/[0.03] px-2 py-3 text-center transition-all hover:border-bili-blue/30 hover:bg-bili-blue/8 ${
                        compact ? "min-h-22" : "min-h-24"
                      }`}
                      title={emoticon.text}
                    >
                      <img
                        src={emoticon.url}
                        alt={emoticon.text}
                        className="pointer-events-none object-contain"
                        style={resolveEmoticonStyle(
                          emoticon.width,
                          emoticon.height,
                          compact ? 30 : 36,
                        )}
                      />
                      <span className="mt-2 text-[10px] font-medium text-gray-400 transition-colors group-hover:text-gray-100">
                        {emoticon.label || emoticon.text}
                      </span>
                    </button>
                  ))}
                </div>
              </section>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
