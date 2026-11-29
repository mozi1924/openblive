import { describe, expect, it } from "vitest";
import {
  formatAppLogPayload,
  parseAppLogLine,
  resolveNoticeToneForLogLevel,
} from "./appLog";

describe("appLog", () => {
  it("formats payloads with level tags and skips duplicate tags", () => {
    expect(formatAppLogPayload("  ", "info")).toBe("");
    expect(formatAppLogPayload("分区列表已同步", "info")).toBe("[INFO] 分区列表已同步");
    expect(formatAppLogPayload("开播成功", "success")).toBe("[OK] 开播成功");
    expect(formatAppLogPayload("预检提醒", "warn")).toBe("[WARN] 预检提醒");
    expect(formatAppLogPayload("开播失败", "error")).toBe("[ERROR] 开播失败");
    expect(formatAppLogPayload("[ERROR] 已有前缀", "error")).toBe("[ERROR] 已有前缀");
  });

  it("parses timestamped, untimestamped, and legacy untagged log lines", () => {
    expect(parseAppLogLine("[15:21:08] [ERROR] 开播失败: 粉丝数不足 500")).toEqual({
      timestamp: "15:21:08",
      level: "error",
      message: "开播失败: 粉丝数不足 500",
    });

    expect(parseAppLogLine("[15:21:08] [WARN] 标题审核中")).toEqual({
      timestamp: "15:21:08",
      level: "warn",
      message: "标题审核中",
    });

    expect(parseAppLogLine("[15:21:08] [OK] 直播已开始")).toEqual({
      timestamp: "15:21:08",
      level: "success",
      message: "直播已开始",
    });

    expect(parseAppLogLine("[15:21:08] [INFO] 弹幕事件")).toEqual({
      timestamp: "15:21:08",
      level: "info",
      message: "弹幕事件",
    });

    expect(parseAppLogLine("[ERROR] 本地兜底错误")).toEqual({
      timestamp: "",
      level: "error",
      message: "本地兜底错误",
    });

    expect(parseAppLogLine("[15:21:08] 旧格式无标签日志")).toEqual({
      timestamp: "15:21:08",
      level: "info",
      message: "旧格式无标签日志",
    });

    expect(parseAppLogLine("[OBS] 已连接 WebSocket")).toEqual({
      timestamp: "",
      level: "info",
      message: "[OBS] 已连接 WebSocket",
    });
  });

  it("maps log levels to top notice tones", () => {
    expect(resolveNoticeToneForLogLevel("info")).toBeNull();
    expect(resolveNoticeToneForLogLevel("success")).toBe("success");
    expect(resolveNoticeToneForLogLevel("warn")).toBe("warning");
    expect(resolveNoticeToneForLogLevel("error")).toBe("error");
  });
});
