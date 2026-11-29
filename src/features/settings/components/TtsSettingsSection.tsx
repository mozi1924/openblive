import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  AudioLines,
  Filter,
  Gift,
  MessageSquare,
  Mic,
  Play,
  Shield,
  Sliders,
  Sparkles,
  Square,
  UserCheck,
  Volume2,
  VolumeX,
  Zap,
} from "lucide-react";
import {
  OptionCard,
  SETTINGS_INPUT_CLASS,
  SettingsRangeCard,
  SettingsSectionHeader,
  SettingsSelectField,
} from "../../../components/ui/SettingsPrimitives";
import {
  DEFAULT_TTS_DEVICE,
  DEFAULT_TTS_PITCH,
  DEFAULT_TTS_RATE,
  DEFAULT_TTS_VOICE,
  DEFAULT_TTS_VOLUME,
} from "../../../constants/tts";
import { useTauriEvent } from "../../../hooks/useTauriEvent";
import { studioApi } from "../../../services/studioApi";
import type { AppConfig, TtsPlaybackEvent, TtsVoice } from "../../../types/studio";
import type { LocaleSetting } from "../../../utils/i18n";
import { t } from "../../../utils/i18n";

type TtsSettingsSectionProps = {
  locale: LocaleSetting;
  appConfig: AppConfig;
  onChangeConfig: <K extends keyof AppConfig>(key: K, value: AppConfig[K]) => void;
};

const RATE_VALUES = ["-50%", "-25%", "-10%", "+0%", "+10%", "+25%", "+50%", "+100%"];
const PITCH_VALUES = ["-10Hz", "-5Hz", "+0Hz", "+5Hz", "+10Hz"];

const TTS_CATEGORY_OPTIONS = [
  {
    key: "tts_read_danmu",
    defaultValue: true,
    icon: MessageSquare,
    labelKey: "ui.settings.tts.category.danmu",
  },
  {
    key: "tts_read_gift",
    defaultValue: true,
    icon: Gift,
    labelKey: "ui.settings.tts.category.gift",
  },
  {
    key: "tts_read_superchat",
    defaultValue: true,
    icon: Sparkles,
    labelKey: "ui.settings.tts.category.superchat",
  },
  {
    key: "tts_read_interact",
    defaultValue: false,
    icon: UserCheck,
    labelKey: "ui.settings.tts.category.interact",
  },
] as const;

const TTS_PRIORITY_OPTIONS = [
  {
    key: "tts_priority_guard",
    icon: Shield,
    titleKey: "ui.settings.tts.priority.guard",
    descKey: "ui.settings.tts.priority.guard_desc",
  },
  {
    key: "tts_priority_gift",
    icon: Gift,
    titleKey: "ui.settings.tts.priority.gift",
    descKey: "ui.settings.tts.priority.gift_desc",
  },
  {
    key: "tts_priority_superchat",
    icon: Sparkles,
    titleKey: "ui.settings.tts.priority.superchat",
    descKey: "ui.settings.tts.priority.superchat_desc",
  },
  {
    key: "tts_priority_high_rank",
    icon: UserCheck,
    titleKey: "ui.settings.tts.priority.high_rank",
    descKey: "ui.settings.tts.priority.high_rank_desc",
  },
] as const;

