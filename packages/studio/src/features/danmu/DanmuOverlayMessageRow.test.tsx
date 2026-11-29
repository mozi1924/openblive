import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { DanmuOverlayMessageRow } from "./DanmuOverlayMessageRow";
import { I18nProvider } from "../../contexts/I18nContext";
import type { DanmuMsg, User } from "../../types/studio";

const currentUser: User = {
  uid: "1",
  uname: "Anchor",
  face: "",
  level: 1,
  follower: 1,
  last_title: "",
  last_area_name: [],
};

describe("DanmuOverlayMessageRow", () => {
  afterEach(() => {
    cleanup();
  });

  it("renders a plain danmu row without inline compact timestamp, keeping hover-only detailed timestamp and inline emoticons", () => {
    const createdAtMs = new Date(2026, 10, 29, 12, 34, 56).getTime();
    const message: DanmuMsg = {
      id: "1",
      type: "danmu",
      time: "12:34:56",
      created_at_ms: createdAtMs,
      sender: "Viewer",
      content: "hello [doge]",
      segments: [
        { type: "text", text: "hello " },
        {
          type: "emoticon",
          text: "[doge]",
          emoticon: {
            text: "[doge]",
            url: "https://example.com/doge.png",
            width: 32,
            height: 32,
          },
        },
      ],
    };

    const { container } = render(
      <I18nProvider locale="zh-CN">
        <DanmuOverlayMessageRow message={message} currentUser={currentUser} />
      </I18nProvider>,
    );

    expect(container.textContent).not.toMatch(/^12:34\b/);
    expect(container.textContent).toContain("Viewer:");
    expect(container.textContent).toContain("hello");
    expect(screen.getByAltText("[doge]")).toBeTruthy();
    const row = container.firstElementChild as HTMLElement;
    expect(row.getAttribute("title")).toBe("2026-11-29 12:34:56");
    const detailedBadge = screen.getByLabelText("detailed-timestamp");
    expect(detailedBadge.textContent).toBe("2026-11-29 12:34:56");
    expect(detailedBadge.className).toContain("opacity-0");
    expect(detailedBadge.className).toContain("group-hover:opacity-100");
  });

  it("flattens system style messages without a sender prefix", () => {
    const message: DanmuMsg = {
      id: "2",
      type: "system",
      time: "12:00:01",
      sender: "",
      content: "直播已开始",
    };

    const { container } = render(
      <I18nProvider locale="zh-CN">
        <DanmuOverlayMessageRow message={message} currentUser={currentUser} />
      </I18nProvider>,
    );

    expect(container.textContent).not.toMatch(/^12:00\b/);
    expect(container.textContent).toContain("直播已开始");
    expect(screen.getByLabelText("detailed-timestamp").textContent).toBe("12:00:01");
  });

  it("hides sender prefix for interact events", () => {
    const message: DanmuMsg = {
      id: "3",
      type: "interact",
      time: "12:00:02",
      sender: "mozi1924",
      content: "mozi1924进入了直播间",
    };

    const { container } = render(
      <I18nProvider locale="zh-CN">
        <DanmuOverlayMessageRow message={message} currentUser={currentUser} />
      </I18nProvider>,
    );

    expect(container.textContent).toContain("mozi1924进入了直播间");
    expect(container.textContent).not.toContain("mozi1924:");
  });
});
