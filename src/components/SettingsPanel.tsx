import { useEffect, useState, type MouseEvent } from "react";
import { motion } from "framer-motion";
import { ArrowLeft, RotateCcw, Save } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";

import { useProviderStore } from "@/stores/providerStore";
import {
  DEFAULT_APP_CONFIG,
  PROVIDER_LABELS,
  REFRESH_OPTIONS,
  type AppConfig,
  type ProviderId,
} from "@/types";
import { cn } from "@/lib/utils";

interface HeaderDraftState {
  antigravity: string;
  codex: string;
}

const PROVIDER_IDS: ProviderId[] = ["antigravity", "codex"];

function stringifyHeaders(headers: Record<string, string>): string {
  return JSON.stringify(headers, null, 2);
}

function parseHeadersInput(input: string): Record<string, string> {
  const trimmed = input.trim();

  if (!trimmed) {
    return {};
  }

  const parsed = JSON.parse(trimmed) as unknown;
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw new Error("Headers 必须是 JSON 对象，例如 {\"authorization\": \"Bearer ...\"}");
  }

  const headers = Object.entries(parsed).reduce<Record<string, string>>((acc, [key, value]) => {
    if (typeof value !== "string") {
      throw new Error(`Header "${key}" 的值必须是字符串`);
    }
    acc[key] = value;
    return acc;
  }, {});

  return headers;
}