export function TtsSettingsSection({
  locale,
  appConfig,
  onChangeConfig,
}: TtsSettingsSectionProps) {
  const [voices, setVoices] = useState<TtsVoice[]>([]);
  const [devices, setDevices] = useState<string[]>([]);
  const [playing, setPlaying] = useState(false);
  const [testText, setTestText] = useState(() => t(locale, "ui.settings.tts.test.placeholder"));

  const loadData = useCallback(async () => {
    try {
      const [voicesRes, devicesRes] = await Promise.all([
        studioApi.getTtsVoices().catch(() => null),
        studioApi.getAudioOutputDevices().catch(() => null),
      ]);
      if (voicesRes?.data?.voices) {
        setVoices(voicesRes.data.voices);
      }
      if (devicesRes?.data?.devices) {
        setDevices(devicesRes.data.devices);
      }
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  // Reflect backend playback state: the test button turns into "playing"
  // only after the backend actually started a test speech, and reverts when
  // the speech finishes naturally or is stopped.
  useTauriEvent(studioApi.listenTtsPlayback, (event: TtsPlaybackEvent) => {
    setPlaying(event.playing ? event.source === "test" : false);
  });

  const handlePlayTest = async () => {
    try {
      await studioApi.testTtsSpeech(testText.trim() || t(locale, "ui.settings.tts.test.placeholder"));
    } catch {
      // ignore
    }
  };

  const handleStopTest = async () => {
    setPlaying(false);
    try {
      await studioApi.stopTtsSpeech();
    } catch {
      // ignore
    }
  };

  const voiceOptions =
    voices.length > 0
      ? voices.map((voice) => ({ value: voice.short_name, label: voice.friendly_name }))
      : [{ value: DEFAULT_TTS_VOICE, label: DEFAULT_TTS_VOICE }];

  const deviceOptions = devices.map((device) => ({
    value: device,
    label: device === "default" ? t(locale, "ui.settings.tts.device.default") : device,
  }));

  const rateOptions = RATE_VALUES.map((value) => ({
    value,
    label: value === "+0%" ? t(locale, "ui.settings.tts.rate.normal") : value,
  }));

  const pitchOptions = PITCH_VALUES.map((value) => ({
    value,
    label: value === "+0Hz" ? t(locale, "ui.settings.tts.pitch.normal") : value,
  }));

  const priorityEnabled = appConfig.tts_priority_queue_enabled ?? true;

  return (
    <section className="space-y-4.5 p-5">
      <SettingsSectionHeader
        icon={Volume2}
        title="TTS READOUT SETTINGS"
        description={t(locale, "ui.settings.tts.desc")}
      />

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <OptionCard
          active={appConfig.tts_enabled}
          icon={Volume2}
          title={t(locale, "ui.settings.tts.enable")}
          description={t(locale, "ui.settings.tts.enable_desc")}
          onClick={() => onChangeConfig("tts_enabled", true)}
        />
        <OptionCard
          active={!appConfig.tts_enabled}
          icon={VolumeX}
          title={t(locale, "ui.settings.tts.disable")}
          description={t(locale, "ui.settings.tts.disable_desc")}
          onClick={() => onChangeConfig("tts_enabled", false)}
        />
      </div>

      {appConfig.tts_enabled && (
        <div className="space-y-4 pt-2">
          <div className="space-y-3 rounded-xl border border-white/6 bg-white/[0.02] p-4">
            <label className="flex flex-col gap-2">
              <span className="flex items-center gap-1.5 text-[10px] font-bold tracking-wide text-gray-400 uppercase">
                <Play className="h-3.5 w-3.5 text-bili-blue" />
                {t(locale, "ui.settings.tts.test.text")}
              </span>
              <input
                className={SETTINGS_INPUT_CLASS}
                value={testText}
                onChange={(event) => setTestText(event.target.value)}
                placeholder={t(locale, "ui.settings.tts.test.placeholder")}
              />
            </label>
            <div className="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
              <p className="text-[10px] font-medium text-gray-500">
                {t(locale, "ui.settings.tts.test.desc")}
              </p>
              <button
                type="button"
                onClick={() => void (playing ? handleStopTest() : handlePlayTest())}
                className={`flex h-9 min-w-[110px] items-center justify-center rounded-lg border px-4 text-xs font-bold transition-all active:scale-95 ${
                  playing
                    ? "border-red-500/40 bg-red-500/15 text-red-400 hover:bg-red-500/25"
                    : "border-bili-blue/30 bg-bili-blue/10 text-bili-blue hover:bg-bili-blue/20"
                }`}
              >
                {playing ? (
                  <Square className="mr-1.5 h-3 w-3 shrink-0 fill-current" />
                ) : (
                  <Play className="mr-1.5 h-3.5 w-3.5 shrink-0 fill-current" />
                )}
                {playing ? t(locale, "ui.settings.tts.test.stop") : t(locale, "ui.settings.tts.test.play")}
              </button>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <SettingsSelectField
              label={t(locale, "ui.settings.tts.voice")}
              icon={Mic}
              iconClassName="text-bili-blue"
              value={appConfig.tts_voice || DEFAULT_TTS_VOICE}
              onChange={(value) => onChangeConfig("tts_voice", value)}
              options={voiceOptions}
            />
            <SettingsSelectField
              label={t(locale, "ui.settings.tts.device")}
              icon={AudioLines}
              iconClassName="text-purple-400"
              value={appConfig.tts_device || DEFAULT_TTS_DEVICE}
              onChange={(value) => onChangeConfig("tts_device", value)}
              options={deviceOptions}
            />
            <SettingsSelectField
              label={t(locale, "ui.settings.tts.rate")}
              icon={Sliders}
              iconClassName="text-amber-400"
              value={appConfig.tts_rate || DEFAULT_TTS_RATE}
              onChange={(value) => onChangeConfig("tts_rate", value)}
              options={rateOptions}
            />
            <SettingsSelectField
              label={t(locale, "ui.settings.tts.pitch")}
              icon={Sliders}
              iconClassName="text-bili-pink"
              value={appConfig.tts_pitch || DEFAULT_TTS_PITCH}
              onChange={(value) => onChangeConfig("tts_pitch", value)}
              options={pitchOptions}
            />
          </div>

          <SettingsRangeCard
            accent="blue"
            title={t(locale, "ui.settings.tts.volume")}
            description={t(locale, "ui.settings.tts.volume_desc")}
            valueLabel={`${appConfig.tts_volume ?? DEFAULT_TTS_VOLUME}%`}
            min={0}
            max={100}
            step={5}
            value={appConfig.tts_volume ?? DEFAULT_TTS_VOLUME}
            onChange={(value) => onChangeConfig("tts_volume", value)}
          />

          <div className="space-y-3 border-t border-white/6 pt-4">
            <SettingsSectionHeader
              icon={Filter}
              iconClassName="text-emerald-400"
              title={t(locale, "ui.settings.tts.category.title")}
            />

            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
              {TTS_CATEGORY_OPTIONS.map((item) => {
                const Icon = item.icon;
                const active = appConfig[item.key] ?? item.defaultValue;
                return (
                  <button
                    key={item.key}
                    type="button"
                    onClick={() => onChangeConfig(item.key, !active)}
                    className={`flex items-center gap-3 rounded-xl border p-3.5 text-left transition-all duration-200 ${
                      active
                        ? "border-emerald-500/35 bg-emerald-500/8 text-white"
                        : "border-white/5 bg-white/2 text-gray-400 hover:border-white/10 hover:bg-white/4"
                    }`}
                  >
                    <Icon
                      className={`h-4 w-4 shrink-0 ${
                        active ? "text-emerald-400" : "text-gray-500"
                      }`}
                    />
                    <span className="text-xs font-bold text-gray-200">
                      {t(locale, item.labelKey)}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="space-y-3 border-t border-white/6 pt-4">
            <SettingsSectionHeader
              icon={Zap}
              iconClassName="text-amber-400"
              title={t(locale, "ui.settings.tts.priority.title")}
              description={t(locale, "ui.settings.tts.priority.desc")}
            />

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <OptionCard
                active={priorityEnabled}
                accent="amber"
                icon={Zap}
                title={t(locale, "ui.settings.tts.priority.enable")}
                description={t(locale, "ui.settings.tts.priority.enable_desc")}
                onClick={() => onChangeConfig("tts_priority_queue_enabled", true)}
              />
              <OptionCard
                active={!priorityEnabled}
                accent="amber"
                icon={Zap}
                title={t(locale, "ui.settings.tts.priority.disable")}
                description={t(locale, "ui.settings.tts.priority.disable_desc")}
                onClick={() => onChangeConfig("tts_priority_queue_enabled", false)}
              />
            </div>

            {priorityEnabled ? (
              <div className="grid grid-cols-1 gap-2.5 pt-1 sm:grid-cols-2">
                {TTS_PRIORITY_OPTIONS.map((item) => {
                  const active = appConfig[item.key] ?? true;
                  return (
                    <OptionCard
                      key={item.key}
                      active={active}
                      accent="amber"
                      icon={item.icon}
                      iconSizeClass="h-4 w-4"
                      minHeightClass=""
                      title={t(locale, item.titleKey)}
                      description={t(locale, item.descKey)}
                      onClick={() => onChangeConfig(item.key, !active)}
                    />
                  );
                })}
              </div>
            ) : null}
          </div>

          <div className="space-y-3 border-t border-white/6 pt-4">
            <SettingsSectionHeader
              icon={Activity}
              iconClassName="text-sky-400"
              title={t(locale, "ui.settings.tts.auto_mode.title")}
              description={t(locale, "ui.settings.tts.auto_mode.desc")}
            />

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <OptionCard
                active={appConfig.tts_auto_priority_mode}
                accent="sky"
                icon={Activity}
                title={t(locale, "ui.settings.tts.auto_mode.enable")}
                description={t(locale, "ui.settings.tts.auto_mode.enable_desc")}
                onClick={() => onChangeConfig("tts_auto_priority_mode", true)}
              />
              <OptionCard
                active={!appConfig.tts_auto_priority_mode}
                accent="sky"
                icon={Activity}
                title={t(locale, "ui.settings.tts.auto_mode.disable")}
                description={t(locale, "ui.settings.tts.auto_mode.disable_desc")}
                onClick={() => onChangeConfig("tts_auto_priority_mode", false)}
              />
            </div>

            {appConfig.tts_auto_priority_mode ? (
              <SettingsRangeCard
                accent="sky"
                title={t(locale, "ui.settings.tts.auto_mode.threshold")}
                description={t(locale, "ui.settings.tts.auto_mode.threshold_desc")}
                valueLabel={`${appConfig.tts_high_freq_threshold ?? 3} ${t(locale, "ui.settings.tts.auto_mode.unit")}`}
                min={1}
                max={10}
                step={1}
                value={appConfig.tts_high_freq_threshold ?? 3}
                onChange={(value) => onChangeConfig("tts_high_freq_threshold", value)}
              />
            ) : null}
          </div>
        </div>
      )}
    </section>
  );
}
