import product from "../strings/product-name.json";
import ui from "../strings/ui.json";

const IPC_BRIDGES = ["fake", "tauri"] as const;

export type IpcBridgeKind = (typeof IPC_BRIDGES)[number];

const FAKE_BRIDGE: IpcBridgeKind = IPC_BRIDGES[0];
const TAURI_BRIDGE: IpcBridgeKind = IPC_BRIDGES[1];

/** Same minimum the service field uses. A shorter PIN is a field error. */
export const MIN_PIN_LEN = 4;

export type LockSourceName = "Hotkey" | "Tray" | "App";
export type UpdateChannelName = "stable" | "dev";
export type ScreenDisplayMode = "opaque" | "dimmed" | "transparent";
export type TriStateValue = "auto" | "always" | "never";
export type HeatCheckMode = "auto" | "off";
export type PowerButtonMode = "do_nothing" | "default";
export type DiskEncryptionStatus = "on" | "off" | "unknown" | "unsupported";

export interface UserSettings {
  schema_version: number;
  lock: {
    hotkey: string;
    message: string;
    show_clock: boolean;
    clock_24h: boolean;
    show_date: boolean;
    show_unlock_hint: boolean;
    display: ScreenDisplayMode;
    dim_percent: number;
    background_color: string;
    text_color: string;
    text_opacity: number;
  };
  unlock: {
    methods: string[];
    softlock_pin_enabled: boolean;
  };
  keep_awake: {
    enabled: boolean;
    keep_display_on: TriStateValue;
    battery_floor_percent: number;
    heat_check: HeatCheckMode;
  };
  pause: {
    enabled: boolean;
    apps: Array<{ path: string; mode: "efficiency" | "suspend" }>;
  };
  network: {
    keep_online: boolean;
    notify_on_drop: boolean;
  };
  takeover: {
    win_l: boolean;
    idle_lock: boolean;
    idle_minutes: number;
    lid_close: boolean;
  };
  hardening: {
    disable_touch_pen: boolean;
    disable_game_controllers: boolean;
    uac_require_credentials: boolean;
    suppress_notifications: boolean;
    stop_accessibility_input: boolean;
    power_button: PowerButtonMode;
  };
  updates: {
    channel: UpdateChannelName;
    auto_check: boolean;
  };
}

export interface UpdateView {
  channel: UpdateChannelName;
  autoCheck: boolean;
  status: "idle" | "checking" | "up-to-date" | "available" | "downgrade" | "installing" | "error";
  currentVersion: string;
  availableVersion: string | null;
  notes: string;
  publishedAt: string | null;
  lastCheckedUtcMs: number | null;
  isDowngrade: boolean;
  error: string | null;
}

export interface FakeUpdateEntry {
  version: string;
  notes: string;
  isDowngrade?: boolean;
}

export interface FakeStatusPatch {
  serviceVersion?: string | null;
  lastSelfCheckUtcMs?: number | null;
  thermalSources?: string[];
  powerFallbackNotice?: string;
  diskEncryption?: DiskEncryptionStatus;
  failClosedAcknowledged?: boolean;
  helloDetected?: boolean;
}

export interface RunningAppCandidate {
  path: string;
  name: string;
  suggested: boolean;
  skipReason: string | null;
}

export interface PauseSummaryView {
  paused: string[];
  skipped: Array<{ path: string; reason: string }>;
  resumeFailures: string[];
}

export type OperationOutcomeKind =
  | "succeeded"
  | "rejected"
  | "cancelled"
  | "denied"
  | "unavailable"
  | "failed"
  | "stale"
  | "unconfirmed";

export interface OperationReceipt {
  opId: number;
  kind: OperationOutcomeKind;
  message: string | null;
}

export interface OwnerView {
  transport: "connecting" | "busy" | "unavailable" | "connected";
  settingsLoaded: boolean;
  serviceRunning: boolean;
  locked: boolean;
  state: string;
  lockSource: string | null;
  sources: string;
  serviceVersion: string | null;
  lastSelfCheckUtcMs: number | null;
  thermalSources: string[];
  powerFallbackNotice: string;
  setPinCount: number;
  hardLockCount: number;
  previewCount: number;
  previewError: string | null;
  quit: boolean;
  serviceStop: boolean;
  fieldError: string | null;
  notice: string;
  configErrors: string;
  configOffer: boolean;
  configHotkey: string;
  configResult: string;
  editing: boolean;
  settings: UserSettings;
  settingsSaved: boolean;
  pendingConfirmation: { fields: string[]; settings: UserSettings } | null;
  confirmError: string | null;
  runningApps: RunningAppCandidate[];
  pauseSummary: PauseSummaryView | null;
  diskEncryption: DiskEncryptionStatus;
  failClosedAcknowledged: boolean;
  helloDetected: boolean | null;
  lockError: string | null;
  diagnosticsPath: string | null;
  lastPinOp: OperationReceipt | null;
  lastSaveOp: OperationReceipt | null;
  update: UpdateView;
}

/** Same shape as the Tauri `platform_status` command. */
export interface PlatformStatus {
  supported: boolean;
  message: string | null;
}

export interface IpcBridge {
  readonly kind: IpcBridgeKind;
  lock(source: LockSourceName): Promise<OwnerView>;
  hardLock(): Promise<OwnerView>;
  setPin(pin: string): Promise<OwnerView>;
  revealPin(): Promise<{ pin: string | null; error: string | null }>;
  getAutostart(): Promise<boolean | null>;
  recheck?(): Promise<void>;
  setAutostart(enabled: boolean): Promise<{ enabled: boolean; error: string | null }>;
  subscribe(onChange: (view: OwnerView) => void): () => void;
  quit(): OwnerView;
  current(): OwnerView;
  acceptConfig(): OwnerView;
  declineConfig(): OwnerView;
  saveSettings(settings: UserSettings): Promise<OwnerView>;
  confirmSensitiveChange(approved?: boolean): Promise<OwnerView>;
  cancelSensitiveConfirmation(): OwnerView;
  acknowledgeFailClosed(): Promise<OwnerView>;
  exportDiagnostics(): Promise<OwnerView>;
  openPreview(look: UserSettings["lock"]): Promise<OwnerView>;
  listRunningApps?(): Promise<OwnerView>;
  checkUpdates(): Promise<OwnerView>;
  installUpdate(confirmDowngrade: boolean): Promise<OwnerView>;
  setUpdateChannel(channel: UpdateChannelName): Promise<OwnerView>;
  setUpdateAutoCheck(autoCheck: boolean): Promise<OwnerView>;
}

declare global {
  interface Window {
    __SOFTLOCK_PLATFORM_STATUS__?: PlatformStatus;
    __SOFTLOCK_PUSH_STATE__?: (state: string) => void;
    __SOFTLOCK_FAIL_PIPE__?: () => void;
    __SOFTLOCK_PIN_RESULT__?: string;
    __SOFTLOCK_SET_NOTICE__?: (notice: string) => void;
    __SOFTLOCK_FALLBACK__?: (atUtcMs: number, reason: string) => void;
    __SOFTLOCK_CONFIG_ERRORS__?: (errors: string) => void;
    __SOFTLOCK_CONFIG_OFFER__?: (pending: boolean) => void;
    __SOFTLOCK_CONFIG_DISK__?: (document: string) => void;
    __SOFTLOCK_ACCEPT_CONFIG__?: () => void;
    __SOFTLOCK_UPDATE_FEED__?: Partial<Record<UpdateChannelName, FakeUpdateEntry | null>>;
    __SOFTLOCK_STATUS__?: (patch: FakeStatusPatch) => void;
    __SOFTLOCK_CONFIRM_RESULT__?: "approve" | "cancel";
    __SOFTLOCK_RUNNING_APPS__?: RunningAppCandidate[];
    __SOFTLOCK_PAUSE_SUMMARY__?: (summary: PauseSummaryView | null) => void;
  }
}

