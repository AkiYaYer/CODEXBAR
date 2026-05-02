import { type MouseEvent } from "react";
import { motion } from "framer-motion";
import {
  RefreshCw,
  Settings,
  X,
  Zap,
  Activity,
} from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useProviderStore } from "@/stores/providerStore";
import { ProviderCard } from "./ProviderCard";
import { formatRelativeTime, cn } from "@/lib/utils";

export function TrayPanel() {
  const {
    providers,
    refreshing,
    updatedAt,
    error,
    activePanel,
    setActivePanel,
    handleRefresh,
  } = useProviderStore();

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

  const isActive = activePanel === "usage";

  return (
    <motion.div
      initial={false}
      animate={{ 
        opacity: isActive ? 1 : 0, 
        x: isActive ? 0 : -20,
        scale: isActive ? 1 : 0.98,
        pointerEvents: isActive ? "auto" : "none",
        zIndex: isActive ? 10 : 0
      }}
      transition={{ duration: 0.4, ease: [0.16, 1, 0.3, 1] }}
      className="absolute inset-0 flex h-full flex-col"
    >
          {/* Header */}
          <div
            onMouseDown={handleHeaderMouseDown}
            className="flex items-center justify-between px-4 pt-4 pb-3 select-none cursor-grab active:cursor-grabbing"
          >
            <div className="flex items-center gap-2">
              <div className="flex h-6 w-6 items-center justify-center rounded-md bg-gradient-to-br from-primary-400 to-primary-600">
                <Zap className="h-3.5 w-3.5 text-white" />
              </div>
              <span className="text-heading neon-text tracking-wide">
                CodexBar
              </span>
            </div>
            <div className="flex items-center gap-2">
              {updatedAt && (
                <span className="text-[11px] text-content-muted">
                  {formatRelativeTime(updatedAt)}
                </span>
              )}
              <button
                onClick={handleRefresh}
                className={cn(
                  "flex h-7 w-7 items-center justify-center rounded-lg",
                  "text-content-secondary hover:text-primary-400",
                  "hover:bg-white/[0.06] transition-all duration-200"
                )}
                title="刷新"
              >
                <RefreshCw
                  className={cn(
                    "h-3.5 w-3.5",
                    refreshing && "animate-spin"
                  )}
                />
              </button>
            </div>
          </div>

          {/* Divider */}
          <div className="mx-4 h-px bg-gradient-to-r from-transparent via-primary-500/30 to-transparent" />

          {/* Provider List */}
          <div className="flex-1 overflow-y-auto px-4 py-3 space-y-2">
            {error && (
              <div className="rounded-lg bg-danger/10 px-3 py-2 text-[12px] text-danger">
                {error}
              </div>
            )}

            {providers.length === 0 && !error && (
              <div className="flex flex-col items-center justify-center py-8 text-content-muted text-[12px]">
                <Activity className="mb-2 h-8 w-8 opacity-30" />
                <span>暂无用量数据</span>
                <span className="mt-1 text-[11px]">请检查 Provider 配置</span>
              </div>
            )}

            {providers.map((provider, index) => (
              <ProviderCard
                key={provider.provider}
                provider={provider}
                index={index}
              />
            ))}
          </div>

          {/* Footer */}
          <div className="flex items-center justify-between px-4 py-3 border-t border-white/[0.04]">
            <button
              onClick={() => setActivePanel("settings")}
              className={cn(
                "flex items-center gap-1.5 rounded-lg px-3 py-1.5",
                "text-[12px] text-content-secondary",
                "hover:text-content hover:bg-white/[0.06]",
                "transition-all duration-200"
              )}
            >
              <Settings className="h-3.5 w-3.5" />
              <span>设置</span>
            </button>
            <button
              onClick={() => getCurrentWindow().minimize()}
              className={cn(
                "flex items-center gap-1.5 rounded-lg px-3 py-1.5",
                "text-[12px] text-content-muted",
                "hover:text-danger hover:bg-danger/10",
                "transition-all duration-200"
              )}
            >
              <X className="h-3.5 w-3.5" />
              <span>关闭</span>
            </button>
          </div>
    </motion.div>
  );
}
