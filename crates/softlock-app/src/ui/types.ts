/**
 * Read-only view-model types for B-03A production UI components.
 * All data is injected by the caller; no sample defaults or fixture claims live in src/ui.
 */

import type { IconName } from "./Icon.svelte";

export type UiTone = "accent" | "good" | "warn" | "bad";

export interface NavItemMeta {
  icon?: IconName;
  subtitle?: string;
  group?: string;
}

export const UI_ROUTES = [
  "Home",
  "Readiness",
  "Lock screen",
  "Unlock methods",
  "Session",
  "Shortcuts",
  "Recovery",
  "Updates",
  "About",
] as const;

export type UiRoute = (typeof UI_ROUTES)[number];

export type AvailabilityState =
  | "ready"
  | "loading"
  | "unknown"
  | "locked"
  | "conflict"
  | "error";

export interface StatusSummary {
  label: string;
  tone: UiTone;
  headline: string;
  detail: string;
  state: AvailabilityState;
}

export interface LockScreenAppearanceModel {
  displayMode: "Opaque" | "Dimmed" | "See-through";
  backgroundColor: string;
  textColor: string;
  textOpacity: number;
  dimming: number;
  showClock: boolean;
  clock24Hour: boolean;
  showDate: boolean;
  showHint: boolean;
  publicMessage: string;
  preferredMethodLabel?: string | null;
  previewLabel?: string;
  previewTime12?: string;
  previewTime24?: string;
  previewDate?: string;
}

export interface HomeViewModel {
  status: StatusSummary;
  appearance: Pick<LockScreenAppearanceModel, "displayMode" | "backgroundColor" | "textColor">;
  canStart: boolean;
  startPending?: boolean;
  startBlockedReason?: string;
  canDefaultOsLock: boolean;
  hasConflict?: boolean;
  secondaryRoute: "Readiness" | "Recovery";
  secondaryLabel: string;
}

export interface ReadinessItemModel {
  label: string;
  value: string;
  description?: string;
  tone?: UiTone;
}

export interface SettingsViewModel {
  status: StatusSummary;
  editable: boolean;
  dirty: boolean;
  saveBlockedReason?: string;
  notice?: string;
  noticeTone?: UiTone;
  errorMessage?: string;
  readinessBefore: ReadinessItemModel[];
  readinessDuring: ReadinessItemModel[];
  lockScreen: LockScreenAppearanceModel;
  unlockMethods: {
    preferredMethod: string;
    availableMethods: readonly string[];
    pinConfigured: boolean | null;
    enrollmentSummary: string;
  };
  session: {
    keepAwake: boolean;
    displayPower: string;
    displayPowerOptions: readonly string[];
    notifyOnNetworkDrop: boolean;
    telemetrySummary: string;
    pausedAppsSummary: string;
    pausedAppsEmptyAction?: string;
    hardeningSummary: string;
  };
  shortcuts: {
    lockChord: string;
    availableChords: readonly string[];
    startInTraySummary: string;
    takeoverSummary: string;
  };
  recovery: {
    guidance: string;
    lastServiceResponse: string;
    canRetry: boolean;
    canExportDiagnostics: boolean;
  };
  updates: {
    channel: string;
    availableChannels: readonly string[];
    autoCheck: boolean;
    installedVersion: string;
    lastChecked: string;
    updateStatusSummary: string;
    canCheck: boolean;
  };
}

export interface AboutViewModel {
  appVersion: string;
  serviceVersion: string | null;
  licenseLabel: string;
}
