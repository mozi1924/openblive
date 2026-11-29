import { Fragment, useState } from "react";
import { useI18n } from "../../../contexts/I18nContext";
import { ChevronDown, Globe, RefreshCw } from "lucide-react";
import { SETTINGS_INPUT_CLASS } from "../../../components/ui/SettingsPrimitives";
import type { AppConfig } from "../../../types/studio";

type AdvancedSettingsSectionProps = {
  appConfig: AppConfig;
  onChangeConfig: <K extends keyof AppConfig>(key: K, value: AppConfig[K]) => void;
  onGenerateHttpUserAgent: () => Promise<void>;
  onRefreshLiveClientVersion: () => Promise<void>;
  onResetAppBuvid: () => Promise<void>;
};

type AdvancedFieldKey =
  | "host_www"
  | "host_api"
  | "host_live_api"
  | "host_passport"
  | "host_live_web"
  | "cookie_domain"
  | "danmu_host"
  | "app_key"
  | "app_sec"
  | "http_user_agent"
  | "livehime_version_override"
  | "livehime_build_override"
  | "live_platform";

const ADVANCED_FIELDS: Array<{
  key: AdvancedFieldKey;
  labelKey: string;
  placeholder: string;
  fullWidth?: boolean;
  withGenerator?: boolean;
}> = [
  { key: "host_www", labelKey: "ui.settings.advanced.host_www", placeholder: "www.bilibili.com" },
  { key: "host_api", labelKey: "ui.settings.advanced.host_api", placeholder: "api.bilibili.com" },
  {
    key: "host_live_api",
    labelKey: "ui.settings.advanced.host_live_api",
    placeholder: "api.live.bilibili.com",
  },
  {
    key: "host_passport",
    labelKey: "ui.settings.advanced.host_passport",
    placeholder: "passport.bilibili.com",
  },
  {
    key: "host_live_web",
    labelKey: "ui.settings.advanced.host_live_web",
    placeholder: "live.bilibili.com",
  },
  {
    key: "cookie_domain",
    labelKey: "ui.settings.advanced.cookie_domain",
    placeholder: ".bilibili.com",
  },
  {
    key: "danmu_host",
    labelKey: "ui.settings.advanced.danmu_host",
    placeholder: "broadcastlv.chat.bilibili.com",
  },
  { key: "app_key", labelKey: "ui.settings.advanced.app_key", placeholder: "aae92bc66f3edfab" },
  {
    key: "app_sec",
    labelKey: "ui.settings.advanced.app_sec",
    placeholder: "af125a0d5279fd576c1b4418a3e8276d",
  },
  {
    key: "http_user_agent",
    labelKey: "ui.settings.advanced.http_user_agent",
    placeholder: "Mozilla/5.0 (...)",
    fullWidth: true,
    withGenerator: true,
  },
  {
    key: "livehime_version_override",
    labelKey: "ui.settings.advanced.livehime_version",
    placeholder: "8.7.0.11081",
  },
  {
    key: "livehime_build_override",
    labelKey: "ui.settings.advanced.livehime_build",
    placeholder: "11081",
  },
  {
    key: "live_platform",
    labelKey: "ui.settings.advanced.live_platform",
    placeholder: "pc_link / pc / android_link",
    fullWidth: true,
  },
];

