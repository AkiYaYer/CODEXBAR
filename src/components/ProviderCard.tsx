import { motion } from "framer-motion";

import type { UsageInfo } from "@/types";
import { UsageGauge } from "./UsageGauge";
import { CodexDetails } from "./CodexDetails";
import { cn, getProviderIcon, getStatusColor, getStatusGlow } from "@/lib/utils";

interface ProviderCardProps {
  provider: UsageInfo;
  index: number;
}

export function ProviderCard({ provider, index }: ProviderCardProps) {
  const statusColor = getStatusColor(provider.status);
  const glowClass = getStatusGlow(provider.status);
  const Icon = getProviderIcon(provider.icon);

  return (
    <motion.div
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.3, delay: index * 0.05 }}
      className={cn(
        "glass-card glow-border p-3 cursor-pointer transition-all duration-300 hover:-translate-y-0.5",
        provider.status === "error" && glowClass
      )}
    >
      <div className="relative z-10 flex items-center gap-3">
        <div
          className={cn(
            "flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border",
            "bg-white/[0.04] border-white/[0.08]"
          )}
        >
          <Icon className={cn("h-4 w-4", statusColor)} />
        </div>

        <div className="flex min-w-0 flex-1 flex-col gap-1.5">
          {provider.provider === "codex" && provider.details?.windows?.length ? (
            <>
              <div className="flex items-center justify-between mb-1">
                <span className="text-subheading text-content truncate">{provider.label}</span>
              </div>
              <CodexDetails windows={provider.details.windows} />
            </>
          ) : (
            <>
              <div className="flex items-center justify-between">
                <span className="text-subheading text-content truncate">{provider.label}</span>
                <span className={cn("text-heading tabular-nums", statusColor)}>
                  {Math.round(provider.usagePercent)}%
                </span>
              </div>
              
              <UsageGauge percent={provider.usagePercent} status={provider.status} />

              <div className="flex items-center justify-between mt-1">
                <span className="text-[11px] text-content-secondary">
                  {provider.usedText} / {provider.limitText}
                </span>
                <span className="text-[11px] text-content-muted">重置: {provider.resetText}</span>
              </div>
            </>
          )}
        </div>
      </div>

      {provider.errorMessage && (
        <div className="relative z-10 mt-2 rounded-lg bg-danger/10 px-2.5 py-1.5 text-[11px] text-danger">
          {provider.errorMessage}
        </div>
      )}
    </motion.div>
  );
}
