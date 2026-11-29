import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { I18nProvider } from "../../../contexts/I18nContext";
import type { StreamInfo } from "../../../types/studio";
import { StreamEndpointsPanel } from "./StreamEndpointsPanel";

vi.mock("../../../contexts/AppShellContext", () => ({
  useAppShell: () => ({
    appendLog: vi.fn(),
  }),
}));

function renderPanel(rtmp: StreamInfo | null) {
  return render(
    <I18nProvider locale="zh-CN">
      <StreamEndpointsPanel rtmp={rtmp} />
    </I18nProvider>,
  );
}

describe("StreamEndpointsPanel", () => {
  afterEach(() => {
    cleanup();
  });

  function expandDisclosure(container: HTMLElement) {
    const summary = container.querySelector("summary");
    expect(summary).toBeTruthy();
    fireEvent.click(summary!);
  }

  it("starts collapsed by default and expands when clicking summary", () => {
    const streamInfo: StreamInfo = {
      primary_protocol: "rtmp",
      srt_fallback_used: false,
      rtmp1: {
        addr: "rtmp://tx1.example.com/live/",
        code: "code-1",
      },
      endpoints: [
        {
          protocol: "rtmp",
          addr: "rtmp://tx1.example.com/live/",
          code: "code-1",
          full_url: "rtmp://tx1.example.com/live/code-1",
        },
      ],
    };

    const { container } = renderPanel(streamInfo);
    const details = container.querySelector("details") as HTMLDetailsElement | null;
    expect(details).toBeTruthy();
    expect(details!.open).toBe(false);

    expandDisclosure(container);
    expect(details!.open).toBe(true);
    expect(screen.getByTitle("rtmp://tx1.example.com/live/")).toBeTruthy();
  });

  it("displays SRT as initial primary endpoint when RTMP is at index 0 and primary_protocol is srt", () => {
    const streamInfo: StreamInfo = {
      primary_protocol: "srt",
      srt_fallback_used: false,
      rtmp1: {
        addr: "srt://srt-node.example.com:6000",
        code: "srt-secret-key",
      },
      endpoints: [
        {
          protocol: "rtmp",
          addr: "rtmp://rtmp-node.example.com/live-bvc/",
          code: "rtmp-secret-key",
          full_url: "rtmp://rtmp-node.example.com/live-bvc/rtmp-secret-key",
        },
        {
          protocol: "srt",
          addr: "srt://srt-node.example.com:6000",
          code: "srt-secret-key",
          full_url: "srt://srt-node.example.com:6000srt-secret-key",
        },
      ],
    };

    const { container } = renderPanel(streamInfo);
    expandDisclosure(container);

    const headerLabels = screen.getAllByText("SRT");
    expect(headerLabels.length).toBeGreaterThanOrEqual(1);
    expect(screen.getByTitle("srt://srt-node.example.com:6000")).toBeTruthy();
    const srtTab = screen.getByRole("tab", { name: /SRT/i });
    expect(srtTab.getAttribute("aria-selected")).toBe("true");
  });

  it("switches displayed address when clicking between RTMP-1, RTMP-2, and SRT tabs", () => {
    const streamInfo: StreamInfo = {
      primary_protocol: "rtmp",
      srt_fallback_used: false,
      rtmp1: {
        addr: "rtmp://tx1.example.com/live/",
        code: "code-1",
      },
      endpoints: [
        {
          protocol: "rtmp",
          addr: "rtmp://tx1.example.com/live/",
          code: "code-1",
          full_url: "rtmp://tx1.example.com/live/code-1",
        },
        {
          protocol: "rtmp",
          addr: "rtmp://tx2.example.com/live/",
          code: "code-2",
          full_url: "rtmp://tx2.example.com/live/code-2",
        },
        {
          protocol: "srt",
          addr: "srt://srt.example.com:6000",
          code: "code-3",
          full_url: "srt://srt.example.com:6000code-3",
        },
      ],
    };

    const { container } = renderPanel(streamInfo);
    expandDisclosure(container);

    expect(screen.getByTitle("rtmp://tx1.example.com/live/")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: /RTMP-2/i }));
    expect(screen.getByTitle("rtmp://tx2.example.com/live/")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: /SRT/i }));
    expect(screen.getByTitle("srt://srt.example.com:6000")).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: /RTMP-1/i }));
    expect(screen.getByTitle("rtmp://tx1.example.com/live/")).toBeTruthy();
  });

  it("renders fallback notice banner when srt_fallback_used is true", () => {
    const streamInfo: StreamInfo = {
      primary_protocol: "rtmp",
      srt_fallback_used: true,
      rtmp1: {
        addr: "rtmp://tx1.example.com/live/",
        code: "code-1",
      },
      endpoints: [
        {
          protocol: "rtmp",
          addr: "rtmp://tx1.example.com/live/",
          code: "code-1",
          full_url: "rtmp://tx1.example.com/live/code-1",
        },
      ],
    };

    const { container } = renderPanel(streamInfo);
    expandDisclosure(container);

    expect(screen.getByText("未获取到 SRT 线路，已自动回退到 RTMP")).toBeTruthy();
  });

  it("uses primary field to select initial endpoint and shows Full URL only for SRT", () => {
    const streamInfo: StreamInfo = {
      primary_protocol: "srt",
      primary: {
        protocol: "srt",
        addr: "srt://srt-primary.example.com:6000",
        code: "streamid=#!::r=live_1",
        full_url: "srt://srt-primary.example.com:6000?streamid=#!::r=live_1",
      },
      endpoints: [
        {
          protocol: "rtmp",
          addr: "rtmp://tx1.example.com/live/",
          code: "rtmp-code-1",
          full_url: "rtmp://tx1.example.com/live/rtmp-code-1",
        },
        {
          protocol: "srt",
          addr: "srt://srt-primary.example.com:6000",
          code: "streamid=#!::r=live_1",
          full_url: "srt://srt-primary.example.com:6000?streamid=#!::r=live_1",
        },
      ],
    };

    const { container } = renderPanel(streamInfo);
    expandDisclosure(container);

    const srtTab = screen.getByRole("tab", { name: /SRT/i });
    expect(srtTab.getAttribute("aria-selected")).toBe("true");
    expect(screen.getByText("完整地址 (OBS 服务器):")).toBeTruthy();
    expect(
      screen.getByTitle("srt://srt-primary.example.com:6000?streamid=#!::r=live_1"),
    ).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: /RTMP/i }));
    expect(screen.queryByText("完整地址 (OBS 服务器):")).toBeNull();
  });
});
