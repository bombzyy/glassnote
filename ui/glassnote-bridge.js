// Glassnote v3.0 Tauri v2 native bridge.
// Implements the desktop window & Dynamic Island contract expected by the UI
// while keeping all audio/search/lyrics/explore traffic on the local pure-Rust server.
(function () {
  const hasTauri = () => Boolean(window.__TAURI__?.core?.invoke);
  const invoke = (cmd, args = {}) => window.__TAURI__.core.invoke(cmd, args);
  const emit = (ev, payload) => {
    try { window.__TAURI__?.event?.emit(ev, payload); } catch {}
  };
  const listen = (ev, cb) => {
    try {
      window.__TAURI__?.event?.listen(ev, (e) => cb(e.payload)).catch(() => {});
    } catch {}
  };

  let curZoom = 1;
  const maxListeners = [];
  const shownListeners = [];
  const islandCmdListeners = [];
  const islandMoveListeners = [];

  if (hasTauri()) {
    // Sync window maximize state
    const appWin = window.__TAURI__?.window?.getCurrentWindow?.();
    if (appWin) {
      appWin.onResized?.(async () => {
        try {
          const m = await appWin.isMaximized();
          maxListeners.forEach((cb) => cb(Boolean(m)));
        } catch {}
      });
    }
    listen("glassnote-island-cmd", (p) => {
      if (p && typeof p === "object") islandCmdListeners.forEach((cb) => cb(p.cmd, p.val));
    });
    listen("glassnote-island-moving", (on) => {
      islandMoveListeners.forEach((cb) => cb(Boolean(on)));
    });
    // Track focus visibility for Dynamic Island auto-show when app loses focus
    window.addEventListener("focus", () => {
      shownListeners.forEach((cb) => cb(2));
      emit("glassnote-main-shown", 2);
    });
    window.addEventListener("blur", () => {
      shownListeners.forEach((cb) => cb(1));
      emit("glassnote-main-shown", 1);
    });
  }

  // Expose desktop bridge (name kept internally for compatibility with adapted UI hooks)
  window.netherflowApp = {
    lite: true,       // Excludes 30MB Redline 3D racing pack to keep binary lean
    portMoved: false,
    release: false,   // Disables external install-count telemetry
    country: (navigator.language || "en-IN").split("-")[1]?.toUpperCase() || "IN",
    version: "3.0.0",
    win: (action) => {
      if (!hasTauri()) return;
      const appWin = window.__TAURI__?.window?.getCurrentWindow?.();
      if (!appWin) return;
      if (action === "min") appWin.minimize();
      else if (action === "max") appWin.toggleMaximize();
      else if (action === "close") appWin.close();
    },
    zoom: (f) => {
      curZoom = Math.max(0.75, Math.min(1.5, Number(f) || 1));
      document.documentElement.style.zoom = String(curZoom);
    },
    onMaximized: (cb) => maxListeners.push(cb),
    awake: () => {},
    onShown: (cb) => { shownListeners.push(cb); cb(2); },
    island: (state) => {
      if (!hasTauri()) return;
      emit("glassnote-island-state", state);
      invoke("sync_island_state", { visible: Boolean(state) }).catch(() => {});
    },
    onIsland: (cb) => islandCmdListeners.push(cb),
    islandPlace: (what) => {
      if (!hasTauri()) return;
      invoke("island_place", { what: String(what || "") }).catch(() => {});
    },
    onIslandMoving: (cb) => islandMoveListeners.push(cb),
    updateCheck: async () => {
      try {
        const r = await fetch("https://api.github.com/repos/bombzyy/glassnote/releases/latest");
        if (!r.ok) return { version: "3.0.0", can: false, error: "Could not check releases" };
        const j = await r.json();
        const tag = String(j.tag_name || "").replace(/^v/, "");
        return { version: "3.0.0", can: false, next: tag && tag !== "3.0.0" ? tag : "" };
      } catch {
        return { version: "3.0.0", can: false, error: "Offline" };
      }
    },
    updateGet: async () => ({}),
    onUpdateProgress: () => {},
    updateInstall: () => {},
    notify: (n) => {
      try {
        if ("Notification" in window && Notification.permission === "granted" && n?.title) {
          new Notification(n.title, { body: n.body || "" });
        }
      } catch {}
    },
    onNotifyClick: () => {},
    presence: () => {},
  };

  // Dedicated Dynamic Island window bridge
  const islandStateListeners = [];
  const islandVisListeners = [];
  const islandMoveWinListeners = [];
  if (hasTauri()) {
    listen("glassnote-island-state", (s) => {
      islandStateListeners.forEach((cb) => cb(s));
    });
    listen("glassnote-island-visible", (on) => {
      islandVisListeners.forEach((cb) => cb(Boolean(on)));
    });
    listen("glassnote-island-moving", (on) => {
      islandMoveWinListeners.forEach((cb) => cb(Boolean(on)));
    });
  }
  window.islandApp = {
    cmd: (cmd, val) => {
      if (cmd === "open" && hasTauri()) {
        invoke("focus_main_window").catch(() => {});
      }
      emit("glassnote-island-cmd", { cmd, val });
    },
    shape: (rect) => {
      if (hasTauri() && rect?.width && rect?.height) {
        invoke("resize_island", { width: Number(rect.width), height: Number(rect.height) }).catch(() => {});
      }
    },
    onVisible: (cb) => islandVisListeners.push(cb),
    onMove: (cb) => islandMoveWinListeners.push(cb),
    onState: (cb) => islandStateListeners.push(cb),
  };
})();
