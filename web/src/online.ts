// Online play over the game server's WebSocket. One socket per room.
// Protocol: docs/design-low-level.md section 3. The server handles ping,
// createRoom and joinRoom today; move, rejoin, claimForfeit and rematch
// follow the same design and are coming next.
import type { Outcome, Side } from './game';
import { seats } from './storage';

export const WS_URL: string = import.meta.env.VITE_WS_URL ?? 'ws://127.0.0.1:8787';

export type ServerMsg =
  | { type: 'pong' }
  | { type: 'roomCreated'; code: string; seatToken: string }
  | { type: 'joined'; code: string; seatToken: string }
  | { type: 'gameStart'; code: string; you: Side }
  | {
      type: 'state';
      code: string;
      moves: number[];
      version: number;
      outcome: Outcome | 'forfeitX' | 'forfeitO';
      you?: Side;
      opponentConnected: boolean;
      disconnectedAt?: number;
      rematchYou: boolean;
      rematchThem: boolean;
    }
  | { type: 'roomStatus'; code: string; active: boolean }
  | { type: 'error'; code: string; message: string };

export type ClientMsg =
  | { action: 'ping' }
  | { action: 'createRoom' }
  | { action: 'joinRoom'; code: string }
  | { action: 'rejoin'; code: string; seatToken: string }
  | { action: 'move'; code: string; mv: number; version: number }
  | { action: 'claimForfeit'; code: string }
  | { action: 'rematch'; code: string }
  | { action: 'roomStatus'; code: string; seatToken: string };

/**
 * How long Home waits for the server before hiding "Continue". A warm Lambda
 * answers in well under 1 s; a cold Rust Lambda adds well under 1 s more.
 * 5 s covers both on a slow phone link without leaving the button in limbo.
 */
const STATUS_TIMEOUT_MS = 5000;

/** Asks the server whether this device's game in `code` is still on. False on any failure. */
export function roomActive(code: string, seatToken: string): Promise<boolean> {
  return new Promise((resolve) => {
    let done = false;
    let ws: WebSocket | null = null;
    const finish = (v: boolean) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      ws?.close();
      resolve(v);
    };
    const timer = setTimeout(() => finish(false), STATUS_TIMEOUT_MS);
    try {
      ws = new WebSocket(WS_URL);
    } catch {
      return finish(false);
    }
    const sock = ws;
    sock.onopen = () => sock.send(JSON.stringify({ action: 'roomStatus', code, seatToken } satisfies ClientMsg));
    sock.onmessage = (e) => {
      try {
        const m = JSON.parse(e.data as string) as ServerMsg;
        if (m.type === 'roomStatus') finish(m.active);
      } catch {
        finish(false);
      }
    };
    sock.onerror = () => finish(false);
    sock.onclose = () => finish(false);
  });
}

/** Ping well inside API Gateway's 10-minute idle timeout. */
const PING_MS = 5 * 60 * 1000;
/** Reconnect waits: 1, 2, 4, 8 s, then every 15 s. */
const BACKOFF_MS = [1000, 2000, 4000, 8000, 15000];

export const ERROR_TEXT: Record<string, string> = {
  ROOM_NOT_FOUND: 'No room with that code.',
  ROOM_FULL: 'That room is full.',
  BAD_REQUEST: "The server didn't understand that.",
  NOT_YOUR_TURN: "It's not your turn.",
  ILLEGAL_MOVE: "That move isn't allowed.",
  STALE_VERSION: 'The board changed. Try again.',
  BAD_SEAT: "This device doesn't hold a seat in that room.",
  TOO_EARLY: 'Your opponent still has time to come back.',
  INTERNAL: 'Something went wrong on the server.',
};

export class RoomSocket {
  private ws: WebSocket | null = null;
  private attempts = 0;
  private closed = false;
  private ping: ReturnType<typeof setInterval> | null = null;
  private queue: ClientMsg[] = [];

  /** `onOpen` runs on every (re)connect, so the caller can send create/join/rejoin. */
  constructor(
    private onMsg: (m: ServerMsg) => void,
    private onOpen: () => void,
    private onStatus: (s: 'connecting' | 'open' | 'retrying') => void,
  ) {
    this.connect();
  }

  private connect(): void {
    this.onStatus(this.attempts === 0 ? 'connecting' : 'retrying');
    const ws = new WebSocket(WS_URL);
    this.ws = ws;
    ws.onopen = () => {
      this.attempts = 0;
      this.onStatus('open');
      this.onOpen();
      this.queue.splice(0).forEach((m) => this.send(m));
      this.ping = setInterval(() => this.send({ action: 'ping' }), PING_MS);
    };
    ws.onmessage = (e) => {
      try {
        const msg = JSON.parse(e.data as string) as ServerMsg;
        if (msg.type === 'roomCreated' || msg.type === 'joined') seats.set(msg.code, msg.seatToken);
        this.onMsg(msg);
      } catch {
        // Ignore frames we can't read.
      }
    };
    ws.onclose = () => {
      if (this.ping) clearInterval(this.ping);
      if (this.closed) return;
      const wait = BACKOFF_MS[Math.min(this.attempts, BACKOFF_MS.length - 1)];
      this.attempts++;
      this.onStatus('retrying');
      setTimeout(() => this.connect(), wait);
    };
  }

  send(m: ClientMsg): void {
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify(m));
    else this.queue.push(m);
  }

  close(): void {
    this.closed = true;
    if (this.ping) clearInterval(this.ping);
    this.ws?.close();
  }
}
