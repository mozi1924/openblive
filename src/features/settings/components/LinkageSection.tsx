import { Cpu, EyeOff, Server, Sliders, Terminal } from "lucide-react";
import {
  OptionCard,
  SETTINGS_INPUT_CLASS,
  SettingsSectionHeader,
} from "../../../components/ui/SettingsPrimitives";
import type { AppConfig } from "../../../types/studio";
import type { LocaleSetting } from "../../../utils/i18n";
import { t } from "../../../utils/i18n";

type LinkageSectionProps = {
  locale: LocaleSetting;
  appConfig: AppConfig;
  onChangeConfig: <K extends keyof AppConfig>(key: K, value: AppConfig[K]) => void;
};

const COMMAND_VARIABLES = ["{server}", "{stream_url}", "{stream_code}", "{protocol}"];

const PROTOCOL_OPTIONS = [
  ["rtmp", "ui.settings.stream.protocol_prefer.rtmp"],
  ["srt_fallback_rtmp", "ui.settings.stream.protocol_prefer.srt_fallback"],
  ["srt_only", "ui.settings.stream.protocol_prefer.srt_only"],
] as const;

export function LinkageSection({
  locale,
  appConfig,
  onChangeConfig,
}: LinkageSectionProps) {
  return (
    <>
      <section className="space-y-4.5 p-5">
        <SettingsSectionHeader
          icon={Cpu}
          iconClassName="text-bili-pink"
          title="DEVICE LINKAGE MODE"
          description={t(locale, "ui.settings.linkage.desc")}
        />

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <OptionCard
            layout="column"
            minHeightClass="min-h-36"
            active={appConfig.live_control_mode === "obs_ws"}
            accent="blue"
            icon={Cpu}
            title={<span className="font-mono">OBS WebSocket</span>}
            description={t(locale, "ui.settings.linkage.obs.desc")}
            onClick={() => onChangeConfig("live_control_mode", "obs_ws")}
          />
          <OptionCard
            layout="column"
            minHeightClass="min-h-36"
            active={appConfig.live_control_mode === "command"}
            accent="pink"
            icon={Terminal}
            title={t(locale, "ui.settings.linkage.command.title")}
            description={t(locale, "ui.settings.linkage.command.desc")}
            onClick={() => onChangeConfig("live_control_mode", "command")}
          />
          <OptionCard
            layout="column"
            minHeightClass="min-h-36"
            active={appConfig.live_control_mode === "none"}
            accent="amber"
            icon={Sliders}
            title={t(locale, "ui.settings.linkage.none.title")}
            description={t(locale, "ui.settings.linkage.none.desc")}
            onClick={() => onChangeConfig("live_control_mode", "none")}
          />
        </div>
      </section>

      {appConfig.live_control_mode === "obs_ws" && (
        <section className="space-y-4 border-t border-white/5 p-5">
          <SettingsSectionHeader
            icon={Server}
            title="OBS WEBSOCKET CONFIG"
            description={t(locale, "ui.settings.obs.desc")}
          />

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div className="space-y-1">
              <span className="text-[10px] font-bold tracking-wide text-gray-500 uppercase">
                {t(locale, "ui.settings.obs.server")}
              </span>
              <input
                className={SETTINGS_INPUT_CLASS}
                value={appConfig.obs_ws_url}
                onChange={(event) => onChangeConfig("obs_ws_url", event.target.value)}
                placeholder="ws://127.0.0.1:4455"
              />
            </div>

            <div className="space-y-1">
              <span className="text-[10px] font-bold tracking-wide text-gray-500 uppercase">
                {t(locale, "ui.settings.obs.password")}
              </span>
              <div className="relative">
                <input
                  className={`${SETTINGS_INPUT_CLASS} pr-10`}
                  type="password"
                  value={appConfig.obs_ws_password}
                  onChange={(event) => onChangeConfig("obs_ws_password", event.target.value)}
                  placeholder={t(locale, "ui.settings.obs.password.placeholder")}
                />
                <EyeOff className="absolute right-3.5 top-2.5 h-4 w-4 text-gray-600" />
              </div>
            </div>
          </div>
        </section>
      )}

      {appConfig.live_control_mode === "command" && (
        <section className="space-y-4 border-t border-white/5 p-5">
          <div>
            <SettingsSectionHeader
              icon={Terminal}
              iconClassName="text-bili-pink"
              title="SHELL COMMAND DEFINITION"
              description={t(locale, "ui.settings.command.desc")}
            />
            <div className="mt-2 flex flex-wrap gap-1.5">
              {COMMAND_VARIABLES.map((v) => (
                <span
                  key={v}
                  className="rounded border border-white/5 bg-white/2 px-1.5 py-0.5 text-[9px] font-mono font-bold text-gray-400 hover:text-white"
                >
                  {v}
                </span>
              ))}
            </div>
          </div>

          <div className="space-y-3.5">
            <div className="space-y-1">
              <span className="text-[10px] font-bold tracking-wide text-gray-500 uppercase">
                {t(locale, "ui.settings.command.start")}
              </span>
              <input
                className="w-full rounded-lg border border-white/8 bg-[#090b0f] px-3.5 py-2.5 text-xs font-mono text-gray-300 outline-none transition-all hover:border-white/12 focus:border-bili-pink/40"
                value={appConfig.on_live_start_command}
                onChange={(event) => onChangeConfig("on_live_start_command", event.target.value)}
                placeholder={t(locale, "ui.settings.command.start.placeholder")}
              />
            </div>

            <div className="space-y-1">
              <span className="text-[10px] font-bold tracking-wide text-gray-500 uppercase">
                {t(locale, "ui.settings.command.stop")}
              </span>
              <input
                className="w-full rounded-lg border border-white/8 bg-[#090b0f] px-3.5 py-2.5 text-xs font-mono text-gray-300 outline-none transition-all hover:border-white/12 focus:border-bili-pink/40"
                value={appConfig.on_live_stop_command}
                onChange={(event) => onChangeConfig("on_live_stop_command", event.target.value)}
                placeholder={t(locale, "ui.settings.command.stop.placeholder")}
              />
            </div>
          </div>
        </section>
      )}

      <section className="space-y-4 border-t border-white/5 p-5">
        <SettingsSectionHeader
          icon={Server}
          title="CUSTOM PUSH SERVER"
          description={t(locale, "ui.settings.stream.push_settings.desc")}
        />

        <div className="space-y-4">
          <OptionCard
            active={appConfig.force_custom_push_url}
            icon={Server}
            minHeightClass="w-full p-4"
            title={t(locale, "ui.settings.stream.force_custom_push")}
            description={t(locale, "ui.settings.stream.force_custom_push.desc")}
            onClick={() => onChangeConfig("force_custom_push_url", !appConfig.force_custom_push_url)}
          />

          {appConfig.force_custom_push_url && (
            <div className="space-y-1">
              <span className="text-[10px] font-bold tracking-wide text-gray-500 uppercase">
                {t(locale, "ui.settings.stream.custom_push_url")}
              </span>
              <input
                className={SETTINGS_INPUT_CLASS}
                value={appConfig.custom_push_url}
                onChange={(event) => onChangeConfig("custom_push_url", event.target.value)}
                placeholder="rtmp://live-push.bilivideo.com/live-bvc/"
              />
            </div>
          )}

          <div className="space-y-2 border-t border-white/5 pt-2">
            <div>
              <span className="block text-xs font-bold text-gray-200">
                {t(locale, "ui.settings.stream.protocol_prefer")}
              </span>
              <span className="mt-0.5 block text-[10px] font-medium text-gray-500">
                {t(locale, "ui.settings.stream.protocol_prefer.desc")}
              </span>
            </div>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
              {PROTOCOL_OPTIONS.map(([value, labelKey]) => {
                const active = (appConfig.prefer_stream_protocol || "rtmp") === value;
                return (
                  <button
                    key={value}
                    type="button"
                    onClick={() => onChangeConfig("prefer_stream_protocol", value)}
                    className={`rounded-lg border px-3 py-2 text-xs font-bold transition-all ${
                      active
                        ? "border-bili-blue/40 bg-bili-blue/10 text-bili-blue"
                        : "border-white/8 bg-white/2 text-gray-400 hover:border-white/15 hover:text-gray-200"
                    }`}
                  >
                    {t(locale, labelKey)}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </section>
    </>
  );
}
