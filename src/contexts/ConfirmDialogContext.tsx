import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { ConfirmActionModal } from "../components/shared/ConfirmActionModal";
import type { ConfirmModalState, ConfirmRequestPayload } from "../types/confirm";

type ConfirmDialogApi = {
  requestConfirm: (payload: ConfirmRequestPayload) => Promise<boolean>;
  requestAlert: (payload: ConfirmRequestPayload) => Promise<void>;
  getConfirmSelectValue: () => string;
};

const noopConfirmDialog: ConfirmDialogApi = {
  requestConfirm: () => Promise.resolve(false),
  requestAlert: () => Promise.resolve(),
  getConfirmSelectValue: () => "",
};

const ConfirmDialogContext = createContext<ConfirmDialogApi>(noopConfirmDialog);

export function ConfirmDialogProvider({ children }: { children: ReactNode }) {
  const [confirmModal, setConfirmModal] = useState<ConfirmModalState>({
    show: false,
    title: "",
    description: "",
    confirmText: "",
    showCancel: true,
    tone: "primary",
  });
  const confirmResolverRef = useRef<((accepted: boolean) => void) | null>(null);
  const confirmSelectValueRef = useRef("");

  const resolveConfirm = useCallback((accepted: boolean) => {
    setConfirmModal((prev) => ({ ...prev, show: false }));
    const resolve = confirmResolverRef.current;
    confirmResolverRef.current = null;
    resolve?.(accepted);
  }, []);

  const requestConfirm = useCallback(
    (payload: ConfirmRequestPayload) =>
      new Promise<boolean>((resolve) => {
        if (confirmResolverRef.current) {
          confirmResolverRef.current(false);
        }
        const options = payload.selectOptions ?? [];
        const selectValue = payload.selectValue ?? options[0]?.value ?? "";
        confirmSelectValueRef.current = selectValue;
        confirmResolverRef.current = resolve;
        setConfirmModal({
          ...payload,
          selectValue,
          showCancel: true,
          show: true,
        });
      }),
    [],
  );

  const requestAlert = useCallback(
    (payload: ConfirmRequestPayload) =>
      new Promise<void>((resolve) => {
        if (confirmResolverRef.current) {
          confirmResolverRef.current(false);
        }
        const options = payload.selectOptions ?? [];
        const selectValue = payload.selectValue ?? options[0]?.value ?? "";
        confirmSelectValueRef.current = selectValue;
        confirmResolverRef.current = () => resolve();
        setConfirmModal({
          ...payload,
          selectValue,
          showCancel: false,
          show: true,
        });
      }),
    [],
  );

  const setConfirmSelectValue = useCallback((value: string) => {
    confirmSelectValueRef.current = value;
    setConfirmModal((prev) => ({
      ...prev,
      selectValue: value,
    }));
  }, []);

  const getConfirmSelectValue = useCallback(() => confirmSelectValueRef.current, []);

  useEffect(
    () => () => {
      if (confirmResolverRef.current) {
        confirmResolverRef.current(false);
        confirmResolverRef.current = null;
      }
    },
    [],
  );

  const api = useMemo(
    () => ({ requestConfirm, requestAlert, getConfirmSelectValue }),
    [getConfirmSelectValue, requestAlert, requestConfirm],
  );

  return (
    <ConfirmDialogContext.Provider value={api}>
      {children}
      {confirmModal.show && (
        <ConfirmActionModal
          title={confirmModal.title}
          description={confirmModal.description}
          confirmText={confirmModal.confirmText}
          showCancel={confirmModal.showCancel}
          tone={confirmModal.tone}
          selectLabel={confirmModal.selectLabel}
          selectOptions={confirmModal.selectOptions}
          selectValue={confirmModal.selectValue}
          onSelectValueChange={setConfirmSelectValue}
          onCancel={() => resolveConfirm(false)}
          onConfirm={() => resolveConfirm(true)}
        />
      )}
    </ConfirmDialogContext.Provider>
  );
}

export function useConfirmDialog(): ConfirmDialogApi {
  return useContext(ConfirmDialogContext);
}
