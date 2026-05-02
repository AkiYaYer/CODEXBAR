import { useEffect, useRef, useState } from "react";
import { PhysicalPosition, getCurrentWindow } from "@tauri-apps/api/window";
import { saveTaskbarWidgetPosition } from "@/lib/tauri-commands";
import { useProviderStore } from "@/stores/providerStore";
import { UsageGauge } from "./UsageGauge";
import { getStatusColor, cn } from "@/lib/utils";

type DragPhase = "dragIdle" | "dragNativePending" | "dragManual";

interface DragPoint {
  x: number;
  y: number;
}

interface DragListeners {
  move: (event: MouseEvent) => void;
  up: (event: MouseEvent) => void;
}

const NATIVE_DRAG_FALLBACK_DELAY_MS = 120;
const WIDGET_POSITION_SAVE_DEBOUNCE_MS = 300;

function isSamePosition(a: DragPoint | null, b: DragPoint | null): boolean {
  if (!a || !b) {
    return false;
  }
  return a.x === b.x && a.y === b.y;
}

export function TaskbarWidget() {
  const { providers, config, updatedAt, loadConfig, fetchInitialData, subscribeToEvents } = useProviderStore();
  const appWindow = getCurrentWindow();
  const rootRef = useRef<HTMLDivElement | null>(null);
  const dragPhaseRef = useRef<DragPhase>("dragIdle");
  const dragListenersRef = useRef<DragListeners | null>(null);
  const nativeFallbackTimerRef = useRef<number | null>(null);
  const manualMoveRafRef = useRef<number | null>(null);
  const pendingManualPositionRef = useRef<DragPoint | null>(null);
  const pointerStartRef = useRef<DragPoint | null>(null);
  const windowStartRef = useRef<DragPoint | null>(null);
  const lastWindowPositionRef = useRef<DragPoint | null>(null);
  const pointerDownRef = useRef(false);
  const isLockedRef = useRef(false);
  const lastDragSeedRef = useRef<string | null>(null);
  const widgetPositionSaveTimerRef = useRef<number | null>(null);
  const pendingWidgetPositionRef = useRef<DragPoint | null>(null);
  const lastSavedWidgetPositionRef = useRef<DragPoint | null>(null);
  const [dragDebugLine, setDragDebugLine] = useState("");
  const dragDebugEnabledRef = useRef<boolean>(false);

  useEffect(() => {
    let unlistenMoved: (() => void) | null = null;

    async function init() {
      await loadConfig();
      await subscribeToEvents();
      await fetchInitialData();

      try {
        const position = await appWindow.outerPosition();
        const next = { x: position.x, y: position.y };
        lastWindowPositionRef.current = next;
        schedulePersistWidgetPosition(next);
      } catch (error) {
        debugDrag("initial outerPosition failed", error);
      }

      try {
        const unlisten = await appWindow.onMoved((event) => {
          const next = { x: event.payload.x, y: event.payload.y };
          lastWindowPositionRef.current = next;
          schedulePersistWidgetPosition(next);
        });
        unlistenMoved = unlisten;
      } catch (error) {
        debugDrag("onMoved listener init failed", error);
      }
    }
    init();

    return () => {
      if (unlistenMoved) {
        unlistenMoved();
      }
      clearWidgetPositionSaveTimer();
      if (pendingWidgetPositionRef.current) {
        persistWidgetPosition(pendingWidgetPositionRef.current);
        pendingWidgetPositionRef.current = null;
      }
      teardownDragRuntime("unmount");
    };
  }, []);

  const isLocked = config?.lockTaskbarWidget ?? false;
  const isDragDebugEnabled = config?.showTaskbarWidgetDebugLog ?? false;
  isLockedRef.current = isLocked;

  useEffect(() => {
    dragDebugEnabledRef.current = isDragDebugEnabled;
    if (!isDragDebugEnabled) {
      setDragDebugLine("");
    } else {
      setDragDebugLine((current) => current || "drag log enabled");
    }
  }, [isDragDebugEnabled]);

  useEffect(() => {
    const saved = config?.taskbarWidgetPosition;
    if (!saved) {
      return;
    }
    const next = { x: saved.x, y: saved.y };
    lastSavedWidgetPositionRef.current = next;
    lastWindowPositionRef.current = next;
  }, [config?.taskbarWidgetPosition?.x, config?.taskbarWidgetPosition?.y]);

  const debugDrag = (message: string, data?: unknown) => {
    if (!dragDebugEnabledRef.current) {
      return;
    }
    const suffix = data ? ` ${JSON.stringify(data)}` : "";
    const line = `${new Date().toLocaleTimeString()} ${message}${suffix}`;
    setDragDebugLine(line);
    console.debug("[TaskbarWidgetDrag]", message, data ?? "");
  };

  const clearWidgetPositionSaveTimer = () => {
    if (widgetPositionSaveTimerRef.current !== null) {
      window.clearTimeout(widgetPositionSaveTimerRef.current);
      widgetPositionSaveTimerRef.current = null;
    }
  };

  const persistWidgetPosition = (position: DragPoint) => {
    if (isSamePosition(position, lastSavedWidgetPositionRef.current)) {
      return;
    }

    void saveTaskbarWidgetPosition({ x: position.x, y: position.y })
      .then(() => {
        lastSavedWidgetPositionRef.current = { ...position };
        debugDrag("widget position persisted", position);
      })
      .catch((error) => {
        debugDrag("save widget position failed", error);
      });
  };

  const schedulePersistWidgetPosition = (position: DragPoint) => {
    pendingWidgetPositionRef.current = position;
    if (isSamePosition(position, lastSavedWidgetPositionRef.current)) {
      return;
    }

    clearWidgetPositionSaveTimer();
    widgetPositionSaveTimerRef.current = window.setTimeout(() => {
      widgetPositionSaveTimerRef.current = null;
      const next = pendingWidgetPositionRef.current;
      pendingWidgetPositionRef.current = null;
      if (!next) {
        return;
      }
      persistWidgetPosition(next);
    }, WIDGET_POSITION_SAVE_DEBOUNCE_MS);
  };

  const clearNativeFallbackTimer = () => {
    if (nativeFallbackTimerRef.current !== null) {
      window.clearTimeout(nativeFallbackTimerRef.current);
      nativeFallbackTimerRef.current = null;
    }
  };

  const clearManualMoveRaf = () => {
    if (manualMoveRafRef.current !== null) {
      window.cancelAnimationFrame(manualMoveRafRef.current);
      manualMoveRafRef.current = null;
    }
    pendingManualPositionRef.current = null;
  };

  const clearDocumentListeners = () => {
    const listeners = dragListenersRef.current;
    if (!listeners) {
      return;
    }
    document.removeEventListener("mousemove", listeners.move, true);
    document.removeEventListener("mouseup", listeners.up, true);
    dragListenersRef.current = null;
  };

  const teardownDragRuntime = (reason: string) => {
    clearNativeFallbackTimer();
    clearManualMoveRaf();
    clearDocumentListeners();
    pointerDownRef.current = false;
    pointerStartRef.current = null;
    windowStartRef.current = null;
    dragPhaseRef.current = "dragIdle";
    debugDrag(`reset -> dragIdle (${reason})`);
  };

  const scheduleManualMove = (position: DragPoint) => {
    pendingManualPositionRef.current = position;
    if (manualMoveRafRef.current !== null) {
      return;
    }

    manualMoveRafRef.current = window.requestAnimationFrame(() => {
      manualMoveRafRef.current = null;
      const next = pendingManualPositionRef.current;
      pendingManualPositionRef.current = null;
      if (!next) {
        return;
      }

      void appWindow
        .setPosition(new PhysicalPosition(next.x, next.y))
        .catch((error) => {
          debugDrag("manual setPosition failed", error);
        });
    });
  };

  const startNativeDrag = () => {
    if (isLocked) {
      return;
    }

    dragPhaseRef.current = "dragNativePending";
    debugDrag("phase -> dragNativePending");

    clearNativeFallbackTimer();
    nativeFallbackTimerRef.current = window.setTimeout(() => {
      if (!pointerDownRef.current || dragPhaseRef.current !== "dragNativePending") {
        return;
      }
      dragPhaseRef.current = "dragManual";
      debugDrag("phase -> dragManual (timeout fallback)");
    }, NATIVE_DRAG_FALLBACK_DELAY_MS);

    void appWindow.startDragging().then(
      () => {
        if (dragPhaseRef.current === "dragNativePending") {
          clearNativeFallbackTimer();
          debugDrag("native dragging accepted");
        }
      },
      (error) => {
        if (pointerDownRef.current && dragPhaseRef.current === "dragNativePending") {
          dragPhaseRef.current = "dragManual";
          debugDrag("phase -> dragManual (native rejected)", error);
        }
      }
    );
  };

  const attachDocumentListeners = () => {
    clearDocumentListeners();

    const onMouseMove = (event: MouseEvent) => {
      if (!pointerDownRef.current || dragPhaseRef.current !== "dragManual") {
        return;
      }

      const pointerStart = pointerStartRef.current;
      const windowStart =
        windowStartRef.current ??
        (lastWindowPositionRef.current ? { ...lastWindowPositionRef.current } : null);
      if (!windowStartRef.current && windowStart) {
        windowStartRef.current = windowStart;
      }
      if (!pointerStart || !windowStart) {
        return;
      }

      const deltaX = event.screenX - pointerStart.x;
      const deltaY = event.screenY - pointerStart.y;
      const nextPosition = {
        x: Math.round(windowStart.x + deltaX),
        y: Math.round(windowStart.y + deltaY),
      };
      scheduleManualMove(nextPosition);
    };

    const onMouseUp = () => {
      if (lastWindowPositionRef.current) {
        schedulePersistWidgetPosition({ ...lastWindowPositionRef.current });
      }
      teardownDragRuntime("mouseup");
    };

    dragListenersRef.current = { move: onMouseMove, up: onMouseUp };
    document.addEventListener("mousemove", onMouseMove, true);
    document.addEventListener("mouseup", onMouseUp, true);
  };

  const beginDrag = (screenX: number, screenY: number, source: string) => {
    if (isLockedRef.current) {
      debugDrag("drag ignored (locked)", { source });
      return;
    }
    const seed = `${screenX}:${screenY}`;
    if (pointerDownRef.current || lastDragSeedRef.current === seed) {
      return;
    }
    lastDragSeedRef.current = seed;
    window.setTimeout(() => {
      if (lastDragSeedRef.current === seed) {
        lastDragSeedRef.current = null;
      }
    }, 100);

    teardownDragRuntime("restart");

    pointerDownRef.current = true;
    pointerStartRef.current = { x: screenX, y: screenY };
    windowStartRef.current = lastWindowPositionRef.current
      ? { ...lastWindowPositionRef.current }
      : null;
    debugDrag("drag begin", { source, pointerStart: pointerStartRef.current });
    attachDocumentListeners();
    startNativeDrag();

    if (!windowStartRef.current) {
      void appWindow
        .outerPosition()
        .then((position) => {
          if (!pointerDownRef.current) {
            return;
          }
          const value = { x: position.x, y: position.y };
          windowStartRef.current = value;
          lastWindowPositionRef.current = value;
          debugDrag("drag start position hydrated via outerPosition", value);
        })
        .catch((error) => {
          dragPhaseRef.current = "dragManual";
          debugDrag("outerPosition failed, fallback to manual", error);
        });
    } else {
      debugDrag("drag start", {
        pointerStart: pointerStartRef.current,
        windowStart: windowStartRef.current,
      });
    }
  };

  useEffect(() => {
    const onGlobalMouseDown = (event: MouseEvent) => {
      if (event.button !== 0 || isLockedRef.current) {
        return;
      }

      const root = rootRef.current;
      if (!root) {
        return;
      }

      const target = event.target;
      if (!(target instanceof Node) || !root.contains(target)) {
        return;
      }

      event.preventDefault();
      beginDrag(event.screenX, event.screenY, "global-capture");
    };

    window.addEventListener("mousedown", onGlobalMouseDown, true);
    return () => {
      window.removeEventListener("mousedown", onGlobalMouseDown, true);
    };
  }, []);

  useEffect(() => {
    if (isLocked) {
      teardownDragRuntime("locked");
    }
  }, [isLocked]);

  const targetProviderId = config?.taskbarProvider || "codex";
  const provider = providers.find((p) => p.provider === targetProviderId);

  useEffect(() => {
    if (!isDragDebugEnabled || !updatedAt) {
      return;
    }
    debugDrag("usage-updated synced", {
      updatedAt,
      targetProvider: provider?.provider ?? targetProviderId,
      usagePercent: provider ? Math.round(provider.usagePercent) : null,
      status: provider?.status ?? "missing",
    });
  }, [isDragDebugEnabled, updatedAt, provider?.provider, provider?.usagePercent, provider?.status, targetProviderId]);

  const containerClasses = cn(
    "w-screen h-screen flex items-center bg-surface-base/90 backdrop-blur-xl rounded-lg border text-white select-none shadow-[0_4px_24px_rgba(0,0,0,0.4)] overflow-hidden relative",
    isLocked ? "border-white/10" : "border-primary-500/30 shadow-[0_0_15px_rgba(3,169,244,0.15)] cursor-grab active:cursor-grabbing"
  );

  if (!provider) {
    return (
      <div
        ref={rootRef}
        className={cn(containerClasses, "justify-center text-content-muted text-[11px]")}
        data-tauri-drag-region={!isLocked ? "" : undefined}
      >
        {isDragDebugEnabled && (
          <div className="absolute left-1 top-1 z-30 rounded bg-black/70 px-1.5 py-0.5 text-[9px] text-white/90 pointer-events-none">
            {dragDebugLine || "drag log ready"}
          </div>
        )}
        <span className="pointer-events-none">读取中...</span>
      </div>
    );
  }

  // 多窗口模式渲染（如 Codex 包含 5h 和 周进度）
  if (provider.provider === "codex" && provider.details?.windows?.length) {
    return (
      <div
        ref={rootRef}
        className={containerClasses}
        data-tauri-drag-region={!isLocked ? "" : undefined}
      >
        <div className="absolute inset-0 bg-gradient-to-b from-white/[0.04] to-transparent pointer-events-none" />
        {isDragDebugEnabled && (
          <div className="absolute left-1 top-1 z-30 rounded bg-black/70 px-1.5 py-0.5 text-[9px] text-white/90 pointer-events-none">
            {dragDebugLine || "drag log ready"}
          </div>
        )}
        
        <div className="relative z-10 flex flex-col justify-center gap-1.5 flex-1 px-4 pointer-events-none">
          {provider.details.windows.map((window) => {
            const isDanger = window.remainingPercent < 10;
            const statusColor = isDanger ? "text-danger" : "text-content";
            const status = isDanger ? "error" : "ok";

            return (
              <div key={window.label} className="flex flex-col gap-[3px]">
                <div className="flex items-center justify-between text-[10.5px] leading-none whitespace-nowrap">
                  <div className="flex items-center gap-1.5">
                    <span className="font-medium text-content/90">{window.label}</span>
                    <span className={cn("font-bold tabular-nums", statusColor)}>
                      {Math.round(window.remainingPercent)}%
                    </span>
                  </div>
                  <span className="text-content-muted ml-2">重置: {window.resetText}</span>
                </div>
                <UsageGauge percent={window.remainingPercent} status={status} size="sm" />
              </div>
            );
          })}
        </div>
      </div>
    );
  }

  // 单进度条回退渲染
  const statusColor = getStatusColor(provider.status);
  const percent = Math.round(provider.usagePercent);

  return (
    <div
      ref={rootRef}
      className={containerClasses}
      data-tauri-drag-region={!isLocked ? "" : undefined}
    >
      <div className="absolute inset-0 bg-gradient-to-b from-white/[0.04] to-transparent pointer-events-none" />
      {isDragDebugEnabled && (
        <div className="absolute left-1 top-1 z-30 rounded bg-black/70 px-1.5 py-0.5 text-[9px] text-white/90 pointer-events-none">
          {dragDebugLine || "drag log ready"}
        </div>
      )}
      
      <div className="relative z-10 flex flex-col justify-center flex-1 px-4 pointer-events-none">
        <div className="flex items-center justify-between text-[11px] leading-none whitespace-nowrap mb-1">
          <span className="font-medium text-content">{provider.label}</span>
          <span className={cn("font-bold tabular-nums drop-shadow-sm", statusColor)}>{percent}%</span>
        </div>
        <UsageGauge percent={provider.usagePercent} status={provider.status} size="sm" />
      </div>
    </div>
  );
}
