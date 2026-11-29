import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import ChatClientRelay from "../api/chat/ChatClientRelay";
import { BoundedIdDeduplicator } from "./dedup";

class MockWebSocket {
  static CONNECTING = 0;
  static OPEN = 1;
  static CLOSING = 2;
  static CLOSED = 3;
  static instances: MockWebSocket[] = [];

  readyState = MockWebSocket.CONNECTING;
  url: string;
  sent: string[] = [];
  onopen: (() => void) | null = null;
  onerror: (() => void) | null = null;
  onclose: (() => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;

  constructor(url: string) {
    this.url = url;
    MockWebSocket.instances.push(this);
  }

  send(data: string) {
    this.sent.push(data);
  }

  close() {
    this.readyState = MockWebSocket.CLOSED;
  }

  triggerOpen() {
    this.readyState = MockWebSocket.OPEN;
    this.onopen?.();
  }

  triggerClose() {
    this.readyState = MockWebSocket.CLOSED;
    this.onclose?.();
  }

  triggerMessage(payload: unknown) {
    this.onmessage?.({ data: JSON.stringify(payload) } as MessageEvent);
  }
}

describe("BoundedIdDeduplicator", () => {
  it("deduplicates only by non-empty ID and evicts oldest beyond maxSize", () => {
    const dedup = new BoundedIdDeduplicator(2);

    expect(dedup.markIfNew("dm-1")).toBe(true);
    expect(dedup.markIfNew("dm-1")).toBe(false);
    expect(dedup.markIfNew("dm-2")).toBe(true);
    // Empty or non-string IDs are never suppressed
    expect(dedup.markIfNew("")).toBe(true);
    expect(dedup.markIfNew("")).toBe(true);
    expect(dedup.markIfNew(undefined)).toBe(true);

    // Adding dm-3 evicts dm-1
    expect(dedup.markIfNew("dm-3")).toBe(true);
    expect(dedup.markIfNew("dm-2")).toBe(false);
    expect(dedup.markIfNew("dm-1")).toBe(true);
  });
});

describe("ChatClientRelay", () => {
  const OriginalWebSocket = globalThis.WebSocket;

  beforeEach(() => {
    vi.useFakeTimers();
    MockWebSocket.instances = [];
    (globalThis as unknown as { WebSocket: typeof MockWebSocket }).WebSocket = MockWebSocket;
  });

  afterEach(() => {
    vi.useRealTimers();
    (globalThis as unknown as { WebSocket: typeof WebSocket }).WebSocket = OriginalWebSocket;
  });

  it("keeps reconnecting past 30 retries and marks subsequent JOIN_ROOM as isReconnect", async () => {
    const onFatalError = vi.fn();
    const client = new ChatClientRelay({ type: 1, value: 123 }, false);
    client.msgHandler.onFatalError = onFatalError;

    client.start();
    await vi.advanceTimersByTimeAsync(0);

    expect(MockWebSocket.instances).toHaveLength(1);
    const firstWs = MockWebSocket.instances[0];
    firstWs.triggerOpen();
    expect(JSON.parse(firstWs.sent[0])).toMatchObject({
      cmd: 1,
      data: { isReconnect: false },
    });

    // Server confirms session via heartbeat before disconnecting
    firstWs.triggerMessage({ cmd: 0, data: {} });
    firstWs.triggerClose();

    // Simulate > 30 consecutive disconnect retries
    for (let i = 0; i < 32; i++) {
      await vi.advanceTimersByTimeAsync(25_000);
      const ws = MockWebSocket.instances[MockWebSocket.instances.length - 1];
      ws.triggerClose();
    }

    expect(onFatalError).not.toHaveBeenCalled();
    expect(client.isDestroying).toBe(false);

    // Server comes back up on next retry
    await vi.advanceTimersByTimeAsync(25_000);
    const recoveredWs = MockWebSocket.instances[MockWebSocket.instances.length - 1];
    recoveredWs.triggerOpen();
    expect(JSON.parse(recoveredWs.sent[0])).toMatchObject({
      cmd: 1,
      data: { isReconnect: true },
    });

    client.stop();
  });

  it("triggers immediate reconnect on online event while waiting in backoff", async () => {
    const client = new ChatClientRelay({ type: 1, value: 123 }, false);
    client.start();
    await vi.advanceTimersByTimeAsync(0);

    const firstWs = MockWebSocket.instances[0];
    firstWs.triggerClose();
    expect(MockWebSocket.instances).toHaveLength(1);

    window.dispatchEvent(new Event("online"));
    await vi.advanceTimersByTimeAsync(0);
    expect(MockWebSocket.instances).toHaveLength(2);

    client.stop();
  });
});
