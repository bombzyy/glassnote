// Glassnote v3.1.1 Tauri v2 native bridge.
// Handles native window controls, lazy Dynamic Island IPC, and verified in-app
// setup.exe updates exclusively from github.com/bombzyy/glassnote.
(function () {
  const APP_VERSION = "3.1.1";
  const RELEASE_API = "https://api.github.com/repos/bombzyy/glassnote/releases/latest";
  const ALLOWED_ASSET_PREFIX = "https://github.com/bombzyy/glassnote/releases/download/";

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
  const getWin = () => window.__TAURI__?.window?.getCurrentWindow?.() || null;
  const isIslandPage = location.pathname.endsWith("/island.html");

  const isNewer = (a, b) => {
    const x = String(a).split(".").map(Number);
    const y = String(b).split(".").map(Number);
    for (let i = 0; i < 4; i++) {
      if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0);
    }
    return false;
  };

  let curZoom = 1;
  let mainFocused = !document.hidden;
  let mainPlace = document.hidden ? 0 : 2;
  let islandMoving = false;
  let lastWantVisible = false;
  let lastStateEmit = 0;
  let lastTrackKey = "";
  let lastPlaying = null;
  let latestIslandState = null;
  let pendingHideTimer = 0;
  let resizeTimer = 0;
  let pendingUpdate = null;

  const maxListeners = [];
  const shownListeners = [];
  const islandCmdListeners = [];
  const islandMoveListeners = [];
  const updateProgressListeners = [];

  function setMainPlace(next) {
    if (next === mainPlace) return;
    mainPlace = next;
    mainFocused = next === 2;
    shownListeners.forEach((cb) => cb(next));
    if (mainFocused && !islandMoving && lastWantVisible) {
      clearTimeout(pendingHideTimer);
      lastWantVisible = false;
      invoke("sync_island_state", { visible: false }).catch(() => {});
    }
  }

  if (hasTauri() && !isIslandPage) {
    const appWin = getWin();
    if (appWin) {
      appWin.onResized?.(() => {
        clearTimeout(resizeTimer);
        resizeTimer = setTimeout(async () => {
          try {
            const m = await appWin.isMaximized();
            maxListeners.forEach((cb) => cb(Boolean(m)));
          } catch {}
        }, 150);
      });
      if (typeof appWin.onFocusChanged === "function") {
        appWin.onFocusChanged(({ payload }) => {
          setMainPlace(document.hidden ? 0 : payload ? 2 : 1);
        }).catch(() => {});
      } else {
        window.addEventListener("focus", () => setMainPlace(2));
        window.addEventListener("blur", () => setMainPlace(document.hidden ? 0 : 1));
      }
    }
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) setMainPlace(0);
      else setMainPlace(document.hasFocus() ? 2 : 1);
    });
    listen("glassnote-island-cmd", (p) => {
      if (p && typeof p === "object") islandCmdListeners.forEach((cb) => cb(p.cmd, p.val));
    });
    listen("glassnote-island-moving", (on) => {
      islandMoving = Boolean(on);
      islandMoveListeners.forEach((cb) => cb(islandMoving));
    });
    listen("glassnote-island-ready", () => {
      if (lastWantVisible && latestIslandState) {
        emit("glassnote-island-state", latestIslandState);
      }
    });
    listen("glassnote-update-progress", (frac) => {
      const f = Math.max(0, Math.min(1, Number(frac) || 0));
      updateProgressListeners.forEach((cb) => cb(f));
    });
  }

  // Expose desktop bridge (internal property name kept for adapted UI hooks)
  window.netherflowApp = {
    lite: true,       // Excludes 30MB Redline 3D racing pack to keep installer lean
    portMoved: false,
    release: false,   // No telemetry or install-counter pings (GitHub tracks downloads)
    country: (navigator.language || "en-IN").split("-")[1]?.toUpperCase() || "IN",
    version: APP_VERSION,
    win: (action) => {
      if (!hasTauri()) return;
      const appWin = getWin();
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
    onShown: (cb) => { shownListeners.push(cb); cb(mainPlace); },
    island: (state) => {
      if (!hasTauri()) return;
      latestIslandState = state || null;
      const hasTrack = Boolean(state);
      const wantVisible = hasTrack && (islandMoving || !mainFocused);

      if (wantVisible !== lastWantVisible) {
        clearTimeout(pendingHideTimer);
        if (wantVisible) {
          lastWantVisible = true;
          invoke("sync_island_state", { visible: true }).catch(() => {});
          lastStateEmit = 0;
        } else {
          pendingHideTimer = setTimeout(() => {
            lastWantVisible = false;
            invoke("sync_island_state", { visible: false }).catch(() => {});
          }, 120);
        }
      }

      if (!wantVisible) return;

      const now = performance.now();
      const trackKey = `${state.title || ""}|${state.artist || ""}`;
      const playing = Boolean(state.playing);
      const changed = trackKey !== lastTrackKey || playing !== lastPlaying;
      if (!changed && now - lastStateEmit < 100) return;

      lastTrackKey = trackKey;
      lastPlaying = playing;
      lastStateEmit = now;
      emit("glassnote-island-state", state);
    },
    onIsland: (cb) => islandCmdListeners.push(cb),
    islandPlace: (what) => {
      if (!hasTauri()) return;
      const cmd = String(what || "");
      if (cmd === "move") islandMoving = true;
      else if (cmd === "done" || cmd === "reset") islandMoving = false;
      invoke("island_place", { what: cmd }).catch(() => {});
    },
    onIslandMoving: (cb) => islandMoveListeners.push(cb),
    updateCheck: async () => {
      try {
        const r = await fetch(RELEASE_API, { cache: "no-store" });
        if (!r.ok) return { version: APP_VERSION, can: false, error: "Could not check Glassnote releases" };
        const j = await r.json();
        const tag = String(j.tag_name || "").replace(/^v/, "");
        const assets = Array.isArray(j.assets) ? j.assets : [];
        const setup = assets.find(
          (a) =>
            typeof a?.browser_download_url === "string" &&
            a.browser_download_url.startsWith(ALLOWED_ASSET_PREFIX) &&
            String(a.name || "").toLowerCase().endsWith("-setup.exe")
        );
        const hasNext = Boolean(tag && isNewer(tag, APP_VERSION));
        if (hasNext && setup) {
          pendingUpdate = {
            version: tag,
            url: setup.browser_download_url,
            name: setup.name,
            size: Number(setup.size) || 0,
          };
          return {
            version: APP_VERSION,
            can: hasTauri(),
            portable: !hasTauri(),
            next: tag,
          };
        }
        pendingUpdate = null;
        return { version: APP_VERSION, can: hasTauri(), next: "" };
      } catch {
        return { version: APP_VERSION, can: false, error: "Offline" };
      }
    },
    updateGet: async () => {
      if (!hasTauri()) throw new Error("In-app updates run in the desktop app");
      if (!pendingUpdate) throw new Error("No Glassnote setup update ready");
      await invoke("download_glassnote_update", {
        downloadUrl: pendingUpdate.url,
        fileName: pendingUpdate.name,
      });
      return { ok: true };
    },
    onUpdateProgress: (cb) => updateProgressListeners.push(cb),
    updateInstall: () => {
      if (!hasTauri()) return;
      invoke("launch_glassnote_update").catch(() => {});
    },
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

  // Dedicated Dynamic Island window bridge (only subscribes on island.html)
  const islandStateListeners = [];
  const islandVisListeners = [];
  const islandMoveWinListeners = [];
  if (hasTauri() && isIslandPage) {
    listen("glassnote-island-state", (s) => {
      islandStateListeners.forEach((cb) => cb(s));
    });
    listen("glassnote-island-visible", (on) => {
      islandVisListeners.forEach((cb) => cb(Boolean(on)));
    });
    listen("glassnote-island-moving", (on) => {
      islandMoveWinListeners.forEach((cb) => cb(Boolean(on)));
    });
    window.addEventListener("DOMContentLoaded", () => {
      emit("glassnote-island-ready", true);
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
