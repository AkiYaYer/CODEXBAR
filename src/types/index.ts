export type ProviderStatus = "ok" | "warning" | "error" | "unknown";
export type ProviderScope = "session" | "period";
export type ProviderId = "antigravity" | "codex";

export interface UsageWindowInfo {
  label: string;
  remainingPercent: number;
  usedPercent: number;
  resetText: string;
}

export interface ProviderDetails {
  windows: UsageWindowInfo[];
}

export interface ProviderCredentialConfig {
  headers: Record<string, string>;
}

export interface ProviderAuthConfig {
  antigravity: ProviderCredentialConfig;
  codex: ProviderCredentialConfig;
}

export interface TaskbarWidgetPosition {
  x: number;
  y: number;
}

export interface UsageInfo {
  provider: string;
  label: string;
  icon: string;
  scope: ProviderScope;
  usagePercent: number;
  trayPercent?: number;
  usedText: string;
  limitText: string;
  resetText: string;
  status: ProviderStatus;
  details?: ProviderDetails;
  errorMessage?: string;
  fetchedAt: string;
}

export interface AllUsageData {
  providers: UsageInfo[];
  updatedAt: string;
}

export interface AppConfig {
  enabledProviders: string[];
  refreshInterval: number;
  providerAuth: ProviderAuthConfig;
  taskbarProvider: string;
  showTaskbarWidget: boolean;
  lockTaskbarWidget: boolean;
  showTaskbarWidgetDebugLog: boolean;
  taskbarWidgetPosition: TaskbarWidgetPosition | null;
}

export const DEFAULT_APP_CONFIG: AppConfig = {
  enabledProviders: ["antigravity", "codex"],
  refreshInterval: 300,
  providerAuth: {
    antigravity: {
      headers: {},
    },
    codex: {
      headers: {},
    },
  },
  taskbarProvider: "codex",
  showTaskbarWidget: false,
  lockTaskbarWidget: false,
  showTaskbarWidgetDebugLog: false,
  taskbarWidgetPosition: null,
};

export const PROVIDER_LABELS: Record<ProviderId, string> = {
  antigravity: "Antigravity",
  codex: "OpenAI Codex",
};

export const REFRESH_OPTIONS = [
  { label: "手动刷新", value: 0 },
  { label: "1 分钟", value: 60 },
  { label: "5 分钟", value: 300 },
  { label: "15 分钟", value: 900 },
] as const;
