import { ensureBaseUrlInited, getBaseUrl } from "../base";
import * as chat from ".";
import * as chatModels from "./models";

const COMMAND_HEARTBEAT = 0;
const COMMAND_JOIN_ROOM = 1;
const COMMAND_ADD_TEXT = 2;
const COMMAND_ADD_GIFT = 3;
const COMMAND_ADD_MEMBER = 4;
const COMMAND_ADD_SUPER_CHAT = 5;
const COMMAND_DEL_SUPER_CHAT = 6;
const COMMAND_UPDATE_TRANSLATION = 7;
const COMMAND_FATAL_ERROR = 8;

const CONTENT_TYPE_EMOTICON = 1;

const RECEIVE_TIMEOUT = 45 * 1000;
const CONNECT_TIMEOUT = 15 * 1000;
const HEARTBEAT_INTERVAL = 15 * 1000;

export default class ChatClientRelay {
  roomKey: { type: number; value: string | number };
  autoTranslate: boolean;
  msgHandler: chat.MsgHandler;
  websocket: WebSocket | null;
  retryCount: number;
  totalRetryCount: number;
  isDestroying: boolean;
  hasJoinedRoomOnce: boolean;
  connectionGen: number;
  receiveTimeoutTimerId: number | null;
  connectTimeoutTimerId: number | null;
  heartbeatTimerId: number | null;
  reconnectTimerId: number | null;
  private readonly handleOnlineBound: () => void;
  private readonly handleVisibilityChangeBound: () => void;

  constructor(roomKey: { type: number; value: string | number }, autoTranslate: boolean) {
    this.roomKey = roomKey;
    this.autoTranslate = autoTranslate;

    this.msgHandler = chat.getDefaultMsgHandler();

    this.websocket = null;
    this.retryCount = 0;
    this.totalRetryCount = 0;
    this.isDestroying = false;
    this.hasJoinedRoomOnce = false;
    this.connectionGen = 0;
    this.receiveTimeoutTimerId = null;
    this.connectTimeoutTimerId = null;
    this.heartbeatTimerId = null;
    this.reconnectTimerId = null;

    this.handleOnlineBound = this.handleWakeOrOnline.bind(this);
    this.handleVisibilityChangeBound = this.handleVisibilityChange.bind(this);
  }

  start() {
    this.isDestroying = false;
    if (typeof window !== "undefined") {
      window.addEventListener("online", this.handleOnlineBound);
    }
    if (typeof document !== "undefined") {
      document.addEventListener("visibilitychange", this.handleVisibilityChangeBound);
    }
    this.wsConnect();
  }

  stop() {
    this.isDestroying = true;
    this.connectionGen++;
    this.clearTimers();
    if (typeof window !== "undefined") {
      window.removeEventListener("online", this.handleOnlineBound);
    }
    if (typeof document !== "undefined") {
      document.removeEventListener("visibilitychange", this.handleVisibilityChangeBound);
    }
    if (this.websocket) {
      this.detachAndCloseSocket(this.websocket);
      this.websocket = null;
    }
  }

  clearTimers() {
    if (this.receiveTimeoutTimerId !== null) {
      window.clearTimeout(this.receiveTimeoutTimerId);
      this.receiveTimeoutTimerId = null;
    }
    if (this.connectTimeoutTimerId !== null) {
      window.clearTimeout(this.connectTimeoutTimerId);
      this.connectTimeoutTimerId = null;
    }
    if (this.heartbeatTimerId !== null) {
      window.clearInterval(this.heartbeatTimerId);
      this.heartbeatTimerId = null;
    }
    if (this.reconnectTimerId !== null) {
      window.clearTimeout(this.reconnectTimerId);
      this.reconnectTimerId = null;
    }
  }

  private detachAndCloseSocket(ws: WebSocket) {
    ws.onopen = null;
    ws.onerror = null;
    ws.onclose = null;
    ws.onmessage = null;
    try {
      if (ws.readyState === WebSocket.CONNECTING || ws.readyState === WebSocket.OPEN) {
        ws.close();
      }
    } catch {
      // Ignore close errors on already-closed or failing sockets
    }
  }

  private handleVisibilityChange() {
    if (typeof document !== "undefined" && document.visibilityState === "visible") {
      this.handleWakeOrOnline();
    }
  }

  private handleWakeOrOnline() {
    if (this.isDestroying) {
      return;
    }
    // If waiting in backoff or disconnected, reconnect immediately on wake/network recovery.
    if (this.reconnectTimerId !== null || !this.websocket) {
      if (this.reconnectTimerId !== null) {
        window.clearTimeout(this.reconnectTimerId);
        this.reconnectTimerId = null;
      }
      void this.wsConnect();
      return;
    }
    // Probe live socket immediately so half-open connections fail fast or refresh timeout.
    if (this.websocket.readyState === WebSocket.OPEN) {
      this.sendHeartbeat();
    }
  }

