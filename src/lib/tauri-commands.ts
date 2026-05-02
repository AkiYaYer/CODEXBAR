import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AllUsageData, AppConfig, TaskbarWidgetPosition } from "../types";

/** 获取所有 Provider 的用量数据 */
export async function fetchAllUsage(): Promise<AllUsageData> {
  return invoke<AllUsageData>("fetch_all_usage");
}

/** 获取应用配置 */
export async function getAppConfig(): Promise<AppConfig> {
  return invoke<AppConfig>("get_config");
}

/** 更新应用配置 */
export async function updateAppConfig(config: AppConfig): Promise<void> {
  return invoke<void>("update_config", { config });
}

/** 手动刷新所有 Provider */
export async function refreshAllProviders(): Promise<void> {
  return invoke<void>("refresh_providers");
}

/** 保存任务栏悬浮窗位置 */
export async function saveTaskbarWidgetPosition(
  position: TaskbarWidgetPosition
): Promise<void> {
  return invoke<void>("save_taskbar_widget_position", { position });
}

/** 监听用量数据更新事件 */
export async function onUsageUpdated(
  callback: (data: AllUsageData) => void
): Promise<UnlistenFn> {
  return listen<AllUsageData>("usage-updated", (event) => {
    callback(event.payload);
  });
}

/** 监听配置更新事件 */
export async function onConfigUpdated(
  callback: (config: AppConfig) => void
): Promise<UnlistenFn> {
  return listen<AppConfig>("config-updated", (event) => {
    callback(event.payload);
  });
}

/** 监听错误事件 */
export async function onErrorOccurred(
  callback: (message: string) => void
): Promise<UnlistenFn> {
  return listen<string>("error-occurred", (event) => {
    callback(event.payload);
  });
}
