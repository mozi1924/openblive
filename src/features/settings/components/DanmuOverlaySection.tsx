import { Eye, EyeOff, Filter, Heart, PanelTop, Shield, Sparkles, UserX } from "lucide-react";
import {
  OptionCard,
  SettingsRangeCard,
  SettingsSectionHeader,
} from "../../../components/ui/SettingsPrimitives";
import type { AppConfig } from "../../../types/studio";
import type { LocaleSetting } from "../../../utils/i18n";
import { t } from "../../../utils/i18n";

type DanmuOverlaySectionProps = {
  locale: LocaleSetting;
  appConfig: AppConfig;
  onChangeConfig: <K extends keyof AppConfig>(key: K, value: AppConfig[K]) => void;
};

const FILTER_OPTIONS = [
  {
    key: "filter_entry_effect",
    icon: Sparkles,
    titleKey: "ui.settings.filter.entry_effect.title",
    descKey: "ui.settings.filter.entry_effect.desc",
  },
  {
    key: "filter_guard_status",
    icon: Shield,
    titleKey: "ui.settings.filter.guard_status.title",
    descKey: "ui.settings.filter.guard_status.desc",
  },
  {
    key: "filter_enter_msg",
    icon: UserX,
    titleKey: "ui.settings.filter.enter_msg.title",
    descKey: "ui.settings.filter.enter_msg.desc",
  },
  {
    key: "filter_follow_share_msg",
    icon: Heart,
    titleKey: "ui.settings.filter.follow_share_msg.title",
    descKey: "ui.settings.filter.follow_share_msg.desc",
  },
] as const;

export function DanmuOverlaySection({
  locale,
  appConfig,
  onChangeConfig,
}: DanmuOverlaySectionProps) {
  return (
    <section className="space-y-4.5 p-5">
      <SettingsSectionHeader
        icon={PanelTop}
        iconClassName="text-bili-pink"
        title="DANMU OVERLAY"
        description={t(locale, "ui.settings.overlay.desc")}
      />

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <OptionCard
          active={appConfig.danmu_overlay_enabled}
          accent="pink"
          icon={Eye}
          title={t(locale, "ui.settings.overlay.enable")}
          description={t(locale, "ui.settings.overlay.enable_desc")}
          onClick={() => onChangeConfig("danmu_overlay_enabled", true)}
        />
        <OptionCard
          active={!appConfig.danmu_overlay_enabled}
          accent="pink"
          icon={EyeOff}
          title={t(locale, "ui.settings.overlay.disable")}
          description={t(locale, "ui.settings.overlay.disable_desc")}
          onClick={() => onChangeConfig("danmu_overlay_enabled", false)}
        />
      </div>

      <SettingsRangeCard
        accent="pink"
        title={t(locale, "ui.settings.overlay.opacity")}
        description={t(locale, "ui.settings.overlay.opacity_desc")}
        valueLabel={`${appConfig.danmu_overlay_opacity}%`}
        min={40}
        max={100}
        step={5}
        value={appConfig.danmu_overlay_opacity}
        onChange={(value) => onChangeConfig("danmu_overlay_opacity", value)}
      />

      <div className="space-y-3 border-t border-white/6 pt-4">
        <SettingsSectionHeader
          icon={Filter}
          iconClassName="text-emerald-400"
          title="MESSAGE FILTERING"
          description={t(locale, "ui.settings.filter.desc")}
        />

        <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          {FILTER_OPTIONS.map((item) => {
            const active = appConfig[item.key];
            return (
              <OptionCard
                key={item.key}
                active={active}
                accent="emerald"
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
      </div>
    </section>
  );
}
