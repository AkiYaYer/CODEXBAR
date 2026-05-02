import { create } from "zustand";

import { getAppConfig, onUsageUpdated, refreshAllProviders, updateAppConfig } from "../lib/tauri-commands";
import { DEFAULT_APP_CONFIG, type AllUsageData, type AppConfig, type UsageInfo } from "../types";

interface ProviderState {
  providers: UsageInfo[];
  loading: boolean;
  refreshing: boolean;
  updatedAt: string;
  error: string | null;
  config: AppConfig;
  activePanel: "usage" | "settings";
  setProviders: (data: AllUsageData) => void;
  setLoading: (loading: boolean) => void;
  setRefreshing: (refreshing: boolean) => void;
  setError: (error: string | null) => void;
  setConfig: (config: AppConfig) => void;
  setActivePanel: (panel: "usage" | "settings") => void;
  loadConfig: () => Promise<void>;
  saveConfig: (config: AppConfig) => Promise<boolean>;
  fetchInitialData: () => Promise<void>;
  handleRefresh: () => Promise<void>;
  subscribeToEvents: () => Promise<() => void>;
}

export const useProviderStore = create<ProviderState>((set) => ({
  providers: [],
  loading: false,
  refreshing: false,
  updatedAt: "",
  error: null,
  config: DEFAULT_APP_CONFIG,
  activePanel: "usage",

  setProviders: (data) =>
    set({
      providers: data.providers,
      updatedAt: data.updatedAt,
      loading: false,
      refreshing: false,
      error: null,
    }),

  setLoading: (loading) => set({ loading }),
  setRefreshing: (refreshing) => set({ refreshing }),
  setError: (error) => set({ error, loading: false, refreshing: false }),
  setConfig: (config) => set({ config }),
  setActivePanel: (panel) => set({ activePanel: panel }),

  loadConfig: async () => {
    try {
      const config = await getAppConfig();
      set({ config, error: null });
    } catch (error) {
      set({ error: String(error) });
    }
  },

  saveConfig: async (config) => {
    try {
      await updateAppConfig(config);
      set({ config, error: null });
      return true;
    } catch (error) {
      set({ error: String(error) });
      return false;
    }
  },

  fetchInitialData: async () => {
    set({ loading: true, error: null });
    try {
      // dynamically import to avoid circular dependencies if any, though it should be fine
      const { fetchAllUsage } = await import("../lib/tauri-commands");
      const data = await fetchAllUsage();
      set({
        providers: data.providers,
        updatedAt: data.updatedAt,
        loading: false,
        error: null,
      });
    } catch (error) {
      set({ error: String(error), loading: false });
    }
  },

  handleRefresh: async () => {
    set({ refreshing: true, error: null });
    try {
      await refreshAllProviders();
    } catch (error) {
      set({ error: String(error), refreshing: false });
    }
  },

  subscribeToEvents: async () => {
    try {
      // dynamically import to avoid circular dependencies if any
      const { onUsageUpdated, onConfigUpdated } = await import("../lib/tauri-commands");
      
      const unlistenUsage = await onUsageUpdated((data) => {
        set({
          providers: data.providers,
          updatedAt: data.updatedAt,
          loading: false,
          refreshing: false,
          error: null,
        });
      });

      const unlistenConfig = await onConfigUpdated((config) => {
        set({ config });
      });

      return () => {
        unlistenUsage();
        unlistenConfig();
      };
    } catch {
      return () => {};
    }
  },
}));