export function AdvancedSettingsSection({
  appConfig,
  onChangeConfig,
  onGenerateHttpUserAgent,
  onRefreshLiveClientVersion,
  onResetAppBuvid,
}: AdvancedSettingsSectionProps) {
  const { t } = useI18n();
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [refreshingVersion, setRefreshingVersion] = useState(false);
  const [resettingBuvid, setResettingBuvid] = useState(false);

  const clearAdvancedConfig = () => {
    for (const field of ADVANCED_FIELDS) {
      onChangeConfig(field.key, "");
    }
    onChangeConfig("danmu_wss_port", 0);
  };

  const handleRefreshVersion = async () => {
    setRefreshingVersion(true);
    try {
      await onRefreshLiveClientVersion();
    } finally {
      setRefreshingVersion(false);
    }
  };

  const handleResetBuvid = async () => {
    setResettingBuvid(true);
    try {
      await onResetAppBuvid();
    } finally {
      setResettingBuvid(false);
    }
  };

  const danmuPortValue =
    appConfig.danmu_wss_port && appConfig.danmu_wss_port > 0
      ? String(appConfig.danmu_wss_port)
      : "";

  const currentLiveVersionLabel = appConfig.live_client_version
    ? `${appConfig.live_client_version} (build ${appConfig.live_client_build || 0})`
    : "-";

  return (
    <section className="bg-amber-500/[0.01] p-5">
      <button
        type="button"
        onClick={() => setShowAdvanced((prev) => !prev)}
        className="flex w-full items-center justify-between text-left"
      >
        <div className="flex items-center space-x-2">
          <Globe className="h-4 w-4 text-amber-300" />
          <span className="text-[10px] font-extrabold tracking-widest text-amber-200/90 uppercase">
            {t("ui.settings.advanced.title")}
          </span>
        </div>
        <ChevronDown
          className={`h-4 w-4 text-amber-200/80 transition-transform duration-200 ${
            showAdvanced ? "rotate-180" : ""
          }`}
        />
      </button>

      <p className="mt-1.5 text-xs font-medium text-gray-400">
        {t("ui.settings.advanced.desc")}
      </p>
      <div className="mt-3 flex justify-end">
        <button
          type="button"
          onClick={clearAdvancedConfig}
          className="rounded-lg border border-amber-300/25 px-3 py-1.5 text-[10px] font-semibold text-amber-100 transition-colors hover:border-amber-200/40 hover:bg-amber-200/10"
        >
          {t("ui.settings.advanced.clear")}
        </button>
      </div>

      {showAdvanced && (
        <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2">
          {ADVANCED_FIELDS.map((field) => {
            const inputNode = field.withGenerator ? (
              <div key={field.key} className="space-y-1 sm:col-span-2">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-[10px] font-bold tracking-wide text-gray-500 uppercase">
                    {t(field.labelKey)}
                  </span>
                  <button
                    type="button"
                    onClick={() => void onGenerateHttpUserAgent()}
                    className="rounded border border-white/10 px-2 py-0.5 text-[9px] font-semibold text-gray-300 transition-colors hover:border-white/20 hover:bg-white/8 hover:text-white"
                  >
                    {t("ui.settings.advanced.http_user_agent.generate")}
                  </button>
                </div>
                <input
                  className={SETTINGS_INPUT_CLASS}
                  value={appConfig[field.key]}
                  onChange={(event) => onChangeConfig(field.key, event.target.value)}
                  placeholder={field.placeholder}
                />
              </div>
            ) : (
              <label
                key={field.key}
                className={`space-y-1 ${field.fullWidth ? "sm:col-span-2" : ""}`}
              >
                <span className="text-[10px] font-bold tracking-wide text-gray-500 uppercase">
                  {t(field.labelKey)}
                </span>
                <input
                  className={SETTINGS_INPUT_CLASS}
                  value={appConfig[field.key]}
                  onChange={(event) => onChangeConfig(field.key, event.target.value)}
                  placeholder={field.placeholder}
                />
              </label>
            );

            if (field.key !== "danmu_host") {
              return inputNode;
            }

            return (
              <Fragment key={field.key}>
                {inputNode}
                <label className="space-y-1">
                  <span className="text-[10px] font-bold tracking-wide text-gray-500 uppercase">
                    {t("ui.settings.advanced.danmu_wss_port")}
                  </span>
                  <input
                    className={SETTINGS_INPUT_CLASS}
                    inputMode="numeric"
                    value={danmuPortValue}
                    onChange={(event) => {
                      const digits = event.target.value.replace(/[^\d]/g, "");
                      const parsed = digits ? Math.min(65535, Number.parseInt(digits, 10)) : 0;
                      onChangeConfig("danmu_wss_port", Number.isFinite(parsed) ? parsed : 0);
                    }}
                    placeholder="2245"
                  />
                </label>
              </Fragment>
            );
          })}

          <div className="space-y-2 rounded-lg border border-white/8 bg-white/[0.02] p-3 sm:col-span-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="min-w-0">
                <span className="block text-[10px] font-bold tracking-wide text-gray-500 uppercase">
                  {t("ui.settings.advanced.live_client_current")}
                </span>
                <span className="font-mono text-xs text-gray-300">{currentLiveVersionLabel}</span>
              </div>
              <button
                type="button"
                disabled={refreshingVersion}
                onClick={() => void handleRefreshVersion()}
                className="inline-flex items-center gap-1.5 rounded border border-white/10 px-2.5 py-1 text-[10px] font-semibold text-gray-300 transition-colors hover:border-white/20 hover:bg-white/8 hover:text-white disabled:cursor-not-allowed disabled:opacity-50"
              >
                <RefreshCw className={`h-3 w-3 ${refreshingVersion ? "animate-spin" : ""}`} />
                {t("ui.settings.advanced.live_client_refresh")}
              </button>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-white/5 pt-2">
              <div className="min-w-0 flex-1">
                <span className="block text-[10px] font-bold tracking-wide text-gray-500 uppercase">
                  {t("ui.settings.advanced.app_buvid")}
                </span>
                <span
                  className="block truncate font-mono text-[11px] text-gray-400"
                  title={appConfig.app_buvid || ""}
                >
                  {appConfig.app_buvid || "-"}
                </span>
              </div>
              <button
                type="button"
                disabled={resettingBuvid}
                onClick={() => void handleResetBuvid()}
                className="inline-flex items-center gap-1.5 rounded border border-amber-300/20 px-2.5 py-1 text-[10px] font-semibold text-amber-200/90 transition-colors hover:border-amber-200/40 hover:bg-amber-200/10 disabled:cursor-not-allowed disabled:opacity-50"
              >
                <RefreshCw className={`h-3 w-3 ${resettingBuvid ? "animate-spin" : ""}`} />
                {t("ui.settings.advanced.app_buvid.reset")}
              </button>
            </div>
          </div>

          <p className="text-[10px] font-medium leading-relaxed text-gray-500 sm:col-span-2">
            {t("ui.settings.advanced.hint")}
          </p>
        </div>
      )}
    </section>
  );
}
