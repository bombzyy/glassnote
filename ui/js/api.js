// Dual-mode bridge: uses native Tauri v2 IPC when running as a desktop app,
// or HTTP REST against glassnote-server when running in standalone browser mode.

const isTauri = () => Boolean(window.__TAURI__?.core?.invoke);

let cachedProxyBase = "";

async function tauriInvoke(cmd, args = {}) {
  return window.__TAURI__.core.invoke(cmd, args);
}

export async function initApi() {
  if (isTauri()) {
    try {
      cachedProxyBase = await tauriInvoke("get_proxy_base_url");
    } catch {
      cachedProxyBase = "http://127.0.0.1:4789";
    }
    return { mode: "tauri", proxyBase: cachedProxyBase };
  }
  return { mode: "server", proxyBase: "" };
}

export function buildStreamUrl(track) {
  const path = `/api/stream/${encodeURIComponent(track.source)}/${encodeURIComponent(track.id)}`;
  return isTauri() ? `${cachedProxyBase}${path}` : path;
}

export async function getDiagnostics() {
  if (isTauri()) return tauriInvoke("get_diagnostics");
  const res = await fetch("/api/diagnostics");
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function fetchTrending({ source = "all", genre = "", limit = 24 } = {}) {
  if (isTauri()) {
    return tauriInvoke("get_trending", {
      source,
      genre: genre || null,
      limit,
    });
  }
  const params = new URLSearchParams({ source, limit: String(limit) });
  if (genre) params.set("genre", genre);
  const res = await fetch(`/api/trending?${params}`);
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function searchTracks({ query, source = "all", limit = 24 }) {
  if (isTauri()) {
    return tauriInvoke("search_tracks", { query, source, limit });
  }
  const params = new URLSearchParams({ q: query, source, limit: String(limit) });
  const res = await fetch(`/api/search?${params}`);
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function fetchLyrics(track) {
  if (isTauri()) {
    return tauriInvoke("get_lyrics", {
      title: track.title,
      artist: track.artist,
      album: track.album || null,
      duration: track.duration_secs || null,
    });
  }
  const params = new URLSearchParams({
    title: track.title,
    artist: track.artist,
  });
  if (track.album) params.set("album", track.album);
  if (track.duration_secs) params.set("duration", String(track.duration_secs));
  const res = await fetch(`/api/lyrics?${params}`);
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function fetchLibrary() {
  if (isTauri()) return tauriInvoke("get_library");
  const res = await fetch("/api/library");
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function toggleLikeTrack(track) {
  if (isTauri()) return tauriInvoke("toggle_like", { track });
  const res = await fetch("/api/library/like", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(track),
  });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function recordTrackHistory(track) {
  if (isTauri()) return tauriInvoke("record_history", { track });
  const res = await fetch("/api/library/history", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(track),
  });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function saveLyricsOffset(trackUid, offsetMs) {
  if (isTauri()) {
    return tauriInvoke("set_lyrics_offset", { trackUid, offsetMs });
  }
  const res = await fetch("/api/library/offset", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ track_uid: trackUid, offset_ms: offsetMs }),
  });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function upsertPlaylist({ id = null, name, description = "", tracks = null }) {
  const res = await fetch(`${isTauri() ? cachedProxyBase : ""}/api/library/playlists`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ id, name, description, tracks }),
  });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function addTrackToPlaylist(playlistId, track) {
  const res = await fetch(
    `${isTauri() ? cachedProxyBase : ""}/api/library/playlists/${encodeURIComponent(playlistId)}/tracks`,
    {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ track }),
    }
  );
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function removePlaylist(playlistId) {
  const res = await fetch(
    `${isTauri() ? cachedProxyBase : ""}/api/library/playlists/${encodeURIComponent(playlistId)}`,
    { method: "DELETE" }
  );
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function savePreferences(prefs) {
  if (isTauri()) return tauriInvoke("update_preferences", { prefs });
  const res = await fetch("/api/library/preferences", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(prefs),
  });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function resolvePlayableTrack(track) {
  if (track.source !== "catalog") return track;
  if (isTauri()) return tauriInvoke("resolve_playable_track", { track });
  const res = await fetch("/api/resolve-play", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(track),
  });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function recordListeningSeconds(seconds) {
  if (isTauri()) return tauriInvoke("record_listening_seconds", { seconds });
  const res = await fetch("/api/stats/listen", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ seconds }),
  });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function setDesktopIslandMode(enabled) {
  if (isTauri()) return tauriInvoke("toggle_island_mode", { enabled });
}

export async function fetchSuggestions(query) {
  if (!query || query.trim().length < 2) return [];
  const base = isTauri() ? cachedProxyBase : "";
  const res = await fetch(`${base}/api/suggest?q=${encodeURIComponent(query.trim())}`);
  if (!res.ok) return [];
  const data = await res.json();
  return data.suggestions || [];
}

export function isDesktopTauri() {
  return isTauri();
}

export async function prefetchStreams(tracks) {
  const ids = (tracks || [])
    .filter((t) => t && t.source === "youtube" && t.id)
    .slice(0, 3)
    .map((t) => t.id);
  if (!ids.length) return;
  const base = isTauri() ? cachedProxyBase : "";
  try {
    await fetch(`${base}/api/prefetch?ids=${encodeURIComponent(ids.join(","))}`);
  } catch {}
}

export async function fetchStreamMeta(track) {
  if (!track || track.source === "catalog") return null;
  const base = isTauri() ? cachedProxyBase : "";
  try {
    const res = await fetch(`${base}/api/stream-meta/${encodeURIComponent(track.source)}/${encodeURIComponent(track.id)}`);
    if (!res.ok) return null;
    return res.json();
  } catch {
    return null;
  }
}

export async function resolveLink(url) {
  const base = isTauri() ? cachedProxyBase : "";
  const res = await fetch(`${base}/api/resolve-link?url=${encodeURIComponent(url.trim())}`);
  if (!res.ok) {
    const err = await res.json().catch(() => ({ error: `HTTP ${res.status}` }));
    throw new Error(err.error || `HTTP ${res.status}`);
  }
  const data = await res.json();
  return data.tracks || [];
}

export async function fetchRadio(artist, title, limit = 12) {
  const base = isTauri() ? cachedProxyBase : "";
  const params = new URLSearchParams({ artist: artist || "", title: title || "", limit: String(limit) });
  const res = await fetch(`${base}/api/radio?${params}`);
  if (!res.ok) return [];
  const data = await res.json();
  return data.tracks || [];
}

export function emitIslandState(payload) {
  try {
    if (window.__TAURI__?.event?.emit) {
      window.__TAURI__.event.emit("glassnote-state", payload);
    }
  } catch {}
}

export function wireDesktopWindowControls(winControlsEl, minBtn, maxBtn, closeBtn) {
  if (!isTauri() || !window.__TAURI__?.window?.getCurrentWindow) return;
  document.body.classList.add("tauri-desktop");
  const appWindow = window.__TAURI__.window.getCurrentWindow();
  winControlsEl.hidden = false;
  minBtn.addEventListener("click", () => appWindow.minimize());
  maxBtn.addEventListener("click", () => appWindow.toggleMaximize());
  closeBtn.addEventListener("click", () => appWindow.close());
}
