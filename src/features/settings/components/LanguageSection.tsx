import { Globe } from "lucide-react";
import { SettingsSectionHeader, SettingsSelectField } from "../../../components/ui/SettingsPrimitives";
import type { AppConfig } from "../../../types/studio";
import type { LocaleSetting } from "../../../utils/i18n";
import { t } from "../../../utils/i18n";

type LanguageSectionProps = {
  locale: LocaleSetting;
  appConfig: AppConfig;
  savingLocale: boolean;
  onChangeLocale: (locale: AppConfig["locale"]) => Promise<void>;
};

export function LanguageSection({
  locale,
  appConfig,
  savingLocale,
  onChangeLocale,
}: LanguageSectionProps) {
  return (
    <section className="space-y-3.5 p-5">
      <SettingsSectionHeader icon={Globe} title="LANGUAGE SETTING" />
      <SettingsSelectField
        className="max-w-xs"
        value={appConfig.locale}
        disabled={savingLocale}
        onChange={(value) => void onChangeLocale((value as AppConfig["locale"]) || "auto")}
        options={[
          { value: "auto", label: t(locale, "ui.settings.locale.auto") },
          { value: "zh-CN", label: t(locale, "ui.settings.locale.zh") },
          { value: "en-US", label: t(locale, "ui.settings.locale.en") },
        ]}
      />
    </section>
  );
}
