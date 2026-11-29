import { useI18n } from "../../contexts/I18nContext";
import type { DanmuMsg } from "../../types/studio";
import { resolveEmoticonStyle } from "../../utils/danmu";

type DanmuSegmentsProps = {
  message: DanmuMsg;
  emoticonHeight?: number;
  emoticonAlignClass?: string;
};

/**
 * Renders inline text and emoticon segments of a danmu message,
 * falling back to resolved plain content when no segments exist.
 */
export function DanmuSegments({
  message,
  emoticonHeight = 24,
  emoticonAlignClass = "align-[-0.35rem]",
}: DanmuSegmentsProps) {
  const { resolveBackendMessage } = useI18n();

  if (!message.segments?.length) {
    return <>{resolveBackendMessage(message.content)}</>;
  }

  return (
    <>
      {message.segments.map((segment, index) =>
        segment.type === "text" ? (
          <span key={`${message.id}-text-${index}`} className="whitespace-pre-wrap break-all">
            {resolveBackendMessage(segment.text)}
          </span>
        ) : (
          <img
            key={`${message.id}-emoticon-${index}`}
            src={segment.emoticon.url}
            alt={segment.text}
            title={segment.text}
            className={`mx-0.5 inline-block select-none object-contain ${emoticonAlignClass}`}
            style={resolveEmoticonStyle(
              segment.emoticon.width,
              segment.emoticon.height,
              emoticonHeight,
            )}
          />
        ),
      )}
    </>
  );
}