export function SettingsPanel() {
  const { config, activePanel, setActivePanel, saveConfig } = useProviderStore();
  const [localConfig, setLocalConfig] = useState<AppConfig>(config);
  const [headerDrafts, setHeaderDrafts] = useState<HeaderDraftState>({
    antigravity: stringifyHeaders(config.providerAuth.antigravity.headers),
    codex: stringifyHeaders(config.providerAuth.codex.headers),
  });
  const [validationError, setValidationError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setLocalConfig(config);
    setHeaderDrafts({
      antigravity: stringifyHeaders(config.providerAuth.antigravity.headers),
      codex: stringifyHeaders(config.providerAuth.codex.headers),
    });
    setValidationError(null);
  }, [config]);

  const handleHeaderMouseDown = async (event: MouseEvent<HTMLDivElement>) => {
    if (event.button !== 0) {
      return;
    }

    const target = event.target as HTMLElement;
    if (target.closest("button")) {
      return;
    }

    await getCurrentWindow().startDragging();
  };

  const handleSave = async () => {
    try {
      const nextConfig: AppConfig = {
        ...localConfig,
        providerAuth: {
          antigravity: {
            headers: parseHeadersInput(headerDrafts.antigravity),
          },
          codex: {
            headers: parseHeadersInput(headerDrafts.codex),
          },
        },
      };
      await persistConfig(nextConfig, { showSavingIndicator: true });
    } catch (error) {
      setValidationError(error instanceof Error ? error.message : String(error));
    }
  };

  const persistConfig = async (
    nextConfig: AppConfig,
    options: { showSavingIndicator?: boolean } = {}
  ) => {
    const { showSavingIndicator = false } = options;

    if (showSavingIndicator) {
      setSaving(true);
    }

    setValidationError(null);
    const saved = await saveConfig(nextConfig);

    if (saved) {
      setLocalConfig(nextConfig);
    } else {
      setValidationError("配置保存失败，请重试");
    }

    if (showSavingIndicator) {
      setSaving(false);
    }

    return saved;
  };

  const handleReset = () => {
    setLocalConfig(DEFAULT_APP_CONFIG);
    setHeaderDrafts({
      antigravity: stringifyHeaders(DEFAULT_APP_CONFIG.providerAuth.antigravity.headers),
      codex: stringifyHeaders(DEFAULT_APP_CONFIG.providerAuth.codex.headers),
    });
    setValidationError(null);
  };

  const isActive = activePanel === "settings";

  return (
    <motion.div
      initial={false}
      animate={{ 
        opacity: isActive ? 1 : 0, 
        x: isActive ? 0 : 20,
        scale: isActive ? 1 : 0.98,
        pointerEvents: isActive ? "auto" : "none",
        zIndex: isActive ? 10 : 0
      }}
      transition={{ duration: 0.4, ease: [0.16, 1, 0.3, 1] }}
      className="absolute inset-0 flex h-full flex-col bg-surface-100/30 backdrop-blur-md"
    >
        <div
          onMouseDown={handleHeaderMouseDown}
          className="flex items-center gap-3 px-4 pt-4 pb-3 select-none cursor-grab active:cursor-grabbing"
        >
          <button
            onClick={() => setActivePanel("usage")}
            className={cn(
              "flex h-7 w-7 items-center justify-center rounded-lg",
              "text-content-secondary hover:text-content",
              "hover:bg-white/[0.06] transition-all duration-200"
            )}
          >
            <ArrowLeft className="h-4 w-4" />
          </button>
          <span className="text-heading">设置</span>
        </div>

        <div className="mx-4 h-px bg-gradient-to-r from-transparent via-white/10 to-transparent" />

        <div className="flex-1 overflow-y-auto px-4 py-3 space-y-5">
          {validationError && (
            <div className="rounded-lg bg-danger/10 px-3 py-2 text-[12px] text-danger border border-danger/30 shadow-[0_0_15px_rgba(255,82,82,0.15)] flex items-center">
              {validationError}
            </div>
          )}

          <div className="glass-card p-4">
            <h3 className="text-subheading text-content mb-3 font-semibold tracking-wide">刷新频率</h3>
            <div className="grid grid-cols-4 gap-1 p-1 bg-black/40 rounded-xl border border-white/[0.04] relative">
              {REFRESH_OPTIONS.map((option) => {
                const isActive = localConfig.refreshInterval === option.value;
                return (
                  <button
                    key={option.value}
                    onClick={() =>
                      setLocalConfig({
                        ...localConfig,
                        refreshInterval: option.value,
                      })
                    }
                    className={cn(
                      "relative rounded-lg px-2 py-1.5 text-[11px] font-bold transition-colors duration-300 z-10",
                      isActive ? "text-white" : "text-content-secondary hover:text-white"
                    )}
                  >
                    {isActive && (
                      <motion.div
                        layoutId="active-interval"
                        className="absolute inset-0 bg-primary-500/20 border border-primary-500/40 rounded-lg shadow-glow -z-10"
                        transition={{ type: "spring", stiffness: 500, damping: 30 }}
                      />
                    )}
                    <span className="relative z-10">{option.label}</span>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="glass-card p-4">
            <div className="flex items-center justify-between mb-3">
              <h3 className="text-subheading text-content font-semibold tracking-wide">任务栏悬浮窗</h3>
              <button
                onClick={async () => {
                  const previousConfig = localConfig;
                  const nextConfig = {
                    ...previousConfig,
                    showTaskbarWidget: !previousConfig.showTaskbarWidget,
                  };
                  setLocalConfig(nextConfig);
                  const saved = await persistConfig(nextConfig);
                  if (!saved) {
                    setLocalConfig(previousConfig);
                  }
                }}
                className={cn(
                  "relative flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full transition-colors duration-300",
                  localConfig.showTaskbarWidget ? "bg-primary-500 shadow-glow" : "bg-black/50 border border-white/[0.1] hover:bg-black/30"
                )}
              >
                <motion.div
                  initial={false}
                  animate={{ x: localConfig.showTaskbarWidget ? 18 : 2 }}
                  transition={{ type: "spring", stiffness: 600, damping: 35 }}
                  className="h-3.5 w-3.5 rounded-full bg-white shadow-sm"
                />
              </button>
            </div>
            <p className="text-[11px] text-content-muted leading-relaxed mb-4">
              在屏幕右下角任务栏区域上方显示一个独立的用量监控条。
            </p>

            <div className="flex items-center justify-between opacity-90 pl-1 border-l-2 border-primary-500/30">
              <span className="text-[12px] text-content font-medium">锁定悬浮窗位置</span>
              <button
                onClick={async () => {
                  const previousConfig = localConfig;
                  const nextConfig = {
                    ...previousConfig,
                    lockTaskbarWidget: !previousConfig.lockTaskbarWidget,
                  };
                  setLocalConfig(nextConfig);
                  const saved = await persistConfig(nextConfig);
                  if (!saved) {
                    setLocalConfig(previousConfig);
                  }
                }}
                disabled={!localConfig.showTaskbarWidget}
                className={cn(
                  "relative flex h-4 w-8 shrink-0 cursor-pointer items-center rounded-full transition-colors duration-300",
                  !localConfig.showTaskbarWidget ? "opacity-50 cursor-not-allowed" : "",
                  localConfig.lockTaskbarWidget ? "bg-primary-500/80" : "bg-black/50 border border-white/[0.1] hover:bg-black/30"
                )}
              >
                <motion.div
                  initial={false}
                  animate={{ x: localConfig.lockTaskbarWidget ? 16 : 2 }}
                  transition={{ type: "spring", stiffness: 600, damping: 35 }}
                  className="h-2.5 w-2.5 rounded-full bg-white/90 shadow-sm"
                />
              </button>
            </div>

            <div className="mt-3 flex items-center justify-between opacity-90 pl-1 border-l-2 border-primary-500/20">
              <span className="text-[12px] text-content font-medium">显示拖动调试日志</span>
              <button
                onClick={async () => {
                  const previousConfig = localConfig;
                  const nextConfig = {
                    ...previousConfig,
                    showTaskbarWidgetDebugLog: !previousConfig.showTaskbarWidgetDebugLog,
                  };
                  setLocalConfig(nextConfig);
                  const saved = await persistConfig(nextConfig);
                  if (!saved) {
                    setLocalConfig(previousConfig);
                  }
                }}
                className={cn(
                  "relative flex h-4 w-8 shrink-0 cursor-pointer items-center rounded-full transition-colors duration-300",
                  localConfig.showTaskbarWidgetDebugLog
                    ? "bg-primary-500/80"
                    : "bg-black/50 border border-white/[0.1] hover:bg-black/30"
                )}
              >
                <motion.div
                  initial={false}
                  animate={{ x: localConfig.showTaskbarWidgetDebugLog ? 16 : 2 }}
                  transition={{ type: "spring", stiffness: 600, damping: 35 }}
                  className="h-2.5 w-2.5 rounded-full bg-white/90 shadow-sm"
                />
              </button>
            </div>
          </div>

          <div className="glass-card p-4">
            <h3 className="text-subheading text-content mb-3 font-semibold tracking-wide">Provider 管理</h3>
            <div className="space-y-3">
              {PROVIDER_IDS.map((providerId) => {
                const enabled = localConfig.enabledProviders.includes(providerId);
                return (
                  <div
                    key={providerId}
                    className="flex items-center justify-between rounded-lg bg-white/[0.02] border border-white/[0.02] px-3 py-2.5 transition-all hover:bg-white/[0.04]"
                  >
                    <div className="flex items-center gap-2.5">
                      <div
                        className={cn(
                          "h-2 w-2 rounded-full transition-all duration-300",
                          enabled ? "bg-success shadow-[0_0_8px_rgba(0,230,118,0.7)]" : "bg-neutral"
                        )}
                      />
                      <span className="text-[12px] text-content font-medium opacity-90">{PROVIDER_LABELS[providerId]}</span>
                    </div>
                    <button
                      onClick={() => {
                        setLocalConfig({
                          ...localConfig,
                          enabledProviders: enabled
                            ? localConfig.enabledProviders.filter((provider) => provider !== providerId)
                            : [...localConfig.enabledProviders, providerId],
                        });
                      }}
                      className={cn(
                        "relative flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full transition-colors duration-300",
                        enabled ? "bg-primary-500 shadow-glow" : "bg-black/50 border border-white/[0.1] hover:bg-black/30"
                      )}
                    >
                      <motion.div
                        initial={false}
                        animate={{ x: enabled ? 18 : 2 }}
                        transition={{ type: "spring", stiffness: 600, damping: 35 }}
                        className="h-3.5 w-3.5 rounded-full bg-white shadow-sm"
                      />
                    </button>
                  </div>
                );
              })}
            </div>
          </div>

          <div className="glass-card p-4">
            <h3 className="text-subheading text-content font-semibold tracking-wide mb-2">凭证配置</h3>
            <p className="text-[11px] text-content-muted leading-relaxed mb-4 border-l-2 border-primary-500/50 pl-2">
              填写 JSON 对象设置请求头。<br/>Codex 留空会自动读取本机 auth.json，Antigravity 通常填 {} 即可自动探测本地服务。
            </p>
            <div className="space-y-4">
              {PROVIDER_IDS.map((providerId) => (
                <div key={providerId} className="group relative">
                  <div className="absolute -inset-x-2 -inset-y-3 bg-white/[0.02] rounded-xl opacity-0 transition-opacity duration-300 group-focus-within:opacity-100 pointer-events-none" />
                  <div className="mb-1.5 flex items-center justify-between px-1 relative z-10">
                    <span className="text-[11px] font-medium text-content/80 group-focus-within:text-primary-300 transition-colors duration-300">
                      {PROVIDER_LABELS[providerId]}
                    </span>
                  </div>
                  <textarea
                    value={headerDrafts[providerId]}
                    onChange={(event) =>
                      setHeaderDrafts({
                        ...headerDrafts,
                        [providerId]: event.target.value,
                      })
                    }
                    rows={4}
                    spellCheck={false}
                    className={cn(
                      "relative z-10 w-full rounded-xl border border-white/[0.06] bg-black/40 px-3 py-2.5 shadow-inner",
                      "font-mono text-[11px] text-content outline-none transition-all duration-300",
                      "hover:border-white/[0.15] focus:bg-black/60",
                      validationError
                        ? "focus:border-danger/60 focus:ring-2 focus:ring-danger/20"
                        : "focus:border-primary-500/50 focus:ring-2 focus:ring-primary-500/15"
                    )}
                  />
                </div>
              ))}
            </div>
          </div>

          <div className="glass-card p-3">
            <h3 className="text-subheading text-content mb-2">关于</h3>
            <p className="text-[11px] text-content-muted leading-relaxed">
              CodexBar — Windows 系统托盘 AI 用量监控工具。
              <br />
              基于 Tauri 2 + React 构建。灵感来自 steipete/CodexBar。
            </p>
          </div>
        </div>

        <div className="flex items-center justify-between px-4 py-3 border-t border-white/[0.04]">
          <button
            onClick={handleReset}
            className={cn(
              "flex items-center gap-1.5 rounded-lg px-3 py-1.5",
              "text-[12px] text-content-muted",
              "hover:text-content hover:bg-white/[0.08] active:scale-95",
              "transition-all duration-300"
            )}
          >
            <RotateCcw className="h-3.5 w-3.5" />
            <span>恢复默认</span>
          </button>
          <button
            onClick={handleSave}
            disabled={saving}
            className={cn(
              "flex items-center gap-1.5 rounded-lg px-4 py-1.5",
              "text-[12px] font-medium",
              "bg-gradient-to-r from-primary-500 to-primary-600 text-white",
              "hover:from-primary-400 hover:to-primary-500 hover:shadow-[0_0_20px_rgba(3,169,244,0.4)] active:scale-[0.97]",
              "shadow-glow transition-all duration-300",
              "disabled:opacity-50 disabled:cursor-not-allowed disabled:hover:scale-100 disabled:hover:shadow-none"
            )}
          >
            <Save className="h-3.5 w-3.5" />
            <span>{saving ? "保存中..." : "保存"}</span>
          </button>
        </div>
    </motion.div>
  );
}