export function defaultSettings(): UserSettings {
  return {
    schema_version: 1,
    lock: {
      hotkey: "Ctrl+Alt+Shift+L",
      message: "",
      show_clock: true,
      clock_24h: true,
      show_date: true,
      show_unlock_hint: true,
      display: "opaque",
      dim_percent: 50,
      background_color: "#0F1726",
      text_color: "#FFFFFF",
      text_opacity: 100,
    },
    unlock: {
      methods: ["windows_hello"],
      softlock_pin_enabled: false,
    },
    keep_awake: {
      enabled: true,
      keep_display_on: "auto",
      battery_floor_percent: 15,
      heat_check: "auto",
    },
    pause: {
      enabled: false,
      apps: [],
    },
    network: {
      keep_online: true,
      notify_on_drop: true,
    },
    takeover: {
      win_l: false,
      idle_lock: false,
      idle_minutes: 10,
      lid_close: false,
    },
    hardening: {
      disable_touch_pen: true,
      disable_game_controllers: true,
      uac_require_credentials: true,
      suppress_notifications: true,
      stop_accessibility_input: true,
      power_button: "do_nothing",
    },
    updates: {
      channel: "stable",
      auto_check: true,
    },
  };
}

export function cloneSettings(settings: UserSettings): UserSettings {
  return {
    schema_version: settings.schema_version,
    lock: { ...settings.lock },
    unlock: {
      ...settings.unlock,
      methods: [...settings.unlock.methods],
    },
    keep_awake: { ...settings.keep_awake },
    pause: {
      enabled: settings.pause.enabled,
      apps: settings.pause.apps.map((app) => ({ ...app })),
    },
    network: { ...settings.network },
    takeover: { ...settings.takeover },
    hardening: { ...settings.hardening },
    updates: { ...settings.updates },
  };
}

