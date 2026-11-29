import {
  createContext,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import {
  resolveBackendMessage as resolveBackendMessageWithLocale,
  t as translate,
  tf as translateFormatted,
  type LocaleSetting,
} from "../utils/i18n";

type I18nHelpers = {
  locale: LocaleSetting;
  t: (key: string) => string;
  tf: (key: string, params: Record<string, string | number>) => string;
  resolveBackendMessage: (raw: string) => string;
};

const LocaleContext = createContext<LocaleSetting>("auto");
const SetLocaleContext = createContext<(locale: LocaleSetting) => void>(() => undefined);

export function I18nProvider({
  locale: controlledLocale,
  children,
}: {
  locale?: LocaleSetting;
  children: ReactNode;
}) {
  const [internalLocale, setInternalLocale] = useState<LocaleSetting>("auto");
  const effectiveLocale = controlledLocale ?? internalLocale;

  return (
    <SetLocaleContext.Provider value={setInternalLocale}>
      <LocaleContext.Provider value={effectiveLocale}>
        {children}
      </LocaleContext.Provider>
    </SetLocaleContext.Provider>
  );
}

export function useLocale(): LocaleSetting {
  return useContext(LocaleContext);
}

export function useSetLocale(): (locale: LocaleSetting) => void {
  return useContext(SetLocaleContext);
}

export function useI18n(): I18nHelpers {
  const locale = useLocale();
  return useMemo(
    () => ({
      locale,
      t: (key: string) => translate(locale, key),
      tf: (key: string, params: Record<string, string | number>) =>
        translateFormatted(locale, key, params),
      resolveBackendMessage: (raw: string) =>
        resolveBackendMessageWithLocale(raw, locale),
    }),
    [locale],
  );
}