  addDebugMsg(content: string) {
    this.msgHandler.onDebugMsg(new chatModels.DebugMsg({ content }));
  }

  async wsConnect() {
    if (this.isDestroying) {
      return;
    }
    if (this.reconnectTimerId !== null) {
      window.clearTimeout(this.reconnectTimerId);
      this.reconnectTimerId = null;
    }
    if (this.connectTimeoutTimerId !== null) {
      window.clearTimeout(this.connectTimeoutTimerId);
      this.connectTimeoutTimerId = null;
    }
    if (this.websocket) {
      this.detachAndCloseSocket(this.websocket);
      this.websocket = null;
    }

    const gen = ++this.connectionGen;
    this.addDebugMsg("Connecting");

    try {
      await ensureBaseUrlInited();
    } catch {
      if (!this.isDestroying && gen === this.connectionGen) {
        this.scheduleReconnect();
      }
      return;
    }

    if (this.isDestroying || gen !== this.connectionGen) {
      return;
    }

    const baseUrl = getBaseUrl();
    if (baseUrl === null) {
      this.addDebugMsg("No available endpoint");
      this.scheduleReconnect();
      return;
    }
    const wsBaseUrl = baseUrl.replace(/^http(s?):/, "ws$1:");
    const wsUrl = new URL("/api/chat", wsBaseUrl);

    const pageToken = new URL(window.location.href).searchParams.get("token");
    if (pageToken) {
      wsUrl.searchParams.set("token", pageToken);
    }

    let ws: WebSocket;
    try {
      ws = new WebSocket(wsUrl.toString());
    } catch (error) {
      console.warn("Failed to create WebSocket:", error);
      this.scheduleReconnect();
      return;
    }

    this.websocket = ws;
    ws.onopen = () => {
      if (this.isDestroying || ws !== this.websocket) {
        return;
      }
      this.onWsOpen();
    };
    ws.onerror = () => {
      // onclose or connectTimeout handles reconnection
    };
    ws.onclose = () => {
      if (ws !== this.websocket) {
        return;
      }
      this.onWsClose();
    };
    ws.onmessage = (event: MessageEvent) => {
      if (this.isDestroying || ws !== this.websocket) {
        return;
      }
      this.onWsMessage(event);
    };

    this.connectTimeoutTimerId = window.setTimeout(() => {
      if (this.isDestroying || ws !== this.websocket) {
        return;
      }
      this.onConnectTimeout();
    }, CONNECT_TIMEOUT);
  }

  onWsOpen() {
    if (this.connectTimeoutTimerId !== null) {
      window.clearTimeout(this.connectTimeoutTimerId);
      this.connectTimeoutTimerId = null;
    }

    this.addDebugMsg("Connected and authenticating");

    if (this.websocket && this.websocket.readyState === WebSocket.OPEN) {
      try {
        this.websocket.send(
          JSON.stringify({
            cmd: COMMAND_JOIN_ROOM,
            data: {
              roomKey: this.roomKey,
              config: {
                autoTranslate: this.autoTranslate,
              },
              isReconnect: this.hasJoinedRoomOnce,
            },
          })
        );
      } catch (error) {
        console.warn("Failed to send JOIN_ROOM:", error);
      }
    }
    this.refreshReceiveTimeoutTimer();
    this.startHeartbeatTimer();
  }

  private sendHeartbeat() {
    if (this.websocket && this.websocket.readyState === WebSocket.OPEN) {
      try {
        this.websocket.send(
          JSON.stringify({
            cmd: COMMAND_HEARTBEAT,
          })
        );
      } catch (error) {
        console.warn("Failed to send heartbeat:", error);
      }
    }
  }

  startHeartbeatTimer() {
    if (this.heartbeatTimerId !== null) {
      window.clearInterval(this.heartbeatTimerId);
    }
    this.heartbeatTimerId = window.setInterval(() => {
      this.sendHeartbeat();
    }, HEARTBEAT_INTERVAL);
  }

  refreshReceiveTimeoutTimer() {
    if (this.receiveTimeoutTimerId !== null) {
      window.clearTimeout(this.receiveTimeoutTimerId);
    }
    this.receiveTimeoutTimerId = window.setTimeout(
      this.onReceiveTimeout.bind(this),
      RECEIVE_TIMEOUT
    );
  }

