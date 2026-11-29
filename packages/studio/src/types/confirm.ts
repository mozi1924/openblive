export type ConfirmModalTone = "primary" | "danger";

export type ConfirmModalSelectOption = {
  value: string;
  label: string;
};

export type ConfirmModalState = {
  show: boolean;
  title: string;
  description: string;
  confirmText: string;
  showCancel: boolean;
  tone: ConfirmModalTone;
  selectLabel?: string;
  selectOptions?: ConfirmModalSelectOption[];
  selectValue?: string;
};

export type ConfirmRequestPayload = Omit<ConfirmModalState, "show" | "showCancel">;
