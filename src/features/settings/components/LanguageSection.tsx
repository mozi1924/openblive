import { Globe } from "lucide-react";
import { useI18n } from "../../../contexts/I18nContext";
import { SettingsSectionHeader, SettingsSelectField } from "../../../components/ui/SettingsPrimitives";
import type { AppConfig } from "../../../types/studio";

type LanguageSectionProps = {
  appConfig: AppConfig;
  savingLocale: boolean;
  onChangeLocale: (locale: AppConfig["locale"]) => Promise<void>;
};

export function LanguageSection({
  appConfig,
  savingLocale,
  onChangeLocale,
}: LanguageSectionProps) {
  const { t } = useI18n();
  return (
    <section className="space-y-3.5 p-5">
      <SettingsSectionHeader icon={Globe} title="LANGUAGE SETTING" />
      <SettingsSelectField
        className="max-w-xs"
        value={appConfig.locale}
        disabled={savingLocale}
        onChange={(value) => void onChangeLocale((value as AppConfig["locale"]) || "auto")}
        options={[
          { value: "auto", label: t("ui.settings.locale.auto") },
          { value: "zh-CN", label: t("ui.settings.locale.zh") },
          { value: "en-US", label: t("ui.settings.locale.en") },
        ]}
      />
    </section>
  );
}
