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

export interface UpdateView {
  channel: UpdateChannelName;
  autoCheck: boolean;
  status: "idle" | "up-to-date" | "available" | "downgrade" | "installing" | "error";
  currentVersion: string;
  availableVersion: string | null;
  notes: string;
  isDowngrade: boolean;
  error: string | null;
}

export interface FakeUpdateEntry {
  version: string;
  notes: string;
  isDowngrade?: boolean;
}

export interface OwnerView {
  serviceRunning: boolean;
  locked: boolean;
  state: string;
  lockSource: string | null;
  sources: string;
  setPinCount: number;
  hardLockCount: number;
  quit: boolean;
  serviceStop: boolean;
  fieldError: string | null;
  notice: string;
  configErrors: string;
  configOffer: boolean;
  configHotkey: string;
  configResult: string;
  editing: boolean;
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
  subscribe(onChange: (view: OwnerView) => void): () => void;
  quit(): OwnerView;
  current(): OwnerView;
  acceptConfig(): OwnerView;
  declineConfig(): OwnerView;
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
  }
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
  const word = view.locked ? ui.statusOn : ui.statusOff;
  return `${product.productName} ${word}`;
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

function emptyView(): OwnerView {
  return {
    serviceRunning: true,
    locked: false,
    state: "Unlocked",
    lockSource: null,
    sources: "",
    setPinCount: 0,
    hardLockCount: 0,
    quit: false,
    serviceStop: false,
    fieldError: null,
    notice: "",
    configErrors: "",
    configOffer: false,
    configHotkey: "Ctrl+Alt+Shift+L",
    configResult: "",
    editing: true,
    update: {
      channel: "stable",
      autoCheck: true,
      status: "idle",
      currentVersion: "0.1.0",
      availableVersion: null,
      notes: "",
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
    state: "Locked",
    editing: false,
    fieldError: previous.fieldError,
    serviceStop: false,
  };
}

class FakeBridge implements IpcBridge {
  readonly kind = FAKE_BRIDGE;
  private view = emptyView();
  private listeners = new Set<(view: OwnerView) => void>();
  private effective = "hotkey = \"Ctrl+Alt+Shift+L\"\n";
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
      this.view = { ...this.view, configErrors: errors };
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
        notice: fallbackNotice(atUtcMs, reason),
      };
      this.emit();
    };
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
    const sources = this.view.sources ? `${this.view.sources},${source}` : source;
    this.view = {
      ...this.view,
      serviceRunning: true,
      locked: true,
      state: "Locked",
      editing: false,
      lockSource: source,
      sources,
      serviceStop: false,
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
    this.view = {
      ...this.view,
      fieldError: null,
      setPinCount: this.view.setPinCount + 1,
      serviceStop: false,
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
      this.view = {
        ...this.view,
        configOffer: false,
        editing: true,
        configHotkey: hotkeyOf(document),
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
    this.view = {
      ...this.view,
      configOffer: false,
      editing: true,
      configHotkey: hotkeyOf(this.effective),
      configResult: applied.kind,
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

class TauriBridge implements IpcBridge {
  readonly kind = TAURI_BRIDGE;
  private view: OwnerView = failClosed(emptyView());
  private listeners = new Set<(view: OwnerView) => void>();

  current(): OwnerView {
    return this.view;
  }

  subscribe(onChange: (view: OwnerView) => void): () => void {
    this.listeners.add(onChange);
    onChange(this.view);
    void this.refresh();
    void this.listen();
    return () => {
      this.listeners.delete(onChange);
    };
  }

  async lock(source: LockSourceName): Promise<OwnerView> {
    if (source !== "App") {
      return this.view;
    }
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("lock_from_app");
      this.apply(dto);
    } catch {
      this.view = failClosed(this.view);
      this.emit();
    }
    return this.view;
  }

  async hardLock(): Promise<OwnerView> {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("lock_for_real");
      this.apply(dto);
      this.view = { ...this.view, hardLockCount: this.view.hardLockCount + 1 };
    } catch {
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

  private async acceptOnService() {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("accept_config");
      this.apply(dto);
      if (!this.view.locked && !this.view.configOffer) {
        this.view = { ...this.view, configResult: "Applied" };
        this.emit();
      }
    } catch {
      this.view = failClosed(this.view);
      this.emit();
    }
  }

  private async declineOnService() {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("decline_config");
      this.apply(dto);
      this.view = { ...this.view, configResult: "Kept" };
      this.emit();
    } catch {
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

  async checkUpdates(): Promise<OwnerView> {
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
        isDowngrade: dto.is_downgrade,
        error: dto.error,
      },
    };
    this.emit();
  }

  private async refresh() {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const dto = await invoke<ViewDto>("owner_view");
      this.apply(dto);
      const upd = await invoke<UpdateDto>("update_state");
      this.applyUpdate(upd);
    } catch {
      this.view = failClosed(this.view);
      this.emit();
    }
  }

  private async listen() {
    try {
      const { listen } = await import("@tauri-apps/api/event");
      await listen<ViewDto>("owner-view", (event) => {
        this.apply(event.payload);
      });
    } catch {
      this.view = failClosed(this.view);
      this.emit();
    }
  }

  private apply(dto: ViewDto) {
    const source = dto.lock_source;
    const sources =
      source && !this.view.sources.split(",").includes(source)
        ? this.view.sources
          ? `${this.view.sources},${source}`
          : source
        : this.view.sources;
    this.view = {
      ...this.view,
      serviceRunning: dto.service_running,
      locked: dto.locked || !dto.service_running,
      state: dto.service_running ? dto.state : "Locked",
      lockSource: source,
      sources,
      serviceStop: false,
      notice: dto.notice ?? this.view.notice,
      configErrors: dto.config_errors ?? this.view.configErrors,
      configOffer: dto.config_offer ?? this.view.configOffer,
      configHotkey: dto.config_hotkey ?? this.view.configHotkey,
      editing: dto.service_running && !dto.locked && !(dto.config_offer ?? this.view.configOffer),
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
  service_running: boolean;
  locked: boolean;
  state: string;
  lock_source: string | null;
  status_line: string;
  service_line: string;
  notice?: string;
  config_errors?: string;
  config_offer?: boolean;
  config_hotkey?: string;
}

interface UpdateDto {
  channel: string;
  auto_check: boolean;
  status: string;
  current_version: string;
  available_version: string | null;
  notes: string;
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
