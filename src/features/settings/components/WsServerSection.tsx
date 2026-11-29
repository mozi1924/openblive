import { Eye, EyeOff, Server } from "lucide-react";
import {
  OptionCard,
  SETTINGS_INPUT_CLASS,
  SettingsSectionHeader,
} from "../../../components/ui/SettingsPrimitives";
import type { AppConfig } from "../../../types/studio";
import type { LocaleSetting } from "../../../utils/i18n";
import { t } from "../../../utils/i18n";

type WsServerSectionProps = {
  locale: LocaleSetting;
  appConfig: AppConfig;
  onChangeConfig: <K extends keyof AppConfig>(key: K, value: AppConfig[K]) => void;
};

export function WsServerSection({
  locale,
  appConfig,
  onChangeConfig,
}: WsServerSectionProps) {
  return (
    <section className="space-y-4.5 p-5">
      <SettingsSectionHeader
        icon={Server}
        title="EXTERNAL WS SERVER"
        description={t(locale, "ui.settings.ws_server.desc")}
      />

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <OptionCard
          active={appConfig.ws_server_enabled}
          icon={Eye}
          title={t(locale, "ui.settings.ws_server.enable")}
          description={t(locale, "ui.settings.ws_server.enable_desc")}
          onClick={() => onChangeConfig("ws_server_enabled", true)}
        />
        <OptionCard
          active={!appConfig.ws_server_enabled}
          icon={EyeOff}
          title={t(locale, "ui.settings.ws_server.disable")}
          description={t(locale, "ui.settings.ws_server.disable_desc")}
          onClick={() => onChangeConfig("ws_server_enabled", false)}
        />
      </div>

      <label className="flex flex-col gap-2 text-xs text-gray-300">
        <span>{t(locale, "ui.settings.ws_server.listen_addr")}</span>
        <input
          className={SETTINGS_INPUT_CLASS}
          value={appConfig.ws_server_listen_addr}
          onChange={(event) => onChangeConfig("ws_server_listen_addr", event.target.value)}
          placeholder="127.0.0.1:12450"
        />
      </label>

      <label className="flex flex-col gap-2 text-xs text-gray-300">
        <span>{t(locale, "ui.settings.ws_server.auth_token")}</span>
        <input
          className={SETTINGS_INPUT_CLASS}
          value={appConfig.ws_server_auth_token}
          onChange={(event) => onChangeConfig("ws_server_auth_token", event.target.value)}
          placeholder={t(locale, "ui.settings.ws_server.auth_token.placeholder")}
        />
      </label>

      <OptionCard
        active={appConfig.ws_server_bypass_token_for_loopback}
        icon={Server}
        minHeightClass="w-full p-4"
        title={t(locale, "ui.settings.ws_server.bypass_loopback")}
        description={t(locale, "ui.settings.ws_server.bypass_loopback_desc")}
        onClick={() =>
          onChangeConfig(
            "ws_server_bypass_token_for_loopback",
            !appConfig.ws_server_bypass_token_for_loopback,
          )
        }
      />
    </section>
  );
}
