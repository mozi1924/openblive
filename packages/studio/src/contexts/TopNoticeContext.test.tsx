import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TopNoticeProvider, useTopNotice } from "./TopNoticeContext";
import { TOP_NOTICE_DURATION_BY_TONE, TOP_NOTICE_EXIT_MS } from "../types/topNotice";

function TriggerHarness() {
  const { pushTopNotice } = useTopNotice();
  return (
    <div>
      <button
        type="button"
        onClick={() => pushTopNotice({ text: "开播失败: 需要500粉丝", tone: "error" })}
      >
        push-error
      </button>
      <button
        type="button"
        onClick={() => pushTopNotice({ text: "开播成功", tone: "success" })}
      >
        push-success
      </button>
    </div>
  );
}

describe("TopNoticeContext", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.runOnlyPendingTimers();
    vi.useRealTimers();
    cleanup();
  });

  it("deduplicates identical active notices and resets their dismissal timer", () => {
    const { container } = render(
      <TopNoticeProvider>
        <TriggerHarness />
      </TopNoticeProvider>,
    );

    const errorButton = screen.getByRole("button", { name: "push-error" });

    act(() => {
      errorButton.click();
    });

    expect(container.querySelectorAll("[data-notice-id]")).toHaveLength(1);
    expect(container.textContent).toContain("开播失败: 需要500粉丝");

    // Advance 3s, then push the exact same error again: should stay 1 card and refresh timer
    act(() => {
      vi.advanceTimersByTime(3_000);
      errorButton.click();
    });

    expect(container.querySelectorAll("[data-notice-id]")).toHaveLength(1);

    // At 3s + 3s (6s total, only 3s after second push), error notice (5.5s) should still be visible
    act(() => {
      vi.advanceTimersByTime(3_000);
    });
    expect(container.textContent).toContain("开播失败: 需要500粉丝");

    // After remaining 2.5s, context dismisses notice -> TopNoticeStack enters exit phase
    act(() => {
      vi.advanceTimersByTime(TOP_NOTICE_DURATION_BY_TONE.error - 3_000);
    });
    // Then after exit animation window, notice is removed from DOM
    act(() => {
      vi.advanceTimersByTime(TOP_NOTICE_EXIT_MS);
    });
    expect(container.querySelectorAll("[data-notice-id]")).toHaveLength(0);
  });

  it("auto-dismisses success and error notices according to tone duration", () => {
    const { container } = render(
      <TopNoticeProvider>
        <TriggerHarness />
      </TopNoticeProvider>,
    );

    act(() => {
      screen.getByRole("button", { name: "push-success" }).click();
      screen.getByRole("button", { name: "push-error" }).click();
    });

    expect(container.querySelectorAll("[data-notice-id]")).toHaveLength(2);

    act(() => {
      vi.advanceTimersByTime(TOP_NOTICE_DURATION_BY_TONE.success);
    });
    act(() => {
      vi.advanceTimersByTime(TOP_NOTICE_EXIT_MS);
    });

    expect(container.textContent).not.toContain("开播成功");
    expect(container.textContent).toContain("开播失败: 需要500粉丝");
  });
});