export function formatLocalClock(atUtcMs: number): string {
  const date = new Date(atUtcMs);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

export function fallbackNotice(atUtcMs: number, reason: string): string {
  return `${product.productName} switched to the Windows lock at ${formatLocalClock(atUtcMs)} because ${reason}`;
}

const labels = {
  Unlocked: `${product.productName} ${ui.statusOff}`,
  Arming: ui.arming.replace("{product}", product.productName),
  Locked: ui.lockReported,
  Unlocking: ui.unlocking,
  FailingClosed: ui.windowsPending,
  OsLocked: ui.windowsLocked,
  Recovering: ui.recovering,
};

export function statusLine(view: OwnerView): string {
  if (view.transport === "connecting") return ui.checkingProtection;
  if (view.transport !== "connected" || !Object.hasOwn(labels, view.state)) {
    return ui.unknownProtection;
  }
  return labels[view.state as keyof typeof labels];
}

export function serviceLine(view: OwnerView): string {
  if (view.transport === "connecting") return ui.serviceChecking;
  if (view.transport === "busy") return ui.serviceBusy;
  return view.serviceRunning ? ui.serviceRunning : ui.serviceUnavailable;
}

export function pinErrorText(code: string | null): string | null {
  if (code === "too-short") {
    return ui.pinTooShort;
  }
  if (code === "confirmation-needed") {
    return ui.confirmationNeeded;
  }
  return null;
}

function validateSettingsClient(settings: UserSettings): string[] {
  const errors: string[] = [];
  if (!/^Ctrl\+Alt\+Shift\+[A-Za-z0-9]$/.test(settings.lock.hotkey)) {
    errors.push("lock.hotkey: unsupported chord");
  }
  if ([...settings.lock.message].length > 200 || /[\u0000-\u001f\u007f]/.test(settings.lock.message)) {
    errors.push("lock.message: unsupported");
  }
  if (
    settings.lock.display === "dimmed" &&
    (settings.lock.dim_percent < 10 || settings.lock.dim_percent > 90)
  ) {
    errors.push("lock.dim_percent: out of range");
  }
  if (
    settings.keep_awake.battery_floor_percent < 5 ||
    settings.keep_awake.battery_floor_percent > 50
  ) {
    errors.push("keep_awake.battery_floor_percent: out of range");
  }
  if (settings.unlock.methods.length === 0) {
    errors.push("unlock.methods: empty");
  }
  return errors;
}

function sensitiveChangedFields(current: UserSettings, next: UserSettings): string[] {
  const fields: string[] = [];
  if (JSON.stringify(current.unlock) !== JSON.stringify(next.unlock)) {
    fields.push("unlock");
  }
  if (JSON.stringify(current.hardening) !== JSON.stringify(next.hardening)) {
    fields.push("hardening");
  }
  if (JSON.stringify(current.takeover) !== JSON.stringify(next.takeover)) {
    fields.push("takeover");
  }
  return fields;
}

function emptyView(): OwnerView {
  return {
    transport: "connecting",
    settingsLoaded: false,
    serviceRunning: false,
    locked: true,
    state: "Unknown",
    lockSource: null,
    sources: "",
    serviceVersion: null,
    lastSelfCheckUtcMs: null,
    thermalSources: [],
    powerFallbackNotice: "",
    setPinCount: 0,
    hardLockCount: 0,
    previewCount: 0,
    previewError: null,
    quit: false,
    serviceStop: false,
    fieldError: null,
    notice: "",
    configErrors: "",
    configOffer: false,
    configHotkey: "Ctrl+Alt+Shift+L",
    configResult: "",
    editing: false,
    settings: defaultSettings(),
    settingsSaved: false,
    pendingConfirmation: null,
    confirmError: null,
    runningApps: [],
    pauseSummary: null,
    diskEncryption: "unknown",
    failClosedAcknowledged: false,
    helloDetected: null,
    lockError: null,
    diagnosticsPath: null,
    lastPinOp: null,
    lastSaveOp: null,
    update: {
      channel: "stable",
      autoCheck: true,
      status: "idle",
      currentVersion: ui.unknownValue,
      availableVersion: null,
      notes: "",
      publishedAt: null,
      lastCheckedUtcMs: null,
      isDowngrade: false,
      error: null,
    },
  };
}

function failClosed(previous: OwnerView): OwnerView {
  return {
    ...previous,
    serviceRunning: false,
    locked: true,
    state: "Unknown",
    transport: "unavailable",
    settingsLoaded: false,
    settingsSaved: false,
    serviceVersion: null,
    lastSelfCheckUtcMs: null,
    editing: false,
    fieldError: previous.fieldError,
    serviceStop: false,
  };
}

class FakeBridge implements IpcBridge {
  readonly kind = FAKE_BRIDGE;
  private view: OwnerView = {
    ...emptyView(),
    transport: "connected",
    settingsLoaded: true,
    serviceRunning: true,
    locked: false,
    state: "Unlocked",
    editing: true,
    serviceVersion: "0.1.0",
    lastSelfCheckUtcMs: Date.UTC(2026, 10, 20, 12, 0, 0),
    helloDetected: true,
    failClosedAcknowledged: true,
    update: { ...emptyView().update, currentVersion: "0.1.0" },
    runningApps: [
      {
        path: "C:\\Apps\\Chat\\chat.exe",
        name: "Chat App",
        suggested: true,
        skipReason: null,
      },
      {
        path: "C:\\Apps\\Music\\music.exe",
        name: "Music Player",
        suggested: true,
        skipReason: null,
      },
      {
        path: "C:\\Apps\\Teams\\ms-teams.exe",
        name: "Teams",
        suggested: false,
        skipReason: "call, recording, or remote-control app",
      },
    ],
  };
  private listeners = new Set<(view: OwnerView) => void>();
  private effective = 'hotkey = "Ctrl+Alt+Shift+L"\n';
  private pending: string | null = null;

  constructor() {
    window.__SOFTLOCK_PUSH_STATE__ = (state: string) => {
      const locked = state !== "Unlocked";
      this.view = {
        ...this.view,
        serviceRunning: true,
        transport: "connected",
        settingsLoaded: true,
        state,
        locked,
        editing: !locked && !this.view.configOffer,
      };
      this.emit();
    };
    window.__SOFTLOCK_FAIL_PIPE__ = () => {
      this.view = failClosed(this.view);
      this.emit();
    };
    window.__SOFTLOCK_SET_NOTICE__ = (notice: string) => {
      this.view = { ...this.view, notice };
      this.emit();
    };
    window.__SOFTLOCK_CONFIG_ERRORS__ = (errors: string) => {
      this.view = { ...this.view, configErrors: errors, settingsSaved: false };
      this.emit();
    };
    window.__SOFTLOCK_CONFIG_OFFER__ = (pending: boolean) => {
      this.view = { ...this.view, configOffer: pending, editing: !pending && !this.view.locked };
      this.emit();
    };
    window.__SOFTLOCK_CONFIG_DISK__ = (document: string) => {
      this.noteDisk(document);
    };
    window.__SOFTLOCK_ACCEPT_CONFIG__ = () => {
      this.acceptOnService();
    };
    window.__SOFTLOCK_FALLBACK__ = (atUtcMs: number, reason: string) => {
      this.view = {
        ...this.view,
        serviceRunning: true,
        locked: false,
        state: "Unlocked",
        editing: !this.view.configOffer,
        notice: fallbackNotice(atUtcMs, reason),
      };
      this.emit();
    };
    window.__SOFTLOCK_STATUS__ = (patch: FakeStatusPatch) => {
      this.view = {
        ...this.view,
        serviceVersion:
          patch.serviceVersion !== undefined ? patch.serviceVersion : this.view.serviceVersion,
        lastSelfCheckUtcMs:
          patch.lastSelfCheckUtcMs !== undefined
            ? patch.lastSelfCheckUtcMs
            : this.view.lastSelfCheckUtcMs,
        thermalSources:
          patch.thermalSources !== undefined ? [...patch.thermalSources] : this.view.thermalSources,
        powerFallbackNotice:
          patch.powerFallbackNotice !== undefined
            ? patch.powerFallbackNotice
            : this.view.powerFallbackNotice,
        diskEncryption:
          patch.diskEncryption !== undefined ? patch.diskEncryption : this.view.diskEncryption,
        failClosedAcknowledged:
          patch.failClosedAcknowledged !== undefined
            ? patch.failClosedAcknowledged
            : this.view.failClosedAcknowledged,
        helloDetected:
          patch.helloDetected !== undefined ? patch.helloDetected : this.view.helloDetected,
      };
      this.emit();
    };
    window.__SOFTLOCK_PAUSE_SUMMARY__ = (summary: PauseSummaryView | null) => {
      this.view = { ...this.view, pauseSummary: summary };
      this.emit();
    };
    if (window.__SOFTLOCK_RUNNING_APPS__) {
      this.view = { ...this.view, runningApps: window.__SOFTLOCK_RUNNING_APPS__ };
    }
    if (
      typeof window !== "undefined" &&
      new URLSearchParams(window.location.search).get("wizard") === "1"
    ) {
      this.view = { ...this.view, failClosedAcknowledged: false };
    }
  }

  current(): OwnerView {
    return this.view;
  }

  subscribe(onChange: (view: OwnerView) => void): () => void {
    this.listeners.add(onChange);
    onChange(this.view);
    return () => {
      this.listeners.delete(onChange);
    };
  }

  async lock(source: LockSourceName): Promise<OwnerView> {
    if (!this.view.serviceRunning) {
      this.view = failClosed(this.view);
      this.emit();
      return this.view;
    }
    if (!this.view.failClosedAcknowledged) {
      this.view = {
        ...this.view,
        lockError: ui.wizardFailClosedRequired,
      };
      this.emit();
      return this.view;
    }
    const sources = this.view.sources ? `${this.view.sources},${source}` : source;
    this.view = {
      ...this.view,
      serviceRunning: true,
      locked: true,
      state: "Locked",
      editing: false,
      lockSource: source,
      sources,
      lockError: null,
      serviceStop: false,
    };
    this.emit();
    return this.view;
  }

  async acknowledgeFailClosed(): Promise<OwnerView> {
    this.view = {
      ...this.view,
      failClosedAcknowledged: true,
      lockError: null,
    };
    this.emit();
    return this.view;
  }

  async exportDiagnostics(): Promise<OwnerView> {
    this.view = {
      ...this.view,
      diagnosticsPath: "softlock-diagnostics.zip",
    };
    this.emit();
    return this.view;
  }

  async hardLock(): Promise<OwnerView> {
    if (!this.view.serviceRunning) {
      this.view = failClosed(this.view);
      this.emit();
      return this.view;
    }
    this.view = {
      ...this.view,
      hardLockCount: this.view.hardLockCount + 1,
      serviceStop: false,
    };
    this.emit();
    return this.view;
  }

  private savedFakePin: string | null = null;
  private fakeAutostart = true;
  private nextOpId = 0;

  async setPin(pin: string): Promise<OwnerView> {
    const opId = ++this.nextOpId;
    if ([...pin].length < MIN_PIN_LEN) {
      this.view = {
        ...this.view,
        fieldError: "too-short",
        lastPinOp: { opId, kind: "rejected", message: ui.pinTooShort },
      };
      this.emit();
      return this.view;
    }
    if (window.__SOFTLOCK_PIN_RESULT__ === "needs-confirmation") {
      this.view = {
        ...this.view,
        fieldError: "confirmation-needed",
        lastPinOp: { opId, kind: "denied", message: ui.confirmationNeeded },
      };
      this.emit();
      return this.view;
    }
    if (!this.view.serviceRunning || !this.view.editing) {
      this.view = {
        ...failClosed(this.view),
        fieldError: null,
        lastPinOp: { opId, kind: "unavailable", message: ui.serviceUnavailable },
      };
      this.emit();
      return this.view;
    }
    this.savedFakePin = pin;
    this.view = {
      ...this.view,
      fieldError: null,
      setPinCount: this.view.setPinCount + 1,
      serviceStop: false,
      lastPinOp: { opId, kind: "succeeded", message: null },
    };
    this.emit();
    return this.view;
  }

  async revealPin(): Promise<{ pin: string | null; error: string | null }> {
    if (this.view.locked) {
      return { pin: null, error: "Unlock the computer before viewing the PIN." };
    }
    if (!this.savedFakePin) {
      return {
        pin: null,
        error: "No viewable PIN is saved yet. Set a new PIN to enable viewing it.",
      };
    }
    return { pin: this.savedFakePin, error: null };
  }

  async getAutostart(): Promise<boolean> {
    return this.fakeAutostart;
  }

  async setAutostart(enabled: boolean): Promise<{ enabled: boolean; error: string | null }> {
    this.fakeAutostart = enabled;
    return { enabled, error: null };
  }

  async saveSettings(settings: UserSettings): Promise<OwnerView> {
    const opId = ++this.nextOpId;
    if (this.view.locked || !this.view.serviceRunning) {
      this.view = {
        ...this.view,
        configErrors: ui.lockedBanner,
        settingsSaved: false,
        lastSaveOp: { opId, kind: "unavailable", message: ui.lockedBanner },
      };
      this.emit();
      return this.view;
    }
    const errors = validateSettingsClient(settings);
    if (errors.length > 0) {
      const message = errors.join("\n");
      this.view = {
        ...this.view,
        configErrors: message,
        settingsSaved: false,
        lastSaveOp: { opId, kind: "rejected", message },
      };
      this.emit();
      return this.view;
    }
    const next = cloneSettings(settings);
    const sensitive = sensitiveChangedFields(this.view.settings, next);
    if (sensitive.length > 0) {
      this.view = {
        ...this.view,
        configErrors: "",
        configResult: "NeedsConfirmation",
        settingsSaved: false,
        pendingConfirmation: { fields: sensitive, settings: next },
        confirmError: null,
        lastSaveOp: { opId, kind: "unconfirmed", message: ui.confirmationNeeded },
      };
      this.emit();
      return this.view;
    }
    this.effective = `hotkey = "${next.lock.hotkey}"\n`;
    this.view = {
      ...this.view,
      settings: next,
      configHotkey: next.lock.hotkey,
      configErrors: "",
      configResult: "Applied",
      settingsSaved: true,
      pendingConfirmation: null,
      confirmError: null,
      lastSaveOp: { opId, kind: "succeeded", message: null },
      update: {
        ...this.view.update,
        channel: next.updates.channel,
        autoCheck: next.updates.auto_check,
      },
    };
    this.emit();
    return this.view;
  }

  async confirmSensitiveChange(approved = true): Promise<OwnerView> {
    const opId = ++this.nextOpId;
    const pending = this.view.pendingConfirmation;
    if (!pending) {
      return this.view;
    }
    const ok = approved && window.__SOFTLOCK_CONFIRM_RESULT__ !== "cancel";
    if (!ok) {
      this.view = {
        ...this.view,
        pendingConfirmation: null,
        confirmError: ui.confirmSensitiveFailed,
        configResult: "NeedsConfirmation",
        settingsSaved: false,
        lastSaveOp: { opId, kind: "cancelled", message: ui.confirmSensitiveFailed },
      };
      this.emit();
      return this.view;
    }
    const next = cloneSettings(pending.settings);
    this.effective = `hotkey = "${next.lock.hotkey}"\n`;
    this.view = {
      ...this.view,
      settings: next,
      configHotkey: next.lock.hotkey,
      configErrors: "",
      configResult: "Applied",
      settingsSaved: true,
      pendingConfirmation: null,
      confirmError: null,
      lastSaveOp: { opId, kind: "succeeded", message: null },
      update: {
        ...this.view.update,
        channel: next.updates.channel,
        autoCheck: next.updates.auto_check,
      },
    };
    this.emit();
    return this.view;
  }

  cancelSensitiveConfirmation(): OwnerView {
    this.view = {
      ...this.view,
      pendingConfirmation: null,
      confirmError: ui.confirmSensitiveFailed,
      settingsSaved: false,
    };
    this.emit();
    return this.view;
  }

  async openPreview(_look: UserSettings["lock"]): Promise<OwnerView> {
    if (this.view.locked || !this.view.serviceRunning) {
      this.view = {
        ...this.view,
        previewError: ui.lockedBanner,
      };
      this.emit();
      return this.view;
    }
    this.view = {
      ...this.view,
      previewCount: this.view.previewCount + 1,
      previewError: null,
    };
    this.emit();
    return this.view;
  }

  acceptConfig(): OwnerView {
    this.acceptOnService();
    return this.view;
  }

  declineConfig(): OwnerView {
    this.declineOnService();
    return this.view;
  }

  private noteDisk(document: string) {
    if (this.view.locked || this.view.configOffer) {
      this.pending = document;
      this.view = {
        ...this.view,
        configOffer: true,
        editing: false,
        configHotkey: hotkeyOf(this.effective),
      };
    } else {
      this.effective = document;
      this.pending = null;
      const hotkey = hotkeyOf(document);
      this.view = {
        ...this.view,
        configOffer: false,
        editing: true,
        configHotkey: hotkey,
        settings: {
          ...this.view.settings,
          lock: { ...this.view.settings.lock, hotkey },
        },
      };
    }
    this.emit();
  }

  private acceptOnService() {
    if (this.view.locked || !this.view.configOffer || this.pending === null) {
      this.emit();
      return;
    }
    const applied = serviceApply(this.pending);
    if (applied.kind !== "Applied") {
      this.emit();
      return;
    }
    this.effective = applied.document;
    this.pending = null;
    const hotkey = hotkeyOf(this.effective);
    this.view = {
      ...this.view,
      configOffer: false,
      editing: true,
      configHotkey: hotkey,
      configResult: applied.kind,
      settings: {
        ...this.view.settings,
        lock: { ...this.view.settings.lock, hotkey },
      },
    };
    this.emit();
  }

  private declineOnService() {
    if (this.view.locked || !this.view.configOffer) {
      this.emit();
      return;
    }
    const kept = serviceKeep();
    this.pending = null;
    this.view = {
      ...this.view,
      configOffer: false,
      editing: !this.view.locked,
      configHotkey: hotkeyOf(this.effective),
      configResult: kept.kind,
    };
    this.emit();
  }

  quit(): OwnerView {
    this.view = { ...this.view, quit: true, serviceStop: false };
    this.emit();
    return this.view;
  }

  async checkUpdates(): Promise<OwnerView> {
    if (this.view.locked || !this.view.serviceRunning) {
      this.view = {
        ...this.view,
        update: {
          ...this.view.update,
          status: "error",
          error: "unlock before checking for updates",
        },
      };
      this.emit();
      return this.view;
    }
    const channel = this.view.update.channel;
    const entry = window.__SOFTLOCK_UPDATE_FEED__?.[channel] ?? null;
    if (!entry) {
      this.view = {
        ...this.view,
        update: {
          ...this.view.update,
          status: "up-to-date",
          availableVersion: null,
          notes: "",
          isDowngrade: false,
          error: null,
        },
      };
    } else {
      const isDowngrade = Boolean(entry.isDowngrade);
      this.view = {
        ...this.view,
        update: {
          ...this.view.update,
          status: isDowngrade ? "downgrade" : "available",
          availableVersion: entry.version,
          notes: entry.notes,
          isDowngrade,
          error: null,
        },
      };
    }
    this.emit();
    return this.view;
  }

  async installUpdate(confirmDowngrade: boolean): Promise<OwnerView> {
    if (this.view.locked || !this.view.serviceRunning) {
      this.view = {
        ...this.view,
        update: {
          ...this.view.update,
          status: "error",
          error: "unlock before installing an update",
        },
      };
      this.emit();
      return this.view;
    }
    if (!this.view.update.availableVersion) {
      return this.view;
    }
    if (this.view.update.isDowngrade && !confirmDowngrade) {
      this.view = {
        ...this.view,
        update: {
          ...this.view.update,
          status: "error",
          error: "downgrade requires explicit confirmation",
        },
      };
      this.emit();
      return this.view;
    }
    this.view = {
      ...this.view,
      update: {
        ...this.view.update,
        status: "installing",
        error: null,
      },
    };
    this.emit();
    return this.view;
  }

  async setUpdateChannel(channel: UpdateChannelName): Promise<OwnerView> {
    if (this.view.locked || !this.view.serviceRunning) {
      return this.view;
    }
    this.view = {
      ...this.view,
      settings: {
        ...this.view.settings,
        updates: { ...this.view.settings.updates, channel },
      },
      update: {
        ...this.view.update,
        channel,
        status: "idle",
        availableVersion: null,
        notes: "",
        isDowngrade: false,
        error: null,
      },
    };
    this.emit();
    return this.view;
  }

  async setUpdateAutoCheck(autoCheck: boolean): Promise<OwnerView> {
    if (this.view.locked || !this.view.serviceRunning) {
      return this.view;
    }
    this.view = {
      ...this.view,
      settings: {
        ...this.view.settings,
        updates: { ...this.view.settings.updates, auto_check: autoCheck },
      },
      update: {
        ...this.view.update,
        autoCheck,
      },
    };
    this.emit();
    return this.view;
  }

  async listRunningApps(): Promise<OwnerView> {
    return this.view;
  }

  private emit() {
    for (const listener of this.listeners) {
      listener(this.view);
    }
  }
}

function canonicalPublisherId(raw: unknown): string | null {
  if (typeof raw !== "string") return null;
  const trimmed = raw.trim();
  if (
    trimmed.length === 0 ||
    trimmed !== raw ||
    /\s/.test(raw) ||
    /[\u0000-\u001f\u007f]/.test(raw)
  ) {
    return null;
  }
  return trimmed;
}

class TauriBridge implements IpcBridge {
  readonly kind = TAURI_BRIDGE;
  private view = emptyView();
  private generation = 0;
  private seq = -1;
  private publisherId: string | null = null;
  private supersededPublishers = new Set<string>();
  private lastSeqDtoKey: string | null = null;
  private ownerEventGen = 0;
  private settingsReadId = 0;
  private telemetryGen = 0;
  private prefCmdGen = 0;
  private stop: Array<() => void> = [];
  private checking = false;
  private validity = 0;
  private nextOpId = 0;
  private latestPinOpId = 0;
  private latestSaveOpId = 0;
  private updatePrefGen = 0;
  private writeQueue: Promise<unknown> = Promise.resolve();

  private enqueueWrite<T>(task: () => Promise<T>): Promise<T> {
    const run = this.writeQueue.then(task, task);
    this.writeQueue = run.then(
      () => undefined,
      () => undefined,
    );
    return run;
  }

  // A response from a previous idle interval cannot authorize work in this one.
  private guard() {
    const { generation, validity } = this;
    return () => generation === this.generation && validity === this.validity && !this.view.quit;
  }

  private listeners = new Set<(view: OwnerView) => void>();

  current(): OwnerView {
    return this.view;
  }

  subscribe(onChange: (view: OwnerView) => void): () => void {
    this.listeners.add(onChange);
    onChange(this.view);
    if (this.listeners.size === 1) void this.listen(++this.generation);
    return () => {
      this.listeners.delete(onChange);
      if (!this.listeners.size) this.dispose();
    };
  }

  async lock(source: LockSourceName): Promise<OwnerView> {
    if (source !== "App" || !this.view.editing) {
      return this.view;
    }
    const current = this.guard();
    const epoch = this.ownerEventGen;
    const valid = () => current() && epoch === this.ownerEventGen;
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      if (!this.view.editing) return this.view;
      this.view = { ...this.view, editing: false, locked: true, state: "Unknown" };
      this.emit();
      const dto = await invoke<ViewDto>("lock_from_app");
      if (valid()) this.apply(dto);
    } catch {
      if (!valid()) return this.view;
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  async hardLock(): Promise<OwnerView> {
    const valid = this.guard();
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("lock_for_real");
      if (valid()) this.apply(dto);
      this.view = { ...this.view, hardLockCount: this.view.hardLockCount + 1 };
    } catch {
      if (!valid()) return this.view;
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  async setPin(pin: string): Promise<OwnerView> {
    const opId = ++this.nextOpId;
    this.latestPinOpId = opId;
    if ([...pin].length < MIN_PIN_LEN) {
      this.view = {
        ...this.view,
        fieldError: "too-short",
        lastPinOp: { opId, kind: "rejected", message: ui.pinTooShort },
      };
      this.emit();
      return this.view;
    }
    if (!this.view.editing) {
      this.view = {
        ...this.view,
        lastPinOp: { opId, kind: "unavailable", message: ui.lockedBanner },
      };
      this.emit();
      return this.view;
    }
    const valid = this.guard();
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const outcome = await invoke<{ accepted: boolean; field_error: string | null }>("set_pin", {
        pin,
      });
      if (!valid() || !this.view.editing || this.latestPinOpId !== opId) {
        return {
          ...this.view,
          lastPinOp: { opId, kind: "stale", message: "PIN result superseded or session changed." },
        };
      }
      if (outcome.accepted && outcome.field_error === null) {
        this.view = {
          ...this.view,
          fieldError: null,
          setPinCount: this.view.setPinCount + 1,
          lastPinOp: { opId, kind: "succeeded", message: null },
        };
      } else if (outcome.field_error === "confirmation-needed") {
        this.view = {
          ...this.view,
          fieldError: outcome.field_error,
          lastPinOp: { opId, kind: "denied", message: ui.confirmationNeeded },
        };
      } else if (outcome.field_error !== null) {
        this.view = {
          ...this.view,
          fieldError: outcome.field_error,
          lastPinOp: {
            opId,
            kind: "rejected",
            message: pinErrorText(outcome.field_error) ?? outcome.field_error,
          },
        };
      } else {
        this.view = {
          ...failClosed(this.view),
          fieldError: null,
          lastPinOp: { opId, kind: "failed", message: ui.serviceUnavailable },
        };
      }
    } catch {
      if (!valid() || this.latestPinOpId !== opId) {
        return {
          ...this.view,
          lastPinOp: { opId, kind: "stale", message: "PIN result superseded or session changed." },
        };
      }
      this.view = {
        ...failClosed({ ...this.view, fieldError: null }),
        lastPinOp: { opId, kind: "failed", message: ui.serviceUnavailable },
      };
    }
    this.emit();
    return this.view;
  }

  async saveSettings(settings: UserSettings): Promise<OwnerView> {
    const opId = ++this.nextOpId;
    this.latestSaveOpId = opId;
    const valid = this.guard();
    return this.enqueueWrite(async () => {
      if (!valid() || this.latestSaveOpId !== opId) {
        return {
          ...this.view,
          settingsSaved: false,
          lastSaveOp: {
            opId,
            kind: "stale",
            message: "Save result superseded or session changed.",
          },
        };
      }
      if (!this.view.editing) {
        this.view = {
          ...this.view,
          settingsSaved: false,
          lastSaveOp: { opId, kind: "unavailable", message: ui.lockedBanner },
        };
        this.emit();
        return this.view;
      }
      const startUpdatePrefGen = this.updatePrefGen;
      // Merge the latest confirmed update preferences right before sending on the serialized boundary.
      const payload = cloneSettings(settings);
      payload.updates = { ...this.view.settings.updates };
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const outcome = await invoke<SettingsSaveDto>("save_settings", { settings: payload });
        if (!valid() || !this.view.editing || this.latestSaveOpId !== opId) {
          return {
            ...this.view,
            settingsSaved: false,
            lastSaveOp: {
              opId,
              kind: "stale",
              message: "Save result superseded or session changed.",
            },
          };
        }
        const errText = outcome.errors.join("\n");
        if (outcome.applied) {
          const appliedSettings = cloneSettings(outcome.settings);
          if (this.updatePrefGen !== startUpdatePrefGen) {
            appliedSettings.updates = { ...this.view.settings.updates };
          }
          this.adoptAuthoritativeSettings(appliedSettings, {
            configErrors: errText,
            configResult: "Applied",
            settingsSaved: true,
            lastSaveOp: { opId, kind: "succeeded", message: null },
          });
        } else {
          // D-41: Rejected save must never replace effective settings or hotkey.
          this.view = {
            ...this.view,
            configErrors: errText,
            configResult: "",
            settingsSaved: false,
            lastSaveOp: { opId, kind: "rejected", message: errText || ui.configErrors },
          };
        }
      } catch {
        if (!valid() || this.latestSaveOpId !== opId) {
          return {
            ...this.view,
            settingsSaved: false,
            lastSaveOp: {
              opId,
              kind: "stale",
              message: "Save result superseded or session changed.",
            },
          };
        }
        this.view = {
          ...failClosed(this.view),
          settingsSaved: false,
          lastSaveOp: { opId, kind: "failed", message: ui.serviceUnavailable },
        };
      }
      this.emit();
      return this.view;
    });
  }

  async openPreview(look: UserSettings["lock"]): Promise<OwnerView> {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const outcome = await invoke<PreviewDto>("open_preview", {
        request: {
          display: look.display,
          dim_percent: look.dim_percent,
          show_clock: look.show_clock,
          clock_24h: look.clock_24h,
          show_date: look.show_date,
          show_unlock_hint: look.show_unlock_hint,
          background_color: look.background_color,
          text_color: look.text_color,
          text_opacity: look.text_opacity,
          message: look.message,
        },
      });
      this.view = {
        ...this.view,
        previewCount: outcome.opened ? this.view.previewCount + 1 : this.view.previewCount,
        previewError: outcome.error,
      };
    } catch {
      this.view = { ...this.view, previewError: "Could not launch preview" };
    }
    this.emit();
    return this.view;
  }

  acceptConfig(): OwnerView {
    if (this.view.locked || !this.view.configOffer) {
      this.emit();
      return this.view;
    }
    void this.acceptOnService();
    return this.view;
  }

  declineConfig(): OwnerView {
    if (this.view.locked || !this.view.configOffer) {
      this.emit();
      return this.view;
    }
    void this.declineOnService();
    return this.view;
  }

  async confirmSensitiveChange(approved = true): Promise<OwnerView> {
    const opId = ++this.nextOpId;
    this.latestSaveOpId = opId;
    const valid = this.guard();
    return this.enqueueWrite(async () => {
      if (!valid() || this.latestSaveOpId !== opId) {
        return {
          ...this.view,
          settingsSaved: false,
          lastSaveOp: {
            opId,
            kind: "stale",
            message: "Confirmation result superseded or session changed.",
          },
        };
      }
      const pending = this.view.pendingConfirmation;
      if (!pending || !approved) {
        return this.cancelSensitiveConfirmation();
      }
      if (!this.view.editing) {
        return {
          ...this.view,
          settingsSaved: false,
          lastSaveOp: { opId, kind: "unavailable", message: ui.lockedBanner },
        };
      }
      const startUpdatePrefGen = this.updatePrefGen;
      const payload = cloneSettings(pending.settings);
      payload.updates = { ...this.view.settings.updates };
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const outcome = await invoke<SettingsSaveDto>("save_settings", {
          settings: payload,
        });
        if (!valid() || !this.view.editing || this.latestSaveOpId !== opId) {
          return {
            ...this.view,
            settingsSaved: false,
            lastSaveOp: {
              opId,
              kind: "stale",
              message: "Confirmation result superseded or session changed.",
            },
          };
        }
        const errText = outcome.errors.join("\n");
        if (outcome.applied) {
          const appliedSettings = cloneSettings(outcome.settings);
          if (this.updatePrefGen !== startUpdatePrefGen) {
            appliedSettings.updates = { ...this.view.settings.updates };
          }
          this.adoptAuthoritativeSettings(appliedSettings, {
            pendingConfirmation: null,
            confirmError: null,
            configErrors: "",
            settingsSaved: true,
            lastSaveOp: { opId, kind: "succeeded", message: null },
          });
        } else {
          this.view = {
            ...this.view,
            pendingConfirmation: null,
            confirmError: errText || ui.confirmSensitiveFailed,
            configErrors: errText,
            settingsSaved: false,
            lastSaveOp: { opId, kind: "rejected", message: errText || ui.confirmSensitiveFailed },
          };
        }
        this.emit();
      } catch {
        if (!valid() || this.latestSaveOpId !== opId) {
          return {
            ...this.view,
            settingsSaved: false,
            lastSaveOp: {
              opId,
              kind: "stale",
              message: "Confirmation result superseded or session changed.",
            },
          };
        }
        this.view = {
          ...this.view,
          pendingConfirmation: null,
          confirmError: ui.confirmSensitiveFailed,
          settingsSaved: false,
          lastSaveOp: { opId, kind: "failed", message: ui.confirmSensitiveFailed },
        };
        this.emit();
      }
      return this.view;
    });
  }

  cancelSensitiveConfirmation(): OwnerView {
    this.view = {
      ...this.view,
      pendingConfirmation: null,
      confirmError: ui.confirmSensitiveFailed,
      settingsSaved: false,
    };
    this.emit();
    return this.view;
  }

  private async acceptOnService() {
    const valid = this.guard();
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("accept_config");
      if (!valid() || dto.seq < this.seq) return;
      this.apply(dto);
      const startPrefGen = this.updatePrefGen;
      const settings = await invoke<UserSettings>("get_settings");
      if (
        valid() &&
        this.seq === dto.seq &&
        this.updatePrefGen === startPrefGen &&
        !this.view.locked &&
        !this.view.configOffer
      ) {
        this.adoptAuthoritativeSettings(settings, { configResult: "Applied" });
        this.emit();
      }
    } catch {
      if (!valid()) return;
      this.view = failClosed(this.view);
      this.emit();
    }
  }

  private async declineOnService() {
    const valid = this.guard();
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("decline_config");
      if (!valid() || dto.seq < this.seq) return;
      this.apply(dto);
      this.view = { ...this.view, configResult: "Kept" };
      this.emit();
    } catch {
      if (!valid()) return;
      this.view = failClosed(this.view);
      this.emit();
    }
  }

  quit(): OwnerView {
    this.view = { ...this.view, quit: true, serviceStop: false };
    this.emit();
    this.dispose();
    void import("@tauri-apps/api/core").then(({ invoke }) => invoke("quit_app"));
    return this.view;
  }

  async acknowledgeFailClosed(): Promise<OwnerView> {
    this.view = { ...this.view, failClosedAcknowledged: true, lockError: null };
    this.emit();
    return this.view;
  }

  async revealPin(): Promise<{ pin: string | null; error: string | null }> {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const pin = await invoke<string>("reveal_pin");
      return { pin, error: null };
    } catch (err) {
      return {
        pin: null,
        error: typeof err === "string" ? err : "Could not retrieve the saved PIN.",
      };
    }
  }

  async getAutostart(): Promise<boolean | null> {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke<boolean>("get_autostart");
    } catch {
      return null;
    }
  }

  async setAutostart(enabled: boolean): Promise<{ enabled: boolean; error: string | null }> {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const actual = await invoke<boolean>("set_autostart", { enabled });
      return { enabled: actual, error: null };
    } catch (err) {
      return {
        enabled: !enabled,
        error: typeof err === "string" ? err : "Could not update startup setting.",
      };
    }
  }

  async exportDiagnostics(): Promise<OwnerView> {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const path = await invoke<string>("export_diagnostics");
      this.view = { ...this.view, diagnosticsPath: path };
      this.emit();
    } catch {
      this.view = { ...this.view, diagnosticsPath: null };
      this.emit();
    }
    return this.view;
  }

  async checkUpdates(): Promise<OwnerView> {
    this.view = {
      ...this.view,
      update: { ...this.view.update, status: "checking", error: null },
    };
    this.emit();
    const valid = this.guard();
    const telemetryId = ++this.telemetryGen;
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<UpdateDto>("check_updates");
      if (!valid() || telemetryId !== this.telemetryGen) return this.view;
      this.applyUpdateTelemetry(dto);
    } catch {
      if (!valid()) return this.view;
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  async installUpdate(confirmDowngrade: boolean): Promise<OwnerView> {
    const valid = this.guard();
    const telemetryId = ++this.telemetryGen;
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<UpdateDto>("install_update", {
        confirmDowngrade,
      });
      if (!valid() || telemetryId !== this.telemetryGen) return this.view;
      this.applyUpdateTelemetry(dto);
    } catch {
      if (!valid()) return this.view;
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  async setUpdateChannel(channel: UpdateChannelName): Promise<OwnerView> {
    const valid = this.guard();
    return this.enqueueWrite(async () => {
      if (!valid() || !this.view.editing) return this.view;
      const prefId = ++this.prefCmdGen;
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const dto = await invoke<UpdateDto>("set_update_channel", { channel });
        if (!valid() || prefId !== this.prefCmdGen) return this.view;
        this.applyUpdatePreferences(dto);
      } catch {
        if (!valid()) return this.view;
        this.view = failClosed(this.view);
        this.emit();
      }
      return this.view;
    });
  }

  async setUpdateAutoCheck(autoCheck: boolean): Promise<OwnerView> {
    const valid = this.guard();
    return this.enqueueWrite(async () => {
      if (!valid() || !this.view.editing) return this.view;
      const prefId = ++this.prefCmdGen;
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const dto = await invoke<UpdateDto>("set_update_auto_check", { autoCheck });
        if (!valid() || prefId !== this.prefCmdGen) return this.view;
        this.applyUpdatePreferences(dto);
      } catch {
        if (!valid()) return this.view;
        this.view = failClosed(this.view);
        this.emit();
      }
      return this.view;
    });
  }

  // D-51: Centralize authoritative settings adoption so initial load, accepted external offers,
  // reconnects, and verified saves always project channel/auto_check atomically into both models.
  private adoptAuthoritativeSettings(settings: UserSettings, extra: Partial<OwnerView> = {}) {
    const cloned = cloneSettings(settings);
    const syncedChannel: UpdateChannelName =
      cloned.updates.channel === "dev" ? "dev" : "stable";
    ++this.updatePrefGen;
    this.view = {
      ...this.view,
      ...extra,
      settings: cloned,
      configHotkey: cloned.lock.hotkey,
      update: {
        ...this.view.update,
        channel: syncedChannel,
        autoCheck: cloned.updates.auto_check,
      },
    };
  }

  // D-51: Telemetry events and check/install responses NEVER mutate committed update preferences
  // or supersede active preference commands.
  private applyUpdateTelemetry(dto: UpdateDto) {
    this.view = {
      ...this.view,
      update: {
        ...this.view.update,
        status: dto.status as UpdateView["status"],
        currentVersion: dto.current_version || this.view.update.currentVersion,
        availableVersion: dto.available_version,
        notes: dto.notes,
        publishedAt: dto.published_at ?? null,
        lastCheckedUtcMs: dto.last_checked_utc_ms ?? null,
        isDowngrade: dto.is_downgrade,
        error: dto.error,
      },
    };
    this.emit();
  }

  private applyUpdatePreferences(dto: UpdateDto) {
    const isError = dto.status === "error" && Boolean(dto.error);
    if (isError) {
      this.view = {
        ...this.view,
        update: {
          ...this.view.update,
          status: "error",
          error: dto.error,
        },
      };
      this.emit();
      return;
    }
    ++this.updatePrefGen;
    const channel: UpdateChannelName = dto.channel === "dev" ? "dev" : "stable";
    this.view = {
      ...this.view,
      settings: {
        ...this.view.settings,
        updates: {
          channel,
          auto_check: dto.auto_check,
        },
      },
      update: {
        ...this.view.update,
        channel,
        autoCheck: dto.auto_check,
        status: dto.status as UpdateView["status"],
        currentVersion: dto.current_version || this.view.update.currentVersion,
        availableVersion: dto.available_version,
        notes: dto.notes,
        publishedAt: dto.published_at ?? null,
        lastCheckedUtcMs: dto.last_checked_utc_ms ?? null,
        isDowngrade: dto.is_downgrade,
        error: dto.error,
      },
    };
    this.emit();
  }

  private dispose() {
    ++this.generation;
    for (const cancel of this.stop.splice(0)) cancel();
    this.view = failClosed(this.view);
  }

  async recheck() {
    if (this.checking || this.view.quit) return;
    if (!this.stop.length) return this.listen(++this.generation);
    await this.refresh(this.generation, true);
  }

  private async refresh(generation: number, explicit: boolean) {
    const eventId = ++this.ownerEventGen;
    this.checking = true;
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>(explicit ? "refresh_owner_view" : "owner_view");
      if (generation !== this.generation || this.ownerEventGen !== eventId) return;
      this.apply(dto, { trustedEstablish: !explicit });
    } catch {
      if (generation !== this.generation || this.ownerEventGen !== eventId) return;
      this.view = failClosed(this.view);
      this.emit();
    } finally {
      this.checking = false;
    }
  }

  private async loadSettings(generation: number, seq: number) {
    const readId = ++this.settingsReadId;
    const current = () => readId === this.settingsReadId && generation === this.generation && seq === this.seq && !this.view.locked;
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      if (!current()) return;
      const startPrefGen = this.updatePrefGen;
      const settings = cloneSettings(await invoke<UserSettings>("get_settings"));
      if (!current() || this.updatePrefGen !== startPrefGen) return;
      this.adoptAuthoritativeSettings(settings, {
        settingsLoaded: true,
        editing: !this.view.configOffer,
      });
      this.emit();
      const telemetryId = this.telemetryGen;
      const upd = await invoke<UpdateDto>("update_state");
      if (current() && telemetryId === this.telemetryGen) this.applyUpdateTelemetry(upd);
      if (current()) void this.listRunningApps();
    } catch {
      if (current() && !this.view.settingsLoaded) {
        ++this.validity;
        this.view = failClosed(this.view);
        this.emit();
      }
    }
  }

  private async listen(generation: number) {
    const pending: Array<() => void> = [];
    this.checking = true;
    try {
      const { listen } = await import("@tauri-apps/api/event");
      pending.push(await listen<ViewDto>("owner-view", (event) => {
        if (generation === this.generation) this.apply(event.payload, { fromEvent: true });
      }));
      pending.push(await listen<void>("owner-session", () => {
        if (generation !== this.generation) return;
        ++this.validity;
        ++this.settingsReadId;
        this.view = failClosed(this.view);
        this.emit();
        void this.refresh(generation, false);
      }));
      pending.push(await listen<UpdateDto>("update-state", (event) => {
        if (generation === this.generation) this.applyUpdateTelemetry(event.payload);
      }));
      if (generation !== this.generation) return;
      this.stop = pending.splice(0);
      await this.refresh(generation, false);
    } catch {
      if (generation !== this.generation) return;
      this.view = failClosed(this.view);
      this.emit();
    } finally {
      for (const cancel of pending) cancel();
      this.checking = false;
    }
  }

  private apply(dto: ViewDto, options: { trustedEstablish?: boolean; fromEvent?: boolean } = {}) {
    if (this.view.quit) return;
    // D-56: Validate canonical publisher identity, sequence, and transport BEFORE
    // mutating active publisher state or advancing ownerEventGen. Only trusted
    // session/subscription initialization (owner_view) may establish or replace a
    // publisher identity; rejected unrelated events MUST NOT invalidate in-flight
    // trusted establishment.
    const rawPubProvided = dto?.publisher_id !== undefined;
    const validPub = rawPubProvided ? canonicalPublisherId(dto.publisher_id) : null;
    if (rawPubProvided && validPub === null) {
      // Malformed / whitespace / blank publisher_id MUST NOT retire or displace active publisher.
      return;
    }
    if (!Number.isSafeInteger(dto?.seq) || dto.seq < 0) {
      if (options.fromEvent) {
        ++this.ownerEventGen;
      }
      ++this.validity; this.view = failClosed(this.view);
      this.emit();
      return;
    }
    if (this.publisherId !== null && validPub === null) {
      return;
    }
    const transportOk =
      dto.transport === undefined ? dto.service_running === true : dto.transport === "connected";
    const connected = transportOk && dto.service_running === true;
    const known =
      connected &&
      typeof dto.state === "string" &&
      Object.hasOwn(labels, dto.state) &&
      dto.locked === (dto.state !== "Unlocked");
    if (validPub !== null) {
      if (this.supersededPublishers.has(validPub)) return;
      if (this.publisherId !== validPub) {
        if (!options.trustedEstablish) {
          // Ordinary events or non-establishing responses MUST NOT establish or replace a publisher
          // and MUST NOT advance ownerEventGen to invalidate an in-flight trusted establishment.
          return;
        }
        if (this.publisherId !== null) {
          // Require a valid non-negative integer sequence and valid connected/known payload
          // before retiring the active publisher epoch.
          if (dto?.seq === undefined || !known) {
            ++this.validity; this.view = failClosed(this.view);
            this.emit();
            return;
          }
          this.supersededPublishers.add(this.publisherId);
        }
        this.seq = 0;
        this.lastSeqDtoKey = null;
        this.publisherId = validPub;
      }
    }
    if (dto?.seq !== undefined) {
      const dtoKey = JSON.stringify({
        transport: dto.transport ?? null,
        service_running: dto.service_running,
        locked: dto.locked,
        state: dto.state,
        service_version: dto.service_version ?? null,
        lock_source: dto.lock_source ?? null,
      });
      if (dto.seq < this.seq) return;
      const trustedRetry = options.trustedEstablish && known && this.view.state === "Unknown"
        && dtoKey === this.lastSeqDtoKey;
      if (dto.seq === this.seq && this.lastSeqDtoKey !== null && !trustedRetry) {
        if (dtoKey === this.lastSeqDtoKey) return;
        // Contradictory duplicate sequence: fail closed instead of overwriting with unverified state.
        if (options.fromEvent) {
          ++this.ownerEventGen;
        }
        ++this.validity; this.view = failClosed(this.view);
        this.emit();
        return;
      }
      this.seq = dto.seq;
      this.lastSeqDtoKey = dtoKey;
    }
    if (options.fromEvent) {
      ++this.ownerEventGen;
    }
    const state = known ? dto.state! : "Unknown";
    if (state !== "Unlocked") ++this.validity;
    const loaded = state === "Unlocked" && this.view.settingsLoaded && !this.view.locked;
    const source = dto.lock_source;
    const sources =
      source && !this.view.sources.split(",").includes(source)
        ? this.view.sources
          ? `${this.view.sources},${source}`
          : source
        : this.view.sources;
    this.view = {
      ...this.view,
      serviceRunning: connected,
      transport: dto.transport,
      locked: state !== "Unlocked",
      state,
      settingsLoaded: loaded,
      settingsSaved: false,
      lockSource: known ? source : null,
      sources,
      serviceVersion: known ? dto.service_version ?? null : null,
      lastSelfCheckUtcMs: known ? dto.last_self_check_utc_ms ?? null : null,
      serviceStop: false,
      notice: dto.notice ?? this.view.notice,
      configErrors: dto.config_errors ?? this.view.configErrors,
      configOffer: dto.config_offer ?? this.view.configOffer,
      configHotkey: dto.config_hotkey ?? this.view.configHotkey,
      editing: loaded && !(dto.config_offer ?? this.view.configOffer),
    };
    this.emit();
    if (!loaded && state === "Unlocked") void this.loadSettings(this.generation, this.seq);
  }

  async listRunningApps(): Promise<OwnerView> {
    if (!this.view.serviceRunning || this.view.locked) {
      return this.view;
    }
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const raw = await invoke<RunningAppDto[]>("list_running_apps");
      const mapped: RunningAppCandidate[] = raw.map((item) => ({
        path: item.path,
        name: item.name,
        suggested: item.suggested,
        skipReason: item.skip_reason ? describePauseSkipReason(item.skip_reason) : null,
      }));
      this.view = { ...this.view, runningApps: mapped };
      this.emit();
    } catch {
      // Leave existing list intact on transient IPC errors.
    }
    return this.view;
  }

  private emit() {
    if (this.view.transport === "unavailable") ++this.validity;
    for (const listener of this.listeners) {
      listener(this.view);
    }
  }
}

