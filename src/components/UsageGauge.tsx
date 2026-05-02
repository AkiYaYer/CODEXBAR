import { getStatusGradient, cn } from "@/lib/utils";
import type { ProviderStatus } from "@/types";

interface UsageGaugeProps {
  percent: number;
  status: ProviderStatus;
  size?: "sm" | "md";
}

export function UsageGauge({ percent, status, size = "md" }: UsageGaugeProps) {
  const gradient = getStatusGradient(status);
  // Ensure valid width visually, 0 percent doesn't look completely empty if we cap min at 1 or so, but let's stick to true width
  const width = Math.max(Math.min(percent, 100), 0);
  const isDanger = status === "error" || percent < 10;
  
  const heightClass = size === "sm" ? "h-1.5" : "h-2.5";

  return (
    <div className={cn("w-full rounded-full bg-surface-400/50 overflow-hidden shadow-inner border border-white/[0.02]", heightClass)}>
      <div
        className={cn(
          "h-full rounded-full bg-gradient-to-r transition-all duration-700 ease-out relative flex items-center justify-end",
          gradient,
          isDanger ? "animate-pulse shadow-glow-danger" : "shadow-glow"
        )}
        style={{ width: `${width}%` }}
      >
        <div className="absolute inset-0 shimmer-overlay opacity-40 mix-blend-overlay" />
        {/* Neon Glow Tip at the right edge */}
        {width > 2 && (
          <div className="h-full w-3 bg-white/60 blur-[2px] rounded-full translate-x-1" />
        )}
      </div>
    </div>
  );
}
