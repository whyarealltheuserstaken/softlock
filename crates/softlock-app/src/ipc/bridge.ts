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

export interface OwnerView {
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
  helloDetected: boolean;
  lockError: string | null;
  diagnosticsPath: string | null;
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

export function statusLine(view: OwnerView): string {
  if (!view.serviceRunning || view.state === "Unknown") {
    return `${product.productName} status unknown`;
  }
  if (view.state === "Locked") {
    return `${product.productName} ${ui.statusOn}`;
  }
  if (view.state === "Unlocked") {
    return `${product.productName} ${ui.statusOff}`;
  }
  return `${product.productName} (${view.state})`;
}

export function serviceLine(view: OwnerView): string {
  return view.serviceRunning ? ui.serviceRunning : ui.serviceStopped;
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
    serviceRunning: true,
    locked: false,
    state: "Unlocked",
    lockSource: null,
    sources: "",
    serviceVersion: "0.1.0",
    lastSelfCheckUtcMs: Date.UTC(2026, 10, 20, 12, 0, 0),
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
    editing: true,
    settings: defaultSettings(),
    settingsSaved: false,
    pendingConfirmation: null,
    confirmError: null,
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
    pauseSummary: null,
    diskEncryption: "unknown",
    failClosedAcknowledged: true,
    helloDetected: true,
    lockError: null,
    diagnosticsPath: null,
    update: {
      channel: "stable",
      autoCheck: true,
      status: "idle",
      currentVersion: "0.1.0",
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
    editing: false,
    serviceVersion: null,
    lastSelfCheckUtcMs: null,
    fieldError: previous.fieldError,
    serviceStop: false,
  };
}

function tauriInitialView(): OwnerView {
  return {
    ...failClosed(emptyView()),
    serviceVersion: null,
    lastSelfCheckUtcMs: null,
    runningApps: [],
    failClosedAcknowledged: false,
    helloDetected: false,
    update: {
      channel: "stable",
      autoCheck: true,
      status: "idle",
      currentVersion: "",
      availableVersion: null,
      notes: "",
      publishedAt: null,
      lastCheckedUtcMs: null,
      isDowngrade: false,
      error: null,
    },
  };
}

class FakeBridge implements IpcBridge {
  readonly kind = FAKE_BRIDGE;
  private view = emptyView();
  private listeners = new Set<(view: OwnerView) => void>();
  private effective = 'hotkey = "Ctrl+Alt+Shift+L"\n';
  private pending: string | null = null;

