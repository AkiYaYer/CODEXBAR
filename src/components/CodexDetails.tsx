import { type UsageWindowInfo } from "@/types";
import { UsageGauge } from "./UsageGauge";
import { cn } from "@/lib/utils";

interface CodexDetailsProps {
  windows: UsageWindowInfo[];
}

export function CodexDetails({ windows }: CodexDetailsProps) {
  return (
    <div className="space-y-3 mt-0.5">
      {windows.map((window) => {
        const isDanger = window.remainingPercent < 10;
        const statusColor = isDanger ? "text-danger" : "text-content";
        const status = isDanger ? "error" : "ok";
        
        return (
          <div key={window.label} className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between">
              <span className="text-[11px] text-content-secondary">{window.label}</span>
              <span className={cn("text-[11px] tabular-nums font-medium", statusColor)}>
                {Math.round(window.remainingPercent)}%
              </span>
            </div>
            
            <UsageGauge percent={window.remainingPercent} status={status} size="sm" />
            
            <div className="flex items-center justify-end">
              <span className="text-[10px] text-content-muted">重置: {window.resetText}</span>
            </div>
          </div>
        );
      })}
    </div>
  );
}