interface RunningAppDto {
  path: string;
  name: string;
  suggested: boolean;
  skip_reason?: string | null;
}

function describePauseSkipReason(code: string): string {
  switch (code) {
    case "product_process":
      return "part of the lock service";
    case "system_root":
      return "Windows system process";
    case "critical_or_protected":
      return "critical or protected system process";
    case "security_product":
      return "registered security product";
    case "other_session_or_user":
      return "belongs to another user or session";
    case "elevated":
      return "running with administrator rights";
    case "foreground_tree":
      return "active foreground app when locked";
    case "requester_tree":
      return "requested the lock";
    case "call_recording_or_remote":
      return "call, recording, or remote-control app";
    case "pid_reused":
      return "process exited and its ID was reused";
    default:
      return code;
  }
}

interface ViewDto {
  publisher_id?: string;
  seq: number;
  transport: OwnerView["transport"];
  service_running: boolean;
  locked: boolean;
  state: string | null;
  lock_source: string | null;
  status_line: string;
  service_line: string;
  service_version?: string | null;
  last_self_check_utc_ms?: number | null;
  notice?: string;
  config_errors?: string;
  config_offer?: boolean;
  config_hotkey?: string;
}

interface SettingsSaveDto {
  applied: boolean;
  settings: UserSettings;
  errors: string[];
}