  constructor() {
    window.__SOFTLOCK_PUSH_STATE__ = (state: string) => {
      const locked = state !== "Unlocked";
      this.view = {
        ...this.view,
        serviceRunning: true,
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

  async setPin(pin: string): Promise<OwnerView> {
    if ([...pin].length < MIN_PIN_LEN) {
      this.view = { ...this.view, fieldError: "too-short" };
      this.emit();
      return this.view;
    }
    if (window.__SOFTLOCK_PIN_RESULT__ === "needs-confirmation") {
      this.view = { ...this.view, fieldError: "confirmation-needed" };
      this.emit();
      return this.view;
    }
    if (!this.view.serviceRunning) {
      this.view = { ...failClosed(this.view), fieldError: null };
      this.emit();
      return this.view;
    }
    this.savedFakePin = pin;
    this.view = {
      ...this.view,
      fieldError: null,
      setPinCount: this.view.setPinCount + 1,
      serviceStop: false,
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
    if (this.view.locked || !this.view.serviceRunning) {
      this.view = {
        ...this.view,
        configErrors: ui.lockedBanner,
        settingsSaved: false,
      };
      this.emit();
      return this.view;
    }
    const errors = validateSettingsClient(settings);
    if (errors.length > 0) {
      this.view = {
        ...this.view,
        configErrors: errors.join("\n"),
        settingsSaved: false,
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

  private emit() {
    for (const listener of this.listeners) {
      listener(this.view);
    }
  }
}

const KNOWN_STATES = new Set([
  "Unlocked",
  "Locked",
  "Arming",
  "Unlocking",
  "FailingClosed",
  "OsLocked",
  "Recovering",
]);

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
  private view: OwnerView = tauriInitialView();
  private listeners = new Set<(view: OwnerView) => void>();
  private seq = 0;
  private lastSeqDtoKey: string | null = null;
  private publisherId: string | null = null;
  private supersededPublishers = new Set<string>();
  private generation = 0;
  private ownerEventGen = 0;

  private captureFence(): { gen: number; ownerEventGen: number } {
    return { gen: this.generation, ownerEventGen: this.ownerEventGen };
  }

  private isFenceCurrent(fence: { gen: number; ownerEventGen: number }): boolean {
    return fence.gen === this.generation && fence.ownerEventGen === this.ownerEventGen;
  }

  current(): OwnerView {
    return this.view;
  }

  subscribe(onChange: (view: OwnerView) => void): () => void {
    this.listeners.add(onChange);
    onChange(this.view);
    const gen = ++this.generation;
    this.seq = 0;
    this.lastSeqDtoKey = null;
    void this.startSession(gen);
    return () => {
      this.listeners.delete(onChange);
    };
  }

  private async startSession(gen: number) {
    await this.listen(gen);
    if (gen !== this.generation) return;
    await this.refresh(gen);
  }

  async lock(source: LockSourceName): Promise<OwnerView> {
    if (source !== "App") {
      return this.view;
    }
    const fence = this.captureFence();
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("lock_from_app");
      if (!this.isFenceCurrent(fence)) return this.view;
      this.apply(dto);
    } catch {
      if (!this.isFenceCurrent(fence)) return this.view;
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  async hardLock(): Promise<OwnerView> {
    const fence = this.captureFence();
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("lock_for_real");
      if (!this.isFenceCurrent(fence)) return this.view;
      this.apply(dto);
      this.view = { ...this.view, hardLockCount: this.view.hardLockCount + 1 };
    } catch {
      if (!this.isFenceCurrent(fence)) return this.view;
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  async setPin(pin: string): Promise<OwnerView> {
    if ([...pin].length < MIN_PIN_LEN) {
      this.view = { ...this.view, fieldError: "too-short" };
      this.emit();
      return this.view;
    }
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const outcome = await invoke<{ accepted: boolean; field_error: string | null }>("set_pin", {
        pin,
      });
      this.view = {
        ...this.view,
        fieldError: outcome.field_error,
        setPinCount: outcome.accepted ? this.view.setPinCount + 1 : this.view.setPinCount,
      };
      if (!outcome.accepted && outcome.field_error === null) {
        this.view = failClosed(this.view);
      }
    } catch {
      this.view = failClosed({ ...this.view, fieldError: null });
    }
    this.emit();
    return this.view;
  }

  async saveSettings(settings: UserSettings): Promise<OwnerView> {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const outcome = await invoke<SettingsSaveDto>("save_settings", { settings });
      this.view = {
        ...this.view,
        settings: outcome.settings,
        configHotkey: outcome.settings.lock.hotkey,
        configErrors: outcome.errors.join("\n"),
        configResult: outcome.applied ? "Applied" : "",
        settingsSaved: outcome.applied,
      };
    } catch {
      this.view = failClosed(this.view);
    }
    this.emit();
    return this.view;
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
    const pending = this.view.pendingConfirmation;
    if (!pending || !approved) {
      return this.cancelSensitiveConfirmation();
    }
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("save_settings", { settings: pending.settings });
      this.view = {
        ...this.view,
        settings: cloneSettings(pending.settings),
        pendingConfirmation: null,
        confirmError: null,
        settingsSaved: true,
      };
      this.emit();
    } catch {
      this.view = {
        ...this.view,
        pendingConfirmation: null,
        confirmError: ui.confirmSensitiveFailed,
        settingsSaved: false,
      };
      this.emit();
    }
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

  private async acceptOnService() {
    const fence = this.captureFence();
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("accept_config");
      if (!this.isFenceCurrent(fence)) return;
      this.apply(dto);
      const afterApplyFence = this.captureFence();
      const settings = await invoke<UserSettings>("get_settings");
      if (!this.isFenceCurrent(afterApplyFence)) return;
      if (!this.view.locked && !this.view.configOffer) {
        this.view = { ...this.view, settings, configResult: "Applied" };
        this.emit();
      }
    } catch {
      if (!this.isFenceCurrent(fence)) return;
      this.view = failClosed(this.view);
      this.emit();
    }
  }

  private async declineOnService() {
    const fence = this.captureFence();
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("decline_config");
      if (!this.isFenceCurrent(fence)) return;
      this.apply(dto);
      this.view = { ...this.view, configResult: "Kept" };
      this.emit();
    } catch {
      if (!this.isFenceCurrent(fence)) return;
      this.view = failClosed(this.view);
      this.emit();
    }
  }

  quit(): OwnerView {
    this.view = { ...this.view, quit: true, serviceStop: false };
    this.emit();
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
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<UpdateDto>("check_updates");
      this.applyUpdate(dto);
    } catch {
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  async installUpdate(confirmDowngrade: boolean): Promise<OwnerView> {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<UpdateDto>("install_update", {
        confirmDowngrade,
      });
      this.applyUpdate(dto);
    } catch {
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  async setUpdateChannel(channel: UpdateChannelName): Promise<OwnerView> {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<UpdateDto>("set_update_channel", { channel });
      this.applyUpdate(dto);
    } catch {
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  async setUpdateAutoCheck(autoCheck: boolean): Promise<OwnerView> {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<UpdateDto>("set_update_auto_check", { autoCheck });
      this.applyUpdate(dto);
    } catch {
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  private applyUpdate(dto: UpdateDto) {
    const channel: UpdateChannelName = dto.channel === "dev" ? "dev" : "stable";
    this.view = {
      ...this.view,
      update: {
        channel,
        autoCheck: dto.auto_check,
        status: dto.status as UpdateView["status"],
        currentVersion: dto.current_version,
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

  private async refresh(gen: number) {
    const fence = { gen, ownerEventGen: this.ownerEventGen };
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("owner_view");
      if (gen !== this.generation) return;
      if (this.isFenceCurrent(fence)) {
        this.apply(dto, { trustedEstablish: true });
      }
      const childFence = this.captureFence();
      const settings = await invoke<UserSettings>("get_settings");
      if (!this.isFenceCurrent(childFence)) return;
      this.view = { ...this.view, settings };
      this.emit();
      const upd = await invoke<UpdateDto>("update_state");
      if (!this.isFenceCurrent(childFence)) return;
      this.applyUpdate(upd);
    } catch {
      if (!this.isFenceCurrent(fence)) return;
      this.view = failClosed(this.view);
      this.emit();
    }
  }

  private async listen(gen: number) {
    try {
      const { listen } = await import("@tauri-apps/api/event");
      await listen<ViewDto>("owner-view", (event) => {
        if (gen !== this.generation) return;
        this.apply(event.payload, { fromEvent: true });
      });
      await listen<void>("owner-session", () => {
        if (gen !== this.generation) return;
        ++this.ownerEventGen;
        void this.refresh(gen);
      });
      await listen<UpdateDto>("update-state", (event) => {
        if (gen !== this.generation) return;
        this.applyUpdate(event.payload);
      });
    } catch {
      if (gen !== this.generation) return;
      this.view = failClosed(this.view);
      this.emit();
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
    if (dto?.seq !== undefined && (!Number.isSafeInteger(dto.seq) || dto.seq < 0)) {
      if (options.fromEvent) {
        ++this.ownerEventGen;
      }
      this.view = failClosed(this.view);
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
      KNOWN_STATES.has(dto.state) &&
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
            this.view = failClosed(this.view);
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
      if (dto.seq === this.seq && this.lastSeqDtoKey !== null) {
        if (dtoKey === this.lastSeqDtoKey) return;
        // Contradictory duplicate sequence: fail closed instead of overwriting with unverified state.
        if (options.fromEvent) {
          ++this.ownerEventGen;
        }
        this.view = failClosed(this.view);
        this.emit();
        return;
      }
      this.seq = dto.seq;
      this.lastSeqDtoKey = dtoKey;
    }
    if (options.fromEvent) {
      ++this.ownerEventGen;
    }
    const state = known ? dto.state : "Unknown";
    const source = dto.lock_source;
    const sources =
      source && !this.view.sources.split(",").includes(source)
        ? this.view.sources
          ? `${this.view.sources},${source}`
          : source
        : this.view.sources;
    const configOffer = known ? (dto.config_offer ?? this.view.configOffer) : false;
    this.view = {
      ...this.view,
      serviceRunning: connected,
      locked: state !== "Unlocked",
      state,
      lockSource: known ? source : null,
      sources,
      serviceVersion: known ? (dto.service_version ?? null) : null,
      lastSelfCheckUtcMs: known ? (dto.last_self_check_utc_ms ?? null) : null,
      serviceStop: false,
      notice: dto.notice ?? this.view.notice,
      configErrors: dto.config_errors ?? this.view.configErrors,
      configOffer,
      configHotkey: dto.config_hotkey ?? this.view.configHotkey,
      editing: state === "Unlocked" && !configOffer,
    };
    this.emit();
  }

  private emit() {
    for (const listener of this.listeners) {
      listener(this.view);
    }
  }
}

interface ViewDto {
  seq?: number;
  publisher_id?: string;
  transport?: string;
  service_running: boolean;
  locked: boolean;
  state: string;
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