  private onConnectTimeout() {
    this.connectTimeoutTimerId = null;
    console.warn("WebSocket 连接超时");
    this.addDebugMsg("Connection timed out");

    if (this.websocket) {
      this.detachAndCloseSocket(this.websocket);
      this.websocket = null;
    }
    this.onWsClose();
  }

  onReceiveTimeout() {
    this.receiveTimeoutTimerId = null;
    console.warn("接收消息超时");
    this.addDebugMsg("Receiving message timed out");

    if (this.websocket) {
      this.detachAndCloseSocket(this.websocket);
      this.websocket = null;
    }
    this.onWsClose();
  }

  private scheduleReconnect() {
    if (this.isDestroying) {
      return;
    }
    this.retryCount++;
    this.totalRetryCount++;
    console.warn(`掉线重连中 retryCount=${this.retryCount}, totalRetryCount=${this.totalRetryCount}`);

    if (this.reconnectTimerId !== null) {
      window.clearTimeout(this.reconnectTimerId);
    }
    this.addDebugMsg("Scheduling reconnection");
    this.reconnectTimerId = window.setTimeout(() => {
      this.reconnectTimerId = null;
      void this.wsConnect();
    }, this.getReconnectInterval());
  }

  onWsClose() {
    this.addDebugMsg("Disconnected");

    if (this.websocket) {
      this.detachAndCloseSocket(this.websocket);
      this.websocket = null;
    }
    this.clearTimers();

    if (this.isDestroying) {
      return;
    }
    this.scheduleReconnect();
  }

  getReconnectInterval() {
    let interval = Math.min(1000 + Math.max(0, this.retryCount - 1) * 2000, 20 * 1000);
    interval += Math.random() * 3000;
    return interval;
  }

  onWsMessage(event: MessageEvent) {
    let parsed: { cmd?: number; data?: any };
    try {
      parsed = JSON.parse(event.data);
    } catch (error) {
      console.warn("Failed to parse WebSocket message:", error);
      return;
    }

    const { cmd, data: rawData } = parsed;
    let data = rawData;

    if (cmd !== COMMAND_FATAL_ERROR) {
      this.hasJoinedRoomOnce = true;
      this.retryCount = 0;
      this.totalRetryCount = 0;
      this.refreshReceiveTimeoutTimer();
    }

    try {
      switch (cmd) {
        case COMMAND_HEARTBEAT: {
          break;
        }
        case COMMAND_ADD_TEXT: {
          let emoticon = null;
          const contentType = data[13];
          const contentTypeParams = data[14];
          if (contentType === CONTENT_TYPE_EMOTICON && Array.isArray(contentTypeParams)) {
            emoticon = contentTypeParams[0];
          }

          const content = data[4];
          data = new chatModels.AddTextMsg({
            avatarUrl: data[0],
            timestamp: data[1],
            authorName: data[2],
            authorType: data[3],
            content: content,
            privilegeType: data[5],
            isGiftDanmaku: Boolean(data[6]) || chat.isGiftDanmakuByContent(content),
            authorLevel: data[7],
            isNewbie: Boolean(data[8]),
            isMobileVerified: Boolean(data[9]),
            medalLevel: data[10],
            id: data[11],
            translation: data[12],
            emoticon: emoticon,
            isMirror: Boolean(data[18]),
            uid: data[16],
            medalName: data[17],
          });
          this.msgHandler.onAddText(data);
          break;
        }
        case COMMAND_ADD_GIFT: {
          data = new chatModels.AddGiftMsg(data);
          this.msgHandler.onAddGift(data);
          break;
        }
        case COMMAND_ADD_MEMBER: {
          data = new chatModels.AddMemberMsg(data);
          this.msgHandler.onAddMember(data);
          break;
        }
        case COMMAND_ADD_SUPER_CHAT: {
          data = new chatModels.AddSuperChatMsg(data);
          this.msgHandler.onAddSuperChat(data);
          break;
        }
        case COMMAND_DEL_SUPER_CHAT: {
          data = new chatModels.DelSuperChatMsg(data);
          this.msgHandler.onDelSuperChat(data);
          break;
        }
        case COMMAND_UPDATE_TRANSLATION: {
          data = new chatModels.UpdateTranslationMsg({
            id: data[0],
            translation: data[1],
          });
          this.msgHandler.onUpdateTranslation(data);
          break;
        }
        case COMMAND_FATAL_ERROR: {
          this.stop();
          const error = new chatModels.ChatClientFatalError(data.type, data.msg);
          this.msgHandler.onFatalError(error);
          break;
        }
      }
    } catch (error) {
      console.error("Failed to handle WebSocket message:", error);
    }
  }
}

