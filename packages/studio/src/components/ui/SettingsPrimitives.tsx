import type { ReactNode } from "react";
import { ChevronDown, type LucideIcon } from "lucide-react";

export const SETTINGS_INPUT_CLASS =
  "w-full rounded-lg border border-white/8 bg-[#090b0f] px-3.5 py-2.5 text-xs text-white outline-none transition-all hover:border-white/12 focus:border-bili-blue/40";

export const SETTINGS_SELECT_CLASS =
  "h-10 w-full appearance-none rounded-lg border border-white/8 bg-[#0b111c] px-3.5 pr-9 text-xs text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.03)] transition-all hover:border-white/12 focus:border-bili-blue/40 focus:outline-none cursor-pointer";

export type SettingsAccent = "blue" | "pink" | "amber" | "emerald" | "sky";

const OPTION_ACCENT_STYLES: Record<SettingsAccent, { card: string; icon: string }> = {
  blue: { card: "border-bili-blue/35 bg-bili-blue/5 text-white", icon: "text-bili-blue" },
  pink: { card: "border-bili-pink/35 bg-bili-pink/5 text-white", icon: "text-bili-pink" },
  amber: { card: "border-amber-500/35 bg-amber-500/8 text-white", icon: "text-amber-400" },
  emerald: { card: "border-emerald-500/35 bg-emerald-500/8 text-white", icon: "text-emerald-400" },
  sky: { card: "border-sky-500/35 bg-sky-500/8 text-white", icon: "text-sky-400" },
};

const RANGE_ACCENT_STYLES: Record<"pink" | "blue" | "sky", { badge: string; slider: string }> = {
  pink: {
    badge: "border-bili-pink/15 bg-bili-pink/10 text-bili-pink",
    slider: "accent-[#ff6699]",
  },
  blue: {
    badge: "border-bili-blue/15 bg-bili-blue/10 text-bili-blue",
    slider: "accent-bili-blue",
  },
  sky: {
    badge: "border-sky-500/20 bg-sky-500/10 text-sky-400",
    slider: "accent-sky-400",
  },
};

export function SettingsSectionHeader({
  icon: Icon,
  iconClassName = "text-bili-blue",
  title,
  description,
}: {
  icon: LucideIcon;
  iconClassName?: string;
  title: ReactNode;
  description?: ReactNode;
}) {
  return (
    <div>
      <div className="flex items-center space-x-2">
        <Icon className={`h-4 w-4 ${iconClassName}`} />
        <span className="text-[10px] font-extrabold tracking-widest text-gray-400 uppercase">
          {title}
        </span>
      </div>
      {description ? (
        <p className="mt-1 text-xs font-medium text-gray-500">{description}</p>
      ) : null}
    </div>
  );
}

export function OptionCard({
  active,
  accent = "blue",
  activeIconClass,
  icon: Icon,
  iconSizeClass = "h-5 w-5",
  title,
  description,
  onClick,
  disabled = false,
  layout = "row",
  minHeightClass = "min-h-20",
  className = "",
}: {
  active: boolean;
  accent?: SettingsAccent;
  activeIconClass?: string;
  icon: LucideIcon;
  iconSizeClass?: string;
  title: ReactNode;
  description?: ReactNode;
  onClick: () => void;
  disabled?: boolean;
  layout?: "row" | "column";
  minHeightClass?: string;
  className?: string;
}) {
  const accentStyle = OPTION_ACCENT_STYLES[accent];
  const stateClass = active
    ? accentStyle.card
    : "border-white/5 bg-white/2 text-gray-400 hover:border-white/10 hover:bg-white/4";
  const resolvedIconColor = active ? (activeIconClass ?? accentStyle.icon) : "text-gray-500";

  if (layout === "column") {
    return (
      <button
        type="button"
        onClick={onClick}
        disabled={disabled}
        className={`flex ${minHeightClass} flex-col items-start rounded-xl border p-4 text-left transition-all duration-200 ${stateClass} ${
          disabled ? "cursor-not-allowed opacity-50" : ""
        } ${className}`}
      >
        <div className="flex items-center space-x-2">
          <Icon className={`h-4 w-4 ${resolvedIconColor}`} />
          <span className="text-xs font-bold text-gray-200">{title}</span>
        </div>
        {description ? (
          <span className="mt-2 text-[10px] font-medium leading-relaxed text-gray-500">
            {description}
          </span>
        ) : null}
      </button>
    );
  }

  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className={`flex ${minHeightClass} items-start rounded-xl border p-3.5 text-left transition-all duration-200 ${stateClass} ${
        disabled ? "cursor-not-allowed opacity-50" : ""
      } ${className}`}
    >
      <Icon className={`mr-3 mt-0.5 shrink-0 ${iconSizeClass} ${resolvedIconColor}`} />
      <div>
        <span className="block text-xs font-bold text-gray-200">{title}</span>
        {description ? (
          <span className="mt-1 block text-[10px] font-medium leading-normal text-gray-500">
            {description}
          </span>
        ) : null}
      </div>
    </button>
  );
}

export function SettingsSelectField({
  label,
  icon: Icon,
  iconClassName = "text-bili-blue",
  value,
  disabled = false,
  onChange,
  options,
  className = "",
}: {
  label?: ReactNode;
  icon?: LucideIcon;
  iconClassName?: string;
  value: string;
  disabled?: boolean;
  onChange: (value: string) => void;
  options: Array<{ value: string; label: string }>;
  className?: string;
}) {
  return (
    <div className={`space-y-1 ${className}`}>
      {label ? (
        <label className="flex items-center gap-1.5 text-[10px] font-bold tracking-wide text-gray-400 uppercase">
          {Icon ? <Icon className={`h-3.5 w-3.5 ${iconClassName}`} /> : null}
          {label}
        </label>
      ) : null}
      <div className="relative">
        <select
          className={SETTINGS_SELECT_CLASS}
          value={value}
          disabled={disabled}
          onChange={(event) => onChange(event.target.value)}
        >
          {options.map((opt) => (
            <option key={opt.value} value={opt.value} className="bg-[#090b0f]">
              {opt.label}
            </option>
          ))}
        </select>
        <ChevronDown className="pointer-events-none absolute right-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-500" />
      </div>
    </div>
  );
}

export function SettingsRangeCard({
  title,
  description,
  valueLabel,
  accent = "blue",
  min,
  max,
  step = 1,
  value,
  onChange,
}: {
  title: ReactNode;
  description: ReactNode;
  valueLabel: ReactNode;
  accent?: "pink" | "blue" | "sky";
  min: number;
  max: number;
  step?: number;
  value: number;
  onChange: (value: number) => void;
}) {
  const styles = RANGE_ACCENT_STYLES[accent];
  return (
    <div className="rounded-xl border border-white/6 bg-white/[0.02] px-4 py-4">
      <div className="flex items-center justify-between gap-4">
        <div>
          <p className="text-xs font-bold text-gray-200">{title}</p>
          <p className="mt-1 text-[10px] font-medium text-gray-500">{description}</p>
        </div>
        <span className={`rounded-full border px-2.5 py-1 text-[10px] font-black ${styles.badge}`}>
          {valueLabel}
        </span>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
        className={`mt-4 h-2 w-full cursor-pointer appearance-none rounded-full bg-white/8 ${styles.slider}`}
      />
    </div>
  );
}