interface PreviewDto {
  opened: boolean;
  error: string | null;
}

interface UpdateDto {
  channel: string;
  auto_check: boolean;
  status: string;
  current_version: string;
  available_version: string | null;
  notes: string;
  published_at?: string | null;
  last_checked_utc_ms?: number | null;
  is_downgrade: boolean;
  error: string | null;
}

/** The seam-2 accept path: the service applies the pending document and says Applied. */
function serviceApply(document: string): { kind: "Applied"; document: string } {
  return { kind: "Applied", document };
}

/** Decline does not call PutConfig. The service keeps the document that was already active. */
function serviceKeep(): { kind: "Kept" } {
  return { kind: "Kept" };
}

function hotkeyOf(document: string): string {
  const match = document.match(/hotkey\s*=\s*"([^"]+)"/);
  return match?.[1] ?? "Ctrl+Alt+Shift+L";
}

export function createIpcBridge(): IpcBridge {
  const kind =
    import.meta.env.VITE_IPC_BRIDGE === FAKE_BRIDGE ? FAKE_BRIDGE : TAURI_BRIDGE;
  return kind === FAKE_BRIDGE ? new FakeBridge() : new TauriBridge();
}

/** Reads the host status. The fake bridge uses an injected value; Tauri calls the command. */
export async function loadPlatformStatus(kind: IpcBridgeKind): Promise<PlatformStatus> {
  if (kind === TAURI_BRIDGE) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<PlatformStatus>("platform_status");
  }
  const injected = window.__SOFTLOCK_PLATFORM_STATUS__;
  if (injected && typeof injected.supported === "boolean") {
    return {
      supported: injected.supported,
      message: injected.message ?? null,
    };
  }
  return { supported: true, message: null };
}
