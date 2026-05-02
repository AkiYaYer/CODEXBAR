import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { TrayPanel } from "@/components/TrayPanel";
import { SettingsPanel } from "@/components/SettingsPanel";
import { TaskbarWidget } from "@/components/TaskbarWidget";
import { useProviderStore } from "@/stores/providerStore";

function App() {
  const [isWidget] = useState(() => getCurrentWindow().label === "taskbar-widget");
  const { loadConfig, handleRefresh, subscribeToEvents } = useProviderStore();

  useEffect(() => {
    if (isWidget) {
      return; // Widget has its own init logic in TaskbarWidget.tsx
    }

    async function init() {
      await loadConfig();
      await subscribeToEvents();
      await handleRefresh();
    }
    init();
  }, [isWidget]);

  const handleResize = (direction: "East" | "North" | "NorthEast" | "NorthWest" | "South" | "SouthEast" | "SouthWest" | "West") => {
    getCurrentWindow().startResizeDragging(direction);
  };

  if (isWidget) {
    return <TaskbarWidget />;
  }

  return (
    <div className="h-screen w-screen bg-surface-base overflow-hidden relative select-none">
      <div className="relative w-full h-full shadow-[inset_0_0_60px_rgba(255,255,255,0.02)] pt-[6px] pb-[6px] px-[6px]">
        {/* 顶部环境光效 */}
        <div className="absolute -top-10 left-1/2 -translate-x-1/2 w-64 h-32 bg-primary-500/15 blur-[60px] pointer-events-none rounded-full" />
        
        <TrayPanel />
        <SettingsPanel />
      </div>
    </div>
  );
}

export default App;
