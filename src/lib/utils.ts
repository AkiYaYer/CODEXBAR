import { Activity, Code, HelpCircle, type LucideIcon } from "lucide-react";
import { clsx, type ClassValue } from "clsx";

import type { ProviderStatus } from "@/types";

export function cn(...inputs: ClassValue[]) {
  return clsx(inputs);
}

export function getStatusColor(status: ProviderStatus): string {
  switch (status) {
    case "ok":
      return "text-success";
    case "warning":
      return "text-warning";
    case "error":
      return "text-danger";
    default:
      return "text-neutral";
  }
}

export function getStatusGradient(status: ProviderStatus): string {
  switch (status) {
    case "ok":
      return "from-success/80 to-success/40";
    case "warning":
      return "from-warning/80 to-warning/40";
    case "error":
      return "from-danger/80 to-danger/40";
    default:
      return "from-neutral/80 to-neutral/40";
  }
}

export function getStatusGlow(status: ProviderStatus): string {
  switch (status) {
    case "ok":
      return "shadow-glow-success";
    case "warning":
      return "shadow-[0_0_20px_rgba(255,214,0,0.3)]";
    case "error":
      return "shadow-glow-danger";
    default:
      return "";
  }
}

export function formatRelativeTime(isoString: string): string {
  const now = Date.now();
  const then = new Date(isoString).getTime();
  const diffMs = now - then;

  if (Number.isNaN(then)) {
    return "--";
  }

  if (diffMs < 60 * 1000) return "刚刚";
  if (diffMs < 60 * 60 * 1000) return `${Math.floor(diffMs / 60000)} 分钟前`;
  if (diffMs < 24 * 60 * 60 * 1000) {
    return `${Math.floor(diffMs / 3600000)} 小时前`;
  }
  return `${Math.floor(diffMs / 86400000)} 天前`;
}

export function getProviderIcon(iconName: string): LucideIcon {
  switch (iconName) {
    case "Activity":
      return Activity;
    case "Code":
      return Code;
    default:
      return HelpCircle;
  }
}
