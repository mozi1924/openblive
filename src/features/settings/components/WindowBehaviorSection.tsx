import { EyeOff, LogOut, Minimize2 } from "lucide-react";
import { OptionCard, SettingsSectionHeader } from "../../../components/ui/SettingsPrimitives";
import type { AppConfig } from "../../../types/studio";
import type { LocaleSetting } from "../../../utils/i18n";
import { t } from "../../../utils/i18n";

type WindowBehaviorSectionProps = {
  locale: LocaleSetting;
  appConfig: AppConfig;
  onChangeConfig: <K extends keyof AppConfig>(key: K, value: AppConfig[K]) => void;
};

export function WindowBehaviorSection({
  locale,
  appConfig,
  onChangeConfig,
}: WindowBehaviorSectionProps) {
  return (
    <section className="space-y-4.5 p-5">
      <SettingsSectionHeader
        icon={Minimize2}
        title="WINDOW BEHAVIOR"
        description={
          <>
            {t(locale, "ui.settings.window_behavior.desc_prefix")}
            {appConfig.has_tray
              ? t(locale, "ui.settings.window_behavior.tray_supported")
              : t(locale, "ui.settings.window_behavior.tray_unsupported")}
          </>
        }
      />

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <OptionCard
          active={appConfig.min_to_tray}
          icon={Minimize2}
          title={t(locale, "ui.settings.window_behavior.minimize.title")}
          description={t(locale, "ui.settings.window_behavior.minimize.desc")}
          onClick={() => onChangeConfig("min_to_tray", true)}
        />
        <OptionCard
          active={!appConfig.min_to_tray}
          activeIconClass="text-bili-pink"
          icon={LogOut}
          title={t(locale, "ui.settings.window_behavior.exit.title")}
          description={t(locale, "ui.settings.window_behavior.exit.desc")}
          onClick={() => onChangeConfig("min_to_tray", false)}
        />
      </div>

      {appConfig.is_macos && (
        <OptionCard
          active={appConfig.hide_dock_on_minimize}
          disabled={!appConfig.min_to_tray}
          icon={EyeOff}
          minHeightClass="w-full p-4"
          title={t(locale, "ui.settings.window_behavior.hide_dock.title")}
          description={t(locale, "ui.settings.window_behavior.hide_dock.desc")}
          onClick={() => onChangeConfig("hide_dock_on_minimize", !appConfig.hide_dock_on_minimize)}
        />
      )}
    </section>
  );
}
