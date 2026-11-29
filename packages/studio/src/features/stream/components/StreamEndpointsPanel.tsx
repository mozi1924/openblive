import { useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, Check, ChevronDown, Copy, Server, Key } from "lucide-react";
import { useAppShell } from "../../../contexts/AppShellContext";
import { useI18n } from "../../../contexts/I18nContext";
import type { StreamInfo, StreamEndpoint } from "../../../types/studio";
import { writeClipboardText } from "../../../utils/clipboard";

type StreamEndpointsPanelProps = {
  rtmp: StreamInfo | null;
};

export function StreamEndpointsPanel({ rtmp }: StreamEndpointsPanelProps) {
  const { t } = useI18n();
  const { appendLog } = useAppShell();
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const timerRef = useRef<number | null>(null);

  const streamEndpoints = useMemo(() => buildStreamEndpoints(rtmp), [rtmp]);
  const primaryIndex = useMemo(
    () => findInitialEndpointIndex(rtmp, streamEndpoints),
    [rtmp, streamEndpoints],
  );
  const endpointLabels = useMemo(
    () => buildEndpointLabels(streamEndpoints),
    [streamEndpoints],
  );
  const [selectedIndex, setSelectedIndex] = useState<number>(primaryIndex);

  useEffect(() => {
    setSelectedIndex(clampEndpointIndex(primaryIndex, streamEndpoints.length));
    setCopiedKey(null);
  }, [primaryIndex, streamEndpoints.length, rtmp]);

  useEffect(
    () => () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
    },
    [],
  );

  if (!rtmp) {
    return null;
  }

  const safeIndex = clampEndpointIndex(selectedIndex, streamEndpoints.length);
  const activeEndpoint = streamEndpoints[safeIndex];
  const activeProtocolLower = (
    activeEndpoint?.protocol ||
    rtmp.primary_protocol ||
    "rtmp"
  )
    .trim()
    .toLowerCase();
  const activeProtocolLabel = activeProtocolLower.toUpperCase();
  const isActiveSrt =
    activeProtocolLower === "srt" || activeProtocolLower === "rtmpsrt";
  const activeFullUrl = activeEndpoint?.full_url?.trim() || "";

  const handleCopy = async (text: string, type: string) => {
    try {
      await writeClipboardText(text);
      setCopiedKey(type);
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
      timerRef.current = window.setTimeout(() => setCopiedKey(null), 2000);
    } catch {
      appendLog(t("ui.ctrl.copy_failed"), "error");
    }
  };

  return (
    <details className="stream-endpoints-disclosure group mt-3 w-full max-w-sm rounded-lg border border-emerald-500/20 bg-emerald-500/[0.03] text-left">
      <summary className="flex cursor-pointer items-center justify-between gap-2 px-2.5 py-2 select-none">
        <div className="flex items-center gap-1.5">
          <ChevronDown className="h-3.5 w-3.5 shrink-0 text-emerald-400/80 -rotate-90 transition-transform duration-200 group-open:rotate-0" />
          <span className="text-[9px] font-extrabold tracking-widest text-emerald-400 uppercase">
            {activeProtocolLabel}
          </span>
          {streamEndpoints.length > 1 && safeIndex === primaryIndex && (
            <span className="rounded border border-emerald-500/25 bg-emerald-500/12 px-1 py-0.2 text-[8px] font-bold text-emerald-300">
              {t("ui.stream.endpoint.primary")}
            </span>
          )}
        </div>
        <span className="rounded border border-emerald-500/20 bg-emerald-500/10 px-1.5 py-0.5 text-[9px] font-bold text-emerald-300">
          {t("ui.stream.ready")}
        </span>
      </summary>

      <div className="border-t border-emerald-500/15 px-2.5 pb-2.5 pt-2">
        {rtmp.srt_fallback_used && (
          <div className="mb-2 flex items-start gap-1.5 rounded border border-amber-500/25 bg-amber-500/10 px-2 py-1.5 text-[10px] leading-snug text-amber-300">
            <AlertTriangle className="mt-0.5 h-3 w-3 shrink-0 text-amber-400" />
            <span>{t("ui.stream.srt_fallback_notice")}</span>
          </div>
        )}

        {streamEndpoints.length > 1 && (
          <div className="mb-2 flex flex-wrap gap-1" role="tablist" aria-label="Stream endpoints">
            {streamEndpoints.map((endpoint, index) => {
              const isSelected = index === safeIndex;
              const isPrimary = index === primaryIndex;
              return (
                <button
                  key={`${endpoint.protocol}-${endpoint.addr}-${index}`}
                  type="button"
                  role="tab"
                  aria-selected={isSelected}
                  onClick={() => {
                    setSelectedIndex(index);
                    setCopiedKey(null);
                  }}
                  className={`inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[9px] font-bold transition-colors ${
                    isSelected
                      ? "border-emerald-400/50 bg-emerald-500/18 text-emerald-200"
                      : "border-white/8 bg-white/3 text-gray-400 hover:border-white/15 hover:text-gray-200"
                  }`}
                >
                  <span>{endpointLabels[index]}</span>
                  {isPrimary && (
                    <span className="text-[8px] text-emerald-400/90">
                      ({t("ui.stream.endpoint.primary")})
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        )}

        <div className="space-y-2">
          <div>
            <span className="text-[9px] font-bold uppercase tracking-wide text-gray-500">
              {t("ui.stream.addr")}
            </span>
            <div className="relative mt-1">
              <div className="flex h-8 items-center rounded-md border border-white/8 bg-[#05090a] px-2 pr-12 font-mono text-[10px] text-gray-300">
                <Server className="mr-1.5 h-3 w-3 shrink-0 text-gray-500" />
                <span className="truncate" title={activeEndpoint?.addr || ""}>
                  {truncateStreamValue(activeEndpoint?.addr || "") || t("ui.stream.unavailable")}
                </span>
              </div>
              <button
                type="button"
                onClick={() => void handleCopy(activeEndpoint?.addr || "", "server")}
                disabled={!activeEndpoint?.addr}
                title={t("ui.stream.copy")}
                className="absolute right-1 top-1 inline-flex h-6 w-6 items-center justify-center rounded border border-white/8 bg-white/6 text-gray-300 transition-all hover:bg-white/12 hover:text-white disabled:cursor-not-allowed disabled:opacity-45"
              >
                {copiedKey === "server" ? (
                  <Check className="h-3 w-3 text-emerald-400" />
                ) : (
                  <Copy className="h-3 w-3" />
                )}
              </button>
            </div>
          </div>
          <div>
            <span className="text-[9px] font-bold uppercase tracking-wide text-gray-500">
              {t("ui.stream.key")}
            </span>
            <div className="relative mt-1">
              <div className="flex h-8 items-center rounded-md border border-white/8 bg-[#05090a] px-2 pr-12 font-mono text-[10px] text-gray-300">
                <Key className="mr-1.5 h-3 w-3 shrink-0 text-gray-500" />
                <span className="truncate">
                  {maskStreamCode(activeEndpoint?.code || "") || t("ui.stream.unavailable")}
                </span>
              </div>
              <button
                type="button"
                onClick={() => void handleCopy(activeEndpoint?.code || "", "key")}
                disabled={!activeEndpoint?.code}
                title={t("ui.stream.copy")}
                className="absolute right-1 top-1 inline-flex h-6 w-6 items-center justify-center rounded border border-white/8 bg-white/6 text-gray-300 transition-all hover:bg-white/12 hover:text-white disabled:cursor-not-allowed disabled:opacity-45"
              >
                {copiedKey === "key" ? (
                  <Check className="h-3 w-3 text-emerald-400" />
                ) : (
                  <Copy className="h-3 w-3" />
                )}
              </button>
            </div>
          </div>
          {isActiveSrt && activeFullUrl && (
            <div>
              <span className="text-[9px] font-bold uppercase tracking-wide text-gray-500">
                {t("ui.stream.full_url")}
              </span>
              <div className="relative mt-1">
                <div className="flex h-8 items-center rounded-md border border-white/8 bg-[#05090a] px-2 pr-12 font-mono text-[10px] text-gray-300">
                  <Server className="mr-1.5 h-3 w-3 shrink-0 text-gray-500" />
                  <span className="truncate" title={activeFullUrl}>
                    {truncateStreamValue(activeFullUrl)}
                  </span>
                </div>
                <button
                  type="button"
                  onClick={() => void handleCopy(activeFullUrl, "full_url")}
                  title={t("ui.stream.copy")}
                  aria-label={t("ui.stream.full_url")}
                  className="absolute right-1 top-1 inline-flex h-6 w-6 items-center justify-center rounded border border-white/8 bg-white/6 text-gray-300 transition-all hover:bg-white/12 hover:text-white"
                >
                  {copiedKey === "full_url" ? (
                    <Check className="h-3 w-3 text-emerald-400" />
                  ) : (
                    <Copy className="h-3 w-3" />
                  )}
                </button>
              </div>
            </div>
          )}
        </div>
      </div>
    </details>
  );
}

function clampEndpointIndex(index: number, length: number): number {
  if (length <= 0) {
    return 0;
  }
  return Math.max(0, Math.min(index, length - 1));
}

function buildStreamEndpoints(rtmp: StreamInfo | null): StreamEndpoint[] {
  if (!rtmp) {
    return [];
  }
  if (rtmp.endpoints && rtmp.endpoints.length > 0) {
    return rtmp.endpoints;
  }

  if (rtmp.primary?.addr || rtmp.primary?.code) {
    return [rtmp.primary];
  }

  if (rtmp.rtmp1?.addr || rtmp.rtmp1?.code) {
    const protocol = (rtmp.primary_protocol || "rtmp").trim().toLowerCase() || "rtmp";
    return [
      {
        protocol,
        addr: rtmp.rtmp1?.addr || "",
        code: rtmp.rtmp1?.code || "",
        full_url: `${rtmp.rtmp1?.addr || ""}${rtmp.rtmp1?.code || ""}`,
      },
    ];
  }

  return [];
}

function findInitialEndpointIndex(rtmp: StreamInfo | null, endpoints: StreamEndpoint[]): number {
  if (!rtmp || endpoints.length === 0) {
    return 0;
  }

  if (rtmp.primary) {
    const primaryProto = rtmp.primary.protocol.trim().toLowerCase();
    const primaryAddr = rtmp.primary.addr;
    const primaryCode = rtmp.primary.code;
    const primaryMatch = endpoints.findIndex(
      (ep) =>
        ep.addr === primaryAddr &&
        ep.code === primaryCode &&
        ep.protocol.trim().toLowerCase() === primaryProto,
    );
    if (primaryMatch >= 0) {
      return primaryMatch;
    }
  }

  const targetProto = (rtmp.primary_protocol || "").trim().toLowerCase();
  const rtmp1Addr = rtmp.rtmp1?.addr || "";
  const rtmp1Code = rtmp.rtmp1?.code || "";

  if (rtmp1Addr || rtmp1Code) {
    if (targetProto) {
      const exactWithProto = endpoints.findIndex(
        (ep) =>
          ep.addr === rtmp1Addr &&
          ep.code === rtmp1Code &&
          ep.protocol.trim().toLowerCase() === targetProto,
      );
      if (exactWithProto >= 0) {
        return exactWithProto;
      }
    }
    const exactMatch = endpoints.findIndex(
      (ep) => ep.addr === rtmp1Addr && ep.code === rtmp1Code,
    );
    if (exactMatch >= 0) {
      return exactMatch;
    }
  }

  if (targetProto) {
    const protoMatch = endpoints.findIndex(
      (ep) => ep.protocol.trim().toLowerCase() === targetProto,
    );
    if (protoMatch >= 0) {
      return protoMatch;
    }
  }

  return 0;
}

function buildEndpointLabels(endpoints: StreamEndpoint[]): string[] {
  const counts = new Map<string, number>();
  for (const ep of endpoints) {
    const proto = (ep.protocol || "rtmp").trim().toUpperCase() || "RTMP";
    counts.set(proto, (counts.get(proto) || 0) + 1);
  }
  const seen = new Map<string, number>();
  return endpoints.map((ep) => {
    const proto = (ep.protocol || "rtmp").trim().toUpperCase() || "RTMP";
    if ((counts.get(proto) || 0) <= 1) {
      return proto;
    }
    const nextIdx = (seen.get(proto) || 0) + 1;
    seen.set(proto, nextIdx);
    return `${proto}-${nextIdx}`;
  });
}

function truncateStreamValue(value: string): string {
  if (!value) {
    return "";
  }
  if (value.length <= 28) {
    return value;
  }
  return `${value.slice(0, 16)}...${value.slice(-9)}`;
}

function maskStreamCode(code: string): string {
  if (!code) {
    return "";
  }
  return "•".repeat(Math.max(8, Math.min(14, code.length)));
}
