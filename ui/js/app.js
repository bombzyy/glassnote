import {
  addTrackToPlaylist,
  buildStreamUrl,
  emitIslandState,
  fetchLibrary,
  fetchLyrics,
  fetchRadio,
  fetchStreamMeta,
  fetchSuggestions,
  fetchTrending,
  getDiagnostics,
  initApi,
  isDesktopTauri,
  prefetchStreams,
  recordListeningSeconds,
  recordTrackHistory,
  removePlaylist,
  resolveLink,
  resolvePlayableTrack,
  saveLyricsOffset,
  savePreferences,
  searchTracks,
  setDesktopIslandMode,
  toggleLikeTrack,
  upsertPlaylist,
  wireDesktopWindowControls,
} from "./api.js";
import { AudioDspRack } from "./audio-dsp.js";
import {
  APP_SKINS,
  EQ_PRESETS,
  FONT_PAIRS,
  LYRIC_ANIMATIONS,
  MOODS,
  SHADER_THEMES,
  TIMELINE_STYLES,
} from "./catalogs.js";
import { updateAmbientFromArtwork } from "./color.js";
import { EqCurveGraph } from "./eq-graph.js";
import { LyricsRenderer } from "./lyrics.js";
import { ShaderBackdrop } from "./shaders.js";
import { TimelineVisualizer } from "./timeline.js";
import { BEAT_STYLES, BeatVisualizer, EDGE_STYLES } from "./viz.js";

const $ = (id) => document.getElementById(id);
const decks = { a: $("audioEl"), b: $("audioElB") };
let activeDeckKey = "a";
const getAudio = () => decks[activeDeckKey];

const dsp = new AudioDspRack(decks.a, decks.b);
const shader = new ShaderBackdrop($("bgCanvas"));
const timeline = new TimelineVisualizer($("spec"));
const viz = new BeatVisualizer($("viz"));

const state = {
  searchSource: "all",
  libTab: "explore",
  exploreGenre: "",
  openPlaylistId: null,
  playlistFilter: "",
  mode: "home", // home | lyrics | cover
  queue: [],
  queueIdx: -1,
  currentTrack: null,
  shuffle: false,
  repeat: "off", // off | all | one
  muted: false,
  lastVol: 1,
  seeking: false,
  searchTimer: null,
  suggTimer: null,
  listenAcc: 0,
  lastTick: null,
  lastVizNow: performance.now(),
  abA: null,
  abB: null,
  island: false,
  xfadeTriggeredFor: null,
  cmdIdx: 0,
  cmdItems: [],
  lastIslandEmit: 0,
  library: {
    liked: [],
    history: [],
    playlists: [],
    lyrics_offsets_ms: {},
    stats: { total_plays: 0, total_seconds_listened: 0, artist_plays: {}, track_plays: {} },
    preferences: {
      typography_mode: "Poster",
      lyric_animation: "tower",
      background_shader: "Smoke",
      theme_preset: "glass",
      mood_name: "Ember",
      timeline_style: "Spectrum",
      glass_blur_px: 36,
      lyric_scale: 1.0,
      vibrancy_mode: "mica",
      interpolate_words: true,
      beat_edges: true,
      auto_cover_colors: false,
      autoplay: true,
      eq_enabled: true,
      eq_gains: [...EQ_PRESETS.Flat],
      boost_pct: 100,
      vocal_reduce_pct: 0,
      spatial_mode: "off",
      crossfeed: false,
      clarity: false,
      night_mode: false,
      spatial_360: false,
      beat_style: "Wave",
      edge_style: "Wave",
      shader_quality: "High",
      extreme_lyrics: false,
      crossfade_secs: 0,
      normalize_volume: true,
      show_home_folders: false,
      recent_searches: [],
      oscilloscope: false,
    },
  },
};

const lyrics = new LyricsRenderer({
  container: $("lyricsLines"),
  scroller: $("lyricsStage"),
  mapEl: $("map"),
  kinEl: $("kinOverlay"),
  kinCanvas: $("kin"),
  onSeek: (s) => {
    const a = getAudio();
    if (Number.isFinite(s)) a.currentTime = s;
  },
  onActiveLineChange: (text) => {
    if (text) {
      $("csLine").textContent = text;
      $("dvLine").textContent = text;
    }
  },
});

const eqGraph = new EqCurveGraph($("eqGraph"), (gains) => {
  state.library.preferences.eq_gains = gains;
  if (state.library.preferences.eq_enabled) dsp.updateState({ eqGains: gains });
  persistPrefs();
});

function fmtTime(sec) {
  const s = Math.max(0, Math.floor(Number(sec) || 0));
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
}

function srcLabel(src) {
  return src === "youtube" ? "YT" : src === "audius" ? "Audius 320k" : "HD";
}

function toast(msg, ms = 2800) {
  const el = $("toast");
  el.textContent = msg;
  el.hidden = false;
  clearTimeout(state.toastTimer);
  state.toastTimer = setTimeout(() => (el.hidden = true), ms);
}

function isLiked(uid) {
  return state.library.liked.some((t) => t.uid === uid);
}

function setMode(m) {
  state.mode = m;
  document.body.dataset.mode = m;
  document.body.classList.toggle("home", m === "home");
  viz.invalidateDisc();
  if (m === "lyrics") setTimeout(() => lyrics.scrollToActive(true), 120);
}

function closePopovers(except = null) {
  ["moodsPanel", "settingsPanel", "queuePanel", "eqPanel", "songMenu"].forEach((id) => {
    if (id !== except) $(id).hidden = true;
  });
}

function togglePopover(id, onOpen = null) {
  const el = $(id);
  const opening = el.hidden;
  closePopovers(id);
  el.hidden = !opening;
  if (opening && onOpen) onOpen();
}

function persistPrefs() {
  clearTimeout(state.prefTimer);
  state.prefTimer = setTimeout(() => savePreferences(state.library.preferences).catch(() => {}), 260);
}

function applyMoodByName(name) {
  const mood = MOODS.find((m) => m.name === name) || MOODS[0];
  state.library.preferences.mood_name = mood.name;
  $("moodName").textContent = mood.name;
  const r = document.documentElement.style;
  if (state.library.preferences.theme_preset !== "paper") {
    r.setProperty("--bg", mood.bg);
    r.setProperty("--a", mood.a);
    r.setProperty("--b", mood.b);
    r.setProperty("--ink", mood.ink);
    shader.setMoodHex(mood.bg, mood.a, mood.b);
    timeline.setColors(mood.a, mood.b, mood.ink);
    viz.setColors(mood.a, mood.b, mood.ink);
    lyrics.setColors(mood.a, mood.b, mood.ink);
  } else {
    viz.setColors("#e0362a", "#2a5bd7", "#1d1b18");
    lyrics.setColors("#e0362a", "#2a5bd7", "#1d1b18");
  }
}

function applyFontPair(name) {
  const fp = FONT_PAIRS.find((f) => f.name === name) || FONT_PAIRS[0];
  state.library.preferences.typography_mode = fp.name;
  const r = document.documentElement.style;
  r.setProperty("--poster", `${fp.poster}, Impact, sans-serif`);
  r.setProperty("--serif", `${fp.serif}, Georgia, serif`);
}

function applyPreferences() {
  const p = state.library.preferences;
  document.body.dataset.skin = p.theme_preset || "glass";
  document.body.dataset.beat = String(p.beat_edges !== false);
  document.body.classList.toggle("has-folders", Boolean(p.show_home_folders));
  document.documentElement.style.setProperty("--glass-blur", `${p.glass_blur_px || 36}px`);
  document.documentElement.style.setProperty("--lyric-scale", String(p.lyric_scale || 1));

  applyMoodByName(p.mood_name || "Ember");
  applyFontPair(p.typography_mode || "Poster");
  lyrics.setAnimationMode(p.lyric_animation || "tower");
  lyrics.setExtreme(Boolean(p.extreme_lyrics));
  $("extremeBtn").classList.toggle("is-active", Boolean(p.extreme_lyrics));

  shader.setShader(p.background_shader || "Smoke");
  shader.setQuality(p.shader_quality || "High");
  timeline.setStyle(p.timeline_style || "Spectrum");
  viz.setStyle(p.beat_style || "Wave", p.edge_style || "Wave");
  viz.setEdgesEnabled(p.beat_edges !== false);
  viz.setOscilloscope(Boolean(p.oscilloscope));

  const eq = Array.isArray(p.eq_gains) && p.eq_gains.length === 10 ? p.eq_gains : [...EQ_PRESETS.Flat];
  p.eq_gains = eq;
  eqGraph.setGains(eq);
  $("eqSwitch").setAttribute("aria-checked", String(Boolean(p.eq_enabled)));
  $("eqState").textContent = p.eq_enabled ? "On" : "Off";
  $("boostSlider").value = String(p.boost_pct || 100);
  $("boostLbl").textContent = `${p.boost_pct || 100}%`;
  $("xfadeSlider").value = String(p.crossfade_secs || 0);
  $("xfadeLbl").textContent = p.crossfade_secs > 0 ? `${p.crossfade_secs}s` : "Off";
  $("vocalSlider").value = String(p.vocal_reduce_pct || 0);
  $("vocalPct").textContent = `${100 - (p.vocal_reduce_pct || 0)}%`;
  $("clarityToggle").checked = Boolean(p.clarity);
  $("nightToggle").checked = Boolean(p.night_mode);
  $("crossfeedToggle").checked = Boolean(p.crossfeed);
  $("normalizeToggle").checked = p.normalize_volume !== false;
  $("scopeToggle").checked = Boolean(p.oscilloscope);

  dsp.updateState({
    eqGains: p.eq_enabled ? eq : new Array(10).fill(0),
    boostPct: p.boost_pct || 100,
    vocalReducePct: p.vocal_reduce_pct || 0,
    clarity: Boolean(p.clarity),
    nightMode: Boolean(p.night_mode),
    crossfeed: Boolean(p.crossfeed),
    spatial360: p.spatial_mode && p.spatial_mode !== "off",
    normalize: p.normalize_volume !== false,
  });
}

function renderHomeChrome() {
  const folders = [
    { label: "Explore", meta: "LIVE", tab: "explore", icon: "✦" },
    { label: "Liked", meta: `${state.library.liked.length} tracks`, tab: "liked", icon: "♥" },
    { label: "History", meta: `${state.library.history.length} played`, tab: "recent", icon: "◷" },
    { label: "Playlists", meta: `${state.library.playlists.length} lists`, tab: "playlists", icon: "≡" },
    { label: "Stats", meta: `${Math.floor((state.library.stats?.total_seconds_listened || 0) / 60)}m`, tab: "stats", icon: "◈" },
  ];
  $("folders").innerHTML = "";
  folders.forEach((f) => {
    const b = document.createElement("button");
    b.className = "album-tile";
    b.innerHTML = `<div class="tile-art">${f.icon}</div><b>${f.label}</b><small>${f.meta}</small>`;
    b.addEventListener("click", () => openLibrary(f.tab));
    $("folders").appendChild(b);
  });

  // Exact NetherFlow horizontal 112px square tiles row at bottom of home-stage
  const rec = $("recent");
  rec.innerHTML = "";
  state.library.history.slice(0, 14).forEach((t, idx) => {
    const b = document.createElement("button");
    b.className = "album-tile";
    const img = document.createElement("img");
    img.src = t.thumbnail_url || t.artwork_url || "";
    img.alt = "";
    img.onerror = () => (img.style.opacity = "0.2");
    const ttl = document.createElement("b");
    ttl.textContent = t.title;
    const sub = document.createElement("small");
    sub.textContent = t.artist;
    b.append(img, ttl, sub);
    b.addEventListener("click", () => playFromList(state.library.history, idx));
    rec.appendChild(b);
  });

  if (state.currentTrack) {
    $("homeNow").hidden = false;
    $("hnTitle").textContent = state.currentTrack.title;
    const art = state.currentTrack.thumbnail_url || state.currentTrack.artwork_url || "";
    $("hnArt").style.backgroundImage = art ? `url("${art}")` : "";
  }
}

function renderMoodsPopover() {
  const p = state.library.preferences;
  const el = $("moodsPanel");
  el.innerHTML = `
    <div class="pop-sec">
      <h4>60 Color Moods (M cycles)</h4>
      <div class="mood-grid">
        ${MOODS.map((m) => `
          <button class="mood-chip ${p.mood_name === m.name ? "is-active" : ""}" data-mood="${m.name}">
            <i style="background:linear-gradient(135deg,${m.a},${m.b})"></i>
            <span>${m.name}</span>
          </button>`).join("")}
      </div>
    </div>
    <div class="pop-sec">
      <h4>36 Shader Backgrounds + Glass Caustics</h4>
      <div class="chip-grid">
        ${["Glass", ...SHADER_THEMES].map((s) => `
          <button class="chip ${p.background_shader === s ? "is-active" : ""}" data-shader="${s}">${s}</button>`).join("")}
      </div>
    </div>
    <div class="pop-sec">
      <h4>Shader Quality</h4>
      <div class="chip-grid">
        ${["Low", "Medium", "High", "Ultra"].map((q) => `
          <button class="chip ${(p.shader_quality || "High") === q ? "is-active" : ""}" data-qual="${q}">${q}</button>`).join("")}
      </div>
    </div>`;

  el.onclick = (e) => {
    const mc = e.target.closest("[data-mood]");
    if (mc) {
      applyMoodByName(mc.dataset.mood);
      renderMoodsPopover();
      persistPrefs();
      return;
    }
    const sc = e.target.closest("[data-shader]");
    if (sc) {
      p.background_shader = sc.dataset.shader;
      shader.setShader(sc.dataset.shader);
      renderMoodsPopover();
      persistPrefs();
      return;
    }
    const qc = e.target.closest("[data-qual]");
    if (qc) {
      p.shader_quality = qc.dataset.qual;
      shader.setQuality(qc.dataset.qual);
      renderMoodsPopover();
      persistPrefs();
    }
  };
}

function renderSettingsPopover() {
  const p = state.library.preferences;
  const el = $("settingsPanel");
  el.innerHTML = `
    <div class="pop-sec">
      <h4>7 App Skins</h4>
      <div class="chip-grid">
        ${APP_SKINS.map((sk) => `<button class="chip ${p.theme_preset === sk.id ? "is-active" : ""}" data-skin="${sk.id}" title="${sk.desc}">${sk.name}</button>`).join("")}
      </div>
    </div>
    <div class="pop-sec">
      <h4>27 Lyric Animations</h4>
      <div class="chip-grid">
        ${LYRIC_ANIMATIONS.map((a) => `<button class="chip ${p.lyric_animation === a.id ? "is-active" : ""}" data-anim="${a.id}">${a.name}</button>`).join("")}
      </div>
    </div>
    <div class="pop-sec">
      <h4>32 Font Pairs</h4>
      <div class="chip-grid">
        ${FONT_PAIRS.map((f) => `<button class="chip ${p.typography_mode === f.name ? "is-active" : ""}" data-font="${f.name}">${f.name}</button>`).join("")}
      </div>
    </div>
    <div class="pop-sec">
      <h4>12 Timeline Styles</h4>
      <div class="chip-grid">
        ${TIMELINE_STYLES.map((tl) => `<button class="chip ${p.timeline_style === tl ? "is-active" : ""}" data-tl="${tl}">${tl}</button>`).join("")}
      </div>
    </div>
    <div class="pop-sec">
      <h4>8 Beat Ring Styles (Cover Stage)</h4>
      <div class="chip-grid">
        ${BEAT_STYLES.map((bs) => `<button class="chip ${(p.beat_style || "Wave") === bs ? "is-active" : ""}" data-beatstyle="${bs}">${bs}</button>`).join("")}
      </div>
    </div>
    <div class="pop-sec">
      <h4>11 Edge Glow Styles</h4>
      <div class="chip-grid">
        ${EDGE_STYLES.map((es) => `<button class="chip ${(p.edge_style || "Wave") === es ? "is-active" : ""}" data-edgestyle="${es}">${es}</button>`).join("")}
      </div>
    </div>
    <div class="pop-sec">
      <h4>Optical & Playback</h4>
      <label class="set-row"><span>Glass Blur</span><input id="sBlur" class="range" type="range" min="8" max="68" value="${p.glass_blur_px || 36}" /></label>
      <label class="set-row"><span>Lyric Size</span><input id="sScale" class="range" type="range" min="0.75" max="1.45" step="0.02" value="${p.lyric_scale || 1}" /></label>
      <label class="set-row"><span>Extreme Lyrics Cuts</span><input id="sExtreme" type="checkbox" ${p.extreme_lyrics ? "checked" : ""} /></label>
      <label class="set-row"><span>Beat Ring & Edge Glow</span><input id="sBeat" type="checkbox" ${p.beat_edges !== false ? "checked" : ""} /></label>
      <label class="set-row"><span>Show Home Folders Row</span><input id="sFolders" type="checkbox" ${p.show_home_folders ? "checked" : ""} /></label>
      <label class="set-row"><span>Stereo Oscilloscope</span><input id="sScope" type="checkbox" ${p.oscilloscope ? "checked" : ""} /></label>
      <label class="set-row"><span>Auto Colors from Cover Art</span><input id="sCoverCol" type="checkbox" ${p.auto_cover_colors ? "checked" : ""} /></label>
      <label class="set-row"><span>Autoplay Radio</span><input id="sAuto" type="checkbox" ${p.autoplay !== false ? "checked" : ""} /></label>
    </div>`;

  el.onclick = (e) => {
    const btn = e.target.closest("button");
    if (!btn) return;
    if (btn.dataset.skin) { p.theme_preset = btn.dataset.skin; applyPreferences(); renderSettingsPopover(); persistPrefs(); }
    if (btn.dataset.anim) { p.lyric_animation = btn.dataset.anim; lyrics.setAnimationMode(btn.dataset.anim); renderSettingsPopover(); persistPrefs(); }
    if (btn.dataset.font) { applyFontPair(btn.dataset.font); renderSettingsPopover(); persistPrefs(); }
    if (btn.dataset.tl) { p.timeline_style = btn.dataset.tl; timeline.setStyle(btn.dataset.tl); renderSettingsPopover(); persistPrefs(); }
    if (btn.dataset.beatstyle) { p.beat_style = btn.dataset.beatstyle; viz.setStyle(p.beat_style, p.edge_style); renderSettingsPopover(); persistPrefs(); }
    if (btn.dataset.edgestyle) { p.edge_style = btn.dataset.edgestyle; viz.setStyle(p.beat_style, p.edge_style); renderSettingsPopover(); persistPrefs(); }
  };
  el.querySelector("#sBlur").oninput = (e) => { p.glass_blur_px = Number(e.target.value); document.documentElement.style.setProperty("--glass-blur", `${p.glass_blur_px}px`); persistPrefs(); };
  el.querySelector("#sScale").oninput = (e) => { p.lyric_scale = Number(e.target.value); document.documentElement.style.setProperty("--lyric-scale", String(p.lyric_scale)); persistPrefs(); };
  el.querySelector("#sExtreme").onchange = (e) => { p.extreme_lyrics = e.target.checked; lyrics.setExtreme(p.extreme_lyrics); $("extremeBtn").classList.toggle("is-active", p.extreme_lyrics); persistPrefs(); };
  el.querySelector("#sBeat").onchange = (e) => { p.beat_edges = e.target.checked; document.body.dataset.beat = String(p.beat_edges); viz.setEdgesEnabled(p.beat_edges); persistPrefs(); };
  el.querySelector("#sFolders").onchange = (e) => { p.show_home_folders = e.target.checked; document.body.classList.toggle("has-folders", p.show_home_folders); persistPrefs(); };
  el.querySelector("#sScope").onchange = (e) => { p.oscilloscope = e.target.checked; viz.setOscilloscope(p.oscilloscope); $("scopeToggle").checked = p.oscilloscope; persistPrefs(); };
  el.querySelector("#sCoverCol").onchange = (e) => { p.auto_cover_colors = e.target.checked; persistPrefs(); };
  el.querySelector("#sAuto").onchange = (e) => { p.autoplay = e.target.checked; persistPrefs(); };
}

function renderEqControls() {
  $("eqPresets").innerHTML = Object.keys(EQ_PRESETS)
    .map((n) => `<button class="chip" data-eqp="${n}">${n}</button>`)
    .join("");
  $("eqPresets").onclick = (e) => {
    const b = e.target.closest("[data-eqp]");
    if (!b) return;
    state.library.preferences.eq_gains = [...EQ_PRESETS[b.dataset.eqp]];
    state.library.preferences.eq_enabled = true;
    applyPreferences();
    persistPrefs();
    toast(`EQ: ${b.dataset.eqp}`);
  };

  const modes = ["off", "around", "wide", "hall", "orbit"];
  $("spatialPills").innerHTML = modes
    .map((m) => `<button class="chip ${(state.library.preferences.spatial_mode || "off") === m ? "is-active" : ""}" data-sp="${m}">${m[0].toUpperCase() + m.slice(1)}</button>`)
    .join("");
  $("spatialPills").onclick = (e) => {
    const b = e.target.closest("[data-sp]");
    if (!b) return;
    state.library.preferences.spatial_mode = b.dataset.sp;
    applyPreferences();
    renderEqControls();
    persistPrefs();
  };
}

function renderQueuePopover() {
  const el = $("queuePanel");
  if (!state.queue.length) {
    el.innerHTML = `<div class="pop-sec"><h4>Up Next</h4><p class="muted lbl">Queue is empty.</p></div>`;
    return;
  }
  el.innerHTML = `<div class="pop-sec"><h4>Up Next (${state.queue.length})</h4><div id="qItems"></div></div>`;
  const box = el.querySelector("#qItems");
  state.queue.forEach((t, idx) => {
    const b = document.createElement("button");
    b.className = `q-item ${idx === state.queueIdx ? "is-active" : ""}`;
    b.innerHTML = `<img alt="" /><div><b></b><small></small></div>`;
    b.querySelector("img").src = t.thumbnail_url || t.artwork_url || "";
    b.querySelector("b").textContent = t.title;
    b.querySelector("small").textContent = `${t.artist} · ${srcLabel(t.source)}`;
    b.addEventListener("click", () => { playAt(idx); el.hidden = true; });
    box.appendChild(b);
  });
}

function renderSongMenu() {
  const t = state.currentTrack;
  if (!t) return;
  const el = $("songMenu");
  const plOptions = state.library.playlists
    .map((pl) => `<button data-addpl="${pl.id}">+ ${pl.name.replace(/</g, "&lt;")}</button>`)
    .join("");
  el.innerHTML = `
    <button data-act="like">${isLiked(t.uid) ? "Remove Like" : "Like Song"} <span>♥</span></button>
    <button data-act="radio">Start Song Radio <span>∞</span></button>
    <button data-act="ab">Repeat A–B Part <span>⇄</span></button>
    <button data-act="drive">Drive Mode <span>◉</span></button>
    <button data-act="story">Make Story Card PNG <span>▭</span></button>
    <button data-act="vinyl">${state.mode === "cover" ? "Show Lyrics Stage" : "Show Spinning Vinyl"} <span>◎</span></button>
    <button data-act="extreme">${state.library.preferences.extreme_lyrics ? "Normal Lyrics" : "Extreme Cut Mode"} <span>⚡</span></button>
    <button data-act="playlist">Save to New Playlist <span>＋</span></button>
    ${plOptions}`;

  el.onclick = async (e) => {
    const plId = e.target.closest("[data-addpl]")?.dataset?.addpl;
    if (plId) {
      el.hidden = true;
      state.library = await addTrackToPlaylist(plId, t);
      toast("Added to playlist");
      return;
    }
    const act = e.target.closest("[data-act]")?.dataset?.act;
    if (!act) return;
    el.hidden = true;
    if (act === "like") await handleLike(t);
    else if (act === "radio") await startRadio(t);
    else if (act === "ab") { $("abBar").hidden = false; }
    else if (act === "drive") $("driveDlg").showModal();
    else if (act === "story") openStoryCard(t);
    else if (act === "vinyl") setMode(state.mode === "cover" ? "lyrics" : "cover");
    else if (act === "extreme") {
      state.library.preferences.extreme_lyrics = !state.library.preferences.extreme_lyrics;
      applyPreferences();
      persistPrefs();
    } else if (act === "playlist") {
      const name = prompt("Playlist name:", `${t.artist} Mix`);
      if (name?.trim()) {
        const res = await upsertPlaylist({ name: name.trim(), tracks: [t] });
        state.library = res.library;
        renderHomeChrome();
        toast(`Saved to “${name.trim()}”`);
      }
    }
  };
}

function openStoryCard(track) {
  const dlg = $("storyDlg");
  const cv = $("storyCanvas");
  const ctx = cv.getContext("2d");
  const styles = getComputedStyle(document.documentElement);
  const bg = styles.getPropertyValue("--bg").trim() || "#0b0503";
  const a = styles.getPropertyValue("--a").trim() || "#ff4a1c";
  const b = styles.getPropertyValue("--b").trim() || "#ffb21e";

  const draw = (img = null) => {
    const g = ctx.createLinearGradient(0, 0, cv.width, cv.height);
    g.addColorStop(0, bg); g.addColorStop(0.5, a); g.addColorStop(1, b);
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, cv.width, cv.height);
    ctx.fillStyle = "rgba(8,9,12,0.58)";
    ctx.fillRect(0, 0, cv.width, cv.height);
    if (img) {
      ctx.save();
      ctx.beginPath(); ctx.roundRect(90, 120, 360, 360, 26); ctx.clip();
      ctx.drawImage(img, 90, 120, 360, 360);
      ctx.restore();
    }
    ctx.fillStyle = "#fff";
    ctx.font = "800 34px system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.fillText(track.title.slice(0, 24), cv.width / 2, 550);
    ctx.fillStyle = "rgba(255,255,255,0.72)";
    ctx.font = "500 20px system-ui, sans-serif";
    ctx.fillText(track.artist.slice(0, 32), cv.width / 2, 586);
    const line = lyrics.getActiveLineText() || "Turn silence into song";
    ctx.fillStyle = a;
    ctx.font = "italic 600 30px Georgia, serif";
    const words = line.split(" ");
    let row = "", y = 685;
    words.forEach((w) => {
      if ((row + " " + w).length > 26) { ctx.fillText(row, cv.width / 2, y); row = w; y += 38; }
      else row = row ? `${row} ${w}` : w;
    });
    if (row) ctx.fillText(row, cv.width / 2, y);
    ctx.fillStyle = "rgba(255,255,255,0.45)";
    ctx.font = "500 14px ui-monospace, monospace";
    ctx.fillText("GLASSNOTE v2.0 · RUST EDITION", cv.width / 2, 910);
  };

  draw(null);
  const art = track.artwork_url || track.thumbnail_url;
  if (art) {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => draw(img);
    img.src = art;
  }
  dlg.showModal();
}

function makeTrackRow(track, list, idx, opts = {}) {
  const row = document.createElement("div");
  row.className = "res-row";
  row.innerHTML = `<img alt="" /><b></b><span></span><span class="src-badge"></span><span class="dur"></span><div style="display:flex;gap:2px;justify-content:flex-end"></div>`;
  const img = row.querySelector("img");
  img.src = track.thumbnail_url || track.artwork_url || "";
  img.onerror = () => (img.style.visibility = "hidden");
  row.querySelector("b").textContent = track.title;
  row.querySelector("span").textContent = track.artist;
  row.querySelector(".src-badge").textContent = srcLabel(track.source);
  row.querySelector(".dur").textContent = fmtTime(track.duration_secs);
  const acts = row.lastElementChild;
  const qBtn = document.createElement("button");
  qBtn.className = "icon-btn"; qBtn.textContent = "+"; qBtn.title = "Add to queue";
  qBtn.onclick = (e) => { e.stopPropagation(); state.queue.push(track); toast(`Queued “${track.title}”`); };
  acts.appendChild(qBtn);

  if (opts.onRemove) {
    const rmBtn = document.createElement("button");
    rmBtn.className = "icon-btn"; rmBtn.textContent = "×"; rmBtn.title = "Remove from playlist";
    rmBtn.onclick = (e) => { e.stopPropagation(); opts.onRemove(idx); };
    acts.appendChild(rmBtn);
  } else {
    const lBtn = document.createElement("button");
    lBtn.className = `icon-btn like ${isLiked(track.uid) ? "is-liked" : ""}`;
    lBtn.innerHTML = `<svg viewBox="0 0 24 24"><path d="M12 20.5s-7.5-4.6-9.3-9.2C1.5 8.1 3.6 4.5 7.2 4.5c2.1 0 3.6 1.2 4.8 2.9 1.2-1.7 2.7-2.9 4.8-2.9 3.6 0 5.7 3.6 4.5 6.8-1.8 4.6-9.3 9.2-9.3 9.2z"/></svg>`;
    lBtn.onclick = (e) => { e.stopPropagation(); handleLike(track); };
    acts.appendChild(lBtn);
  }

  if (opts.draggable) {
    row.draggable = true;
    row.ondragstart = (e) => {
      row.classList.add("is-dragging");
      e.dataTransfer.setData("text/plain", String(idx));
    };
    row.ondragend = () => row.classList.remove("is-dragging");
    row.ondragover = (e) => { e.preventDefault(); row.classList.add("drag-over"); };
    row.ondragleave = () => row.classList.remove("drag-over");
    row.ondrop = (e) => {
      e.preventDefault();
      row.classList.remove("drag-over");
      const from = Number(e.dataTransfer.getData("text/plain"));
      if (Number.isInteger(from) && from !== idx && opts.onReorder) opts.onReorder(from, idx);
    };
  }

  row.onclick = () => { playFromList(list, idx); $("searchDlg").close(); $("libDlg").close(); };
  return row;
}

function renderRecentSearches() {
  const box = $("searchRecent");
  const list = state.library.preferences.recent_searches || [];
  if (!list.length) { box.innerHTML = ""; return; }
  box.innerHTML = `<span class="lbl muted" style="align-self:center;margin-right:4px">Recent:</span>` +
    list.slice(0, 6).map((q) => `<button class="chip">${q.replace(/</g, "&lt;")}</button>`).join("");
  box.querySelectorAll(".chip").forEach((c) => {
    c.onclick = () => { $("searchInput").value = c.textContent; runSearch(c.textContent); };
  });
}

function pushRecentSearch(q) {
  const clean = q.trim();
  if (!clean || clean.length < 2 || clean.startsWith("http")) return;
  const list = (state.library.preferences.recent_searches || []).filter((x) => x.toLowerCase() !== clean.toLowerCase());
  list.unshift(clean);
  state.library.preferences.recent_searches = list.slice(0, 12);
  persistPrefs();
  renderRecentSearches();
}

async function runSearch(q) {
  const query = q.trim();
  const resEl = $("searchResults");
  const hero = $("searchHero");
  if (!query) {
    $("searchStatus").textContent = "Song, artist, typo — or paste a YouTube / Audius link.";
    resEl.innerHTML = ""; hero.hidden = true;
    renderRecentSearches();
    return;
  }

  // Direct URL link resolver (YouTube / Audius)
  if (/^https?:\/\//i.test(query)) {
    $("searchStatus").textContent = "Importing link…";
    try {
      const tracks = await resolveLink(query);
      if (tracks.length) {
        $("searchStatus").textContent = `Resolved ${tracks.length} track${tracks.length > 1 ? "s" : ""} from link.`;
        hero.hidden = true;
        resEl.innerHTML = "";
        tracks.forEach((t, i) => resEl.appendChild(makeTrackRow(t, tracks, i)));
        return;
      }
    } catch (err) {
      $("searchStatus").textContent = `Link error: ${err.message}`;
      return;
    }
  }

  $("searchStatus").textContent = "Searching iTunes HD, Audius 320k & YouTube…";
  try {
    const data = await searchTracks({ query, source: state.searchSource, limit: 24 });
    const tracks = data.tracks || [];
    $("searchStatus").textContent = `${tracks.length} songs found.`;
    if (tracks.length) {
      pushRecentSearch(query);
      hero.hidden = false;
      const top = tracks[0];
      hero.innerHTML = `
        <div class="hero-top-card" id="heroTop">
          <img alt="" src="${top.artwork_url || top.thumbnail_url || ""}" />
          <div><span class="src-badge">${srcLabel(top.source)}</span><h3></h3><span class="muted"></span></div>
        </div>
        <div id="heroFour" style="display:flex;flex-direction:column;gap:2px"></div>`;
      hero.querySelector("h3").textContent = top.title;
      hero.querySelector(".muted").textContent = top.artist;
      hero.querySelector("#heroTop").onclick = () => { playFromList(tracks, 0); $("searchDlg").close(); };
      const four = hero.querySelector("#heroFour");
      tracks.slice(1, 5).forEach((t, i) => four.appendChild(makeTrackRow(t, tracks, i + 1)));
      resEl.innerHTML = "";
      tracks.slice(5).forEach((t, i) => resEl.appendChild(makeTrackRow(t, tracks, i + 5)));
    } else {
      hero.hidden = true;
      resEl.innerHTML = `<p class="muted lbl">No matches.</p>`;
    }
  } catch (err) {
    $("searchStatus").textContent = `Search failed: ${err.message}`;
  }
}

function timeOfDayMix() {
  const hr = new Date().getHours();
  if (hr < 11) return { label: "Morning Light", genre: "Indie" };
  if (hr < 17) return { label: "Afternoon Focus", genre: "Electronic" };
  if (hr < 22) return { label: "Golden Evening", genre: "Pop" };
  return { label: "Late Night Drift", genre: "Ambient" };
}

async function openLibrary(tab = "explore") {
  state.libTab = tab;
  if (!$("libDlg").open) $("libDlg").showModal();
  document.querySelectorAll("#libTabs [data-tab]").forEach((b) => b.classList.toggle("is-active", b.dataset.tab === tab));
  const box = $("libContent");
  const acts = $("libActions");
  acts.innerHTML = "";
  const titles = { explore: "Explore", liked: "Liked Songs", recent: "History", playlists: "Playlists", stats: "Your Stats" };
  $("libTitle").textContent = titles[tab] || "Library";

  if (tab === "explore") {
    const tod = timeOfDayMix();
    const genres = ["", "Pop", "Hip-Hop", "Electronic", "Lo-Fi", "Indie", "Rock", "Ambient"];
    const bar = document.createElement("div");
    bar.className = "chips";
    bar.style.marginBottom = "12px";
    bar.innerHTML = `<button class="chip ${state.exploreGenre === tod.genre ? "is-active" : ""}" data-g="${tod.genre}">✦ ${tod.label}</button>` +
      genres.map((g) => `<button class="chip ${state.exploreGenre === g ? "is-active" : ""}" data-g="${g}">${g || "All Charts"}</button>`).join("");
    bar.onclick = (e) => {
      const b = e.target.closest("[data-g]");
      if (!b) return;
      state.exploreGenre = b.dataset.g;
      openLibrary("explore");
    };
    box.innerHTML = "";
    box.appendChild(bar);
    const wait = document.createElement("p");
    wait.className = "muted lbl";
    wait.textContent = "Loading charts from Audius & YouTube…";
    box.appendChild(wait);
    try {
      const data = await fetchTrending({ source: "all", genre: state.exploreGenre, limit: 24 });
      wait.remove();
      const grid = document.createElement("div");
      grid.className = "explore-grid";
      (data.tracks || []).forEach((t, i) => {
        const c = document.createElement("button");
        c.className = "exp-card";
        c.innerHTML = `<img alt="" /><b></b><small></small>`;
        c.querySelector("img").src = t.thumbnail_url || t.artwork_url || "";
        c.querySelector("b").textContent = t.title;
        c.querySelector("small").textContent = `${t.artist} · ${srcLabel(t.source)}`;
        c.onclick = () => { playFromList(data.tracks, i); $("libDlg").close(); };
        grid.appendChild(c);
      });
      box.appendChild(grid);
    } catch (e) {
      wait.textContent = `Could not load charts: ${e.message}`;
    }
  } else if (tab === "liked" || tab === "recent") {
    const items = tab === "liked" ? state.library.liked : state.library.history;
    box.innerHTML = "";
    if (!items.length) box.innerHTML = `<p class="muted lbl">Nothing here yet.</p>`;
    items.forEach((t, i) => box.appendChild(makeTrackRow(t, items, i)));
  } else if (tab === "playlists") {
    if (state.openPlaylistId) {
      const pl = state.library.playlists.find((x) => x.id === state.openPlaylistId);
      if (!pl) { state.openPlaylistId = null; return openLibrary("playlists"); }
      $("libTitle").textContent = pl.name;
      const backBtn = document.createElement("button"); backBtn.className = "pill ghost"; backBtn.textContent = "← All Lists";
      backBtn.onclick = () => { state.openPlaylistId = null; state.playlistFilter = ""; openLibrary("playlists"); };
      const renBtn = document.createElement("button"); renBtn.className = "pill ghost"; renBtn.textContent = "Rename";
      renBtn.onclick = async () => {
        const next = prompt("Rename playlist:", pl.name);
        if (!next?.trim()) return;
        const res = await upsertPlaylist({ id: pl.id, name: next.trim(), description: pl.description || "", tracks: pl.tracks });
        state.library = res.library;
        openLibrary("playlists");
      };
      const playAll = document.createElement("button"); playAll.className = "pill"; playAll.textContent = "Play All";
      playAll.onclick = () => { if (pl.tracks.length) { playFromList(pl.tracks, 0); $("libDlg").close(); } };
      acts.append(backBtn, renBtn, playAll);

      box.innerHTML = "";
      const tb = document.createElement("div");
      tb.className = "pl-toolbar";
      const filt = document.createElement("input");
      filt.className = "pl-filter";
      filt.placeholder = "Filter inside playlist… (drag rows to reorder)";
      filt.value = state.playlistFilter;
      filt.oninput = (e) => { state.playlistFilter = e.target.value; renderPlaylistRows(); };
      tb.appendChild(filt);
      box.appendChild(tb);
      const listWrap = document.createElement("div");
      box.appendChild(listWrap);

      const renderPlaylistRows = () => {
        listWrap.innerHTML = "";
        const needle = state.playlistFilter.trim().toLowerCase();
        const filtered = pl.tracks.map((t, origIdx) => ({ t, origIdx }))
          .filter(({ t }) => !needle || t.title.toLowerCase().includes(needle) || t.artist.toLowerCase().includes(needle));
        if (!filtered.length) { listWrap.innerHTML = `<p class="muted lbl">No songs match.</p>`; return; }
        filtered.forEach(({ t, origIdx }) => {
          listWrap.appendChild(makeTrackRow(t, pl.tracks, origIdx, {
            draggable: !needle,
            onReorder: async (from, to) => {
              const moved = pl.tracks.splice(from, 1)[0];
              pl.tracks.splice(to, 0, moved);
              const res = await upsertPlaylist({ id: pl.id, name: pl.name, description: pl.description || "", tracks: pl.tracks });
              state.library = res.library;
              renderPlaylistRows();
            },
            onRemove: async (rmIdx) => {
              pl.tracks.splice(rmIdx, 1);
              const res = await upsertPlaylist({ id: pl.id, name: pl.name, description: pl.description || "", tracks: pl.tracks });
              state.library = res.library;
              renderPlaylistRows();
            },
          }));
        });
      };
      renderPlaylistRows();
      return;
    }

    const newBtn = document.createElement("button");
    newBtn.className = "pill"; newBtn.textContent = "+ New Playlist";
    newBtn.onclick = async () => {
      const name = prompt("Playlist name:");
      if (!name?.trim()) return;
      const res = await upsertPlaylist({ name: name.trim(), tracks: state.currentTrack ? [state.currentTrack] : [] });
      state.library = res.library;
      renderHomeChrome();
      openLibrary("playlists");
    };
    acts.appendChild(newBtn);
    box.innerHTML = "";
    if (!state.library.playlists.length) box.innerHTML = `<p class="muted lbl">No playlists yet.</p>`;
    const grid = document.createElement("div");
    grid.className = "explore-grid";
    state.library.playlists.forEach((pl) => {
      const c = document.createElement("div");
      c.className = "exp-card";
      c.innerHTML = `<b></b><small></small><div style="display:flex;gap:6px;margin-top:6px;flex-wrap:wrap"></div>`;
      c.querySelector("b").textContent = pl.name;
      c.querySelector("small").textContent = `${pl.tracks.length} songs`;
      const row = c.lastElementChild;
      const ob = document.createElement("button"); ob.className = "chip is-active"; ob.textContent = "Open";
      ob.onclick = () => { state.openPlaylistId = pl.id; openLibrary("playlists"); };
      const pb = document.createElement("button"); pb.className = "chip"; pb.textContent = "Play";
      pb.onclick = () => { if (pl.tracks.length) { playFromList(pl.tracks, 0); $("libDlg").close(); } };
      const db = document.createElement("button"); db.className = "chip"; db.textContent = "Delete";
      db.onclick = async () => { state.library = await removePlaylist(pl.id); openLibrary("playlists"); renderHomeChrome(); };
      row.append(ob, pb, db);
      grid.appendChild(c);
    });
    box.appendChild(grid);
  } else if (tab === "stats") {
    const s = state.library.stats || {};
    const mins = Math.floor((s.total_seconds_listened || 0) / 60);
    const artists = Object.entries(s.artist_plays || {}).sort((a, b) => b[1] - a[1]).slice(0, 6);
    box.innerHTML = `
      <div class="stats-grid">
        <div class="stat-box"><b>${s.total_plays || 0}</b><span>Plays</span></div>
        <div class="stat-box"><b>${mins}</b><span>Minutes</span></div>
        <div class="stat-box"><b>${Object.keys(s.artist_plays || {}).length}</b><span>Artists</span></div>
        <div class="stat-box"><b>${state.library.liked.length}</b><span>Liked</span></div>
      </div>
      <div class="pop-sec"><h4>Top Artists</h4>${artists.map(([n, c]) => `<div class="set-row"><span>${n.replace(/</g, "&lt;")}</span><span class="lbl muted">${c}×</span></div>`).join("") || `<p class="muted lbl">Play music to build stats.</p>`}</div>`;
  }
}

/* ---------- Command Palette (Ctrl+K Innovation) ---------- */
function buildCommandItems(query = "") {
  const q = query.trim().toLowerCase();
  const items = [
    { label: "Search songs or paste URL", tag: "Action", run: () => { $("searchDlg").showModal(); $("searchInput").focus(); } },
    { label: "Toggle Extreme Lyrics Cuts", tag: "Lyrics", run: () => { state.library.preferences.extreme_lyrics = !state.library.preferences.extreme_lyrics; applyPreferences(); persistPrefs(); } },
    { label: "Toggle Spinning Vinyl / Lyrics", tag: "View", run: () => setMode(state.mode === "cover" ? "lyrics" : "cover") },
    { label: "Open Drive Mode", tag: "View", run: () => $("driveDlg").showModal() },
    { label: "Open Library & Explore", tag: "View", run: () => openLibrary("explore") },
    { label: "Toggle Stereo Oscilloscope", tag: "FX", run: () => { state.library.preferences.oscilloscope = !state.library.preferences.oscilloscope; applyPreferences(); persistPrefs(); } },
    { label: "Toggle Dynamic Island", tag: "View", run: () => toggleIsland() },
    { label: "Start Song Radio", tag: "Queue", run: () => state.currentTrack && startRadio(state.currentTrack) },
    { label: "About & Diagnostics", tag: "System", run: openAbout },
  ];
  MOODS.forEach((m) => items.push({ label: `Mood: ${m.name}`, tag: "Mood", run: () => { applyMoodByName(m.name); persistPrefs(); } }));
  SHADER_THEMES.forEach((s) => items.push({ label: `Shader: ${s}`, tag: "Shader", run: () => { state.library.preferences.background_shader = s; shader.setShader(s); persistPrefs(); } }));
  LYRIC_ANIMATIONS.forEach((a) => items.push({ label: `Animation: ${a.name}`, tag: "Lyrics", run: () => { state.library.preferences.lyric_animation = a.id; lyrics.setAnimationMode(a.id); persistPrefs(); } }));
  APP_SKINS.forEach((sk) => items.push({ label: `Skin: ${sk.name}`, tag: "Theme", run: () => { state.library.preferences.theme_preset = sk.id; applyPreferences(); persistPrefs(); } }));
  BEAT_STYLES.forEach((bs) => items.push({ label: `Beat Ring: ${bs}`, tag: "Viz", run: () => { state.library.preferences.beat_style = bs; viz.setStyle(bs, state.library.preferences.edge_style); persistPrefs(); } }));
  TIMELINE_STYLES.forEach((tl) => items.push({ label: `Timeline: ${tl}`, tag: "Viz", run: () => { state.library.preferences.timeline_style = tl; timeline.setStyle(tl); persistPrefs(); } }));
  return items.filter((it) => !q || it.label.toLowerCase().includes(q) || it.tag.toLowerCase().includes(q)).slice(0, 28);
}

function renderCmdPalette() {
  const q = $("cmdInput").value;
  state.cmdItems = buildCommandItems(q);
  state.cmdIdx = 0;
  const list = $("cmdList");
  list.innerHTML = "";
  state.cmdItems.forEach((it, idx) => {
    const b = document.createElement("button");
    b.className = `cmd-item ${idx === 0 ? "is-selected" : ""}`;
    b.innerHTML = `<span>${it.label}</span><small>${it.tag}</small>`;
    b.onclick = () => { $("cmdDlg").close(); it.run(); };
    list.appendChild(b);
  });
}

function openCmdPalette() {
  $("cmdDlg").showModal();
  $("cmdInput").value = "";
  renderCmdPalette();
  $("cmdInput").focus();
}

async function handleLike(track) {
  try {
    const res = await toggleLikeTrack(track);
    state.library = res.library;
    if (state.currentTrack?.uid === track.uid) $("likeBtn").classList.toggle("is-liked", res.liked);
    renderHomeChrome();
  } catch (e) { toast(`Error: ${e.message}`); }
}

async function startRadio(track) {
  toast(`Starting radio from ${track.artist}…`);
  const more = await fetchRadio(track.artist, track.title, 12);
  const fresh = more.filter((m) => m.uid !== track.uid);
  if (fresh.length) {
    state.queue = [track, ...fresh];
    state.queueIdx = 0;
    toast(`Added ${fresh.length} radio tracks to queue`);
    prefetchStreams(state.queue.slice(1, 4));
  }
}

function updateNowUI(track) {
  const art = track.artwork_url || track.thumbnail_url || "";
  document.body.classList.toggle("has-art", Boolean(art));
  $("nowTitle").textContent = track.title;
  $("nowArtist").textContent = track.artist;
  $("nowSource").hidden = false;
  $("nowSource").textContent = srcLabel(track.source);
  $("qualityBadge").hidden = true;
  $("nowCover").hidden = false;
  $("nowCover").style.backgroundImage = art ? `url("${art}")` : "";
  $("playArt").style.backgroundImage = art ? `url("${art}")` : "";
  $("csArt").style.backgroundImage = art ? `url("${art}")` : "";
  $("csTitle").textContent = track.title;
  $("csSub").textContent = `${track.artist} · ${srcLabel(track.source)}`;
  $("dvArt").style.backgroundImage = art ? `url("${art}")` : "";
  $("dvTitle").textContent = track.title;
  $("dvArtist").textContent = track.artist;
  $("fiArt").style.backgroundImage = art ? `url("${art}")` : "";
  $("fiTitle").textContent = track.title;
  $("fiArtist").textContent = track.artist;
  $("likeBtn").disabled = false;
  $("nowMore").disabled = false;
  $("likeBtn").classList.toggle("is-liked", isLiked(track.uid));

  const off = state.library.lyrics_offsets_ms[track.uid] || 0;
  lyrics.setOffsetMs(off);
  $("offReadout").textContent = `sync ${(off / 1000).toFixed(2)}`;

  if (state.library.preferences.auto_cover_colors) {
    updateAmbientFromArtwork(art, track.title, (rgb) => shader.setPaletteRgb(rgb));
  }
  renderHomeChrome();
  pushIslandSnapshot();
}

function pushIslandSnapshot(force = false) {
  const now = performance.now();
  if (!force && now - state.lastIslandEmit < 250) return;
  state.lastIslandEmit = now;
  if (!isDesktopTauri()) return;
  const a = getAudio();
  emitIslandState({
    title: state.currentTrack?.title || "Glassnote",
    artist: state.currentTrack?.artist || "Paused",
    art: state.currentTrack?.thumbnail_url || state.currentTrack?.artwork_url || "",
    playing: !a.paused,
    cur: a.currentTime || 0,
    dur: a.duration || state.currentTrack?.duration_secs || 0,
    accent: getComputedStyle(document.documentElement).getPropertyValue("--a").trim() || "#ff4a1c",
    bass: Number(document.documentElement.style.getPropertyValue("--bass") || 0),
    liked: state.currentTrack ? isLiked(state.currentTrack.uid) : false,
  });
}

async function playFromList(list, index) {
  state.queue = [...list];
  await playAt(index, false);
}

async function playAt(index, useCrossfade = false) {
  if (index < 0 || index >= state.queue.length) return;
  state.queueIdx = index;
  let track = state.queue[index];
  state.currentTrack = track;
  state.abA = null; state.abB = null; $("abRange").hidden = true;
  state.xfadeTriggeredFor = null;
  updateNowUI(track);
  if (state.mode === "home") setMode("lyrics");
  lyrics.showLoading();
  $("syncModeTag").hidden = false;
  $("syncModeTag").textContent = track.source === "catalog" ? "Matching…" : "Syncing…";

  if (track.source === "catalog") {
    try {
      const resolved = await resolvePlayableTrack(track);
      if (state.currentTrack?.uid !== track.uid) return;
      track = resolved;
      state.currentTrack = track;
      state.queue[index] = track;
      updateNowUI(track);
    } catch (e) {
      toast(`Could not resolve stream: ${e.message}`);
      $("syncModeTag").textContent = "Unavailable";
      return;
    }
  }

  dsp.ensureReady();
  const xfade = useCrossfade ? Number(state.library.preferences.crossfade_secs || 0) : 0;
  const oldDeckKey = activeDeckKey;
  const nextDeckKey = xfade > 0 ? (activeDeckKey === "a" ? "b" : "a") : activeDeckKey;
  const targetEl = decks[nextDeckKey];
  const oldEl = decks[oldDeckKey];

  activeDeckKey = nextDeckKey;
  dsp.setActiveElement(targetEl);
  targetEl.src = buildStreamUrl(track);
  targetEl.volume = Math.min(1, Number($("volSlider").value || 1));

  if (xfade > 0 && oldEl !== targetEl) {
    dsp.crossfadeTo(nextDeckKey, xfade);
    setTimeout(() => { if (activeDeckKey !== oldDeckKey) oldEl.pause(); }, xfade * 1000 + 250);
  } else {
    if (oldEl !== targetEl) oldEl.pause();
    dsp.crossfadeTo(nextDeckKey, 0.05);
  }

  targetEl.play().catch((e) => toast(`Playback error: ${e.message}`));
  recordTrackHistory(track).then((lib) => { state.library = lib; renderHomeChrome(); }).catch(() => {});

  // Prefetch next 3 YouTube queue tracks in background
  prefetchStreams(state.queue.slice(index + 1, index + 4));

  // Fetch stream quality & loudness metadata for live badge + normalization
  fetchStreamMeta(track).then((meta) => {
    if (!meta || state.currentTrack?.uid !== track.uid) return;
    dsp.updateState({ loudnessDb: typeof meta.loudness_db === "number" ? meta.loudness_db : null });
    const parts = [];
    if (meta.mime_type?.includes("opus") || meta.mime_type?.includes("webm")) parts.push("Opus");
    else if (meta.mime_type?.includes("mp4") || meta.mime_type?.includes("aac")) parts.push("AAC");
    else if (track.source === "audius") parts.push("MP3");
    if (meta.bitrate_kbps) parts.push(`${meta.bitrate_kbps}k`);
    if (typeof meta.loudness_db === "number") parts.push(`${meta.loudness_db > 0 ? "+" : ""}${meta.loudness_db.toFixed(1)} dB`);
    if (parts.length) {
      $("qualityBadge").textContent = parts.join(" · ");
      $("qualityBadge").hidden = false;
    }
  });

  try {
    const lyr = await fetchLyrics(track);
    if (state.currentTrack?.uid !== track.uid) return;
    lyrics.render(lyr);
    const map = { word_synced: "Word-Sync", line_synced: "Line-Sync", plain: "Plain", instrumental: "Instrumental", not_found: "No Lyrics" };
    $("syncModeTag").textContent = `${map[lyr.mode] || ""}${lyr.source ? ` · ${lyr.source.split(" ")[0]}` : ""}`;
    if (lyr.mode === "not_found" || lyr.mode === "instrumental") setMode("cover");
  } catch {
    if (state.currentTrack?.uid !== track.uid) return;
    $("syncModeTag").textContent = "Offline";
    setMode("cover");
  }
}

async function playNext(useCrossfade = false) {
  if (!state.queue.length) return;
  if (state.shuffle && state.queue.length > 1) {
    let n = Math.floor(Math.random() * state.queue.length);
    if (n === state.queueIdx) n = (n + 1) % state.queue.length;
    playAt(n, useCrossfade); return;
  }
  if (state.queueIdx + 1 < state.queue.length) {
    playAt(state.queueIdx + 1, useCrossfade);
  } else if (state.repeat === "all") {
    playAt(0, useCrossfade);
  } else if (state.library.preferences.autoplay && state.currentTrack) {
    const radio = await fetchRadio(state.currentTrack.artist, state.currentTrack.title, 8);
    const next = radio.filter((t) => !state.queue.some((q) => q.uid === t.uid));
    if (next.length) {
      state.queue.push(...next);
      playAt(state.queueIdx + 1, useCrossfade);
    }
  }
}

function playPrev() {
  const a = getAudio();
  if (a.currentTime > 4) { a.currentTime = 0; return; }
  if (!state.queue.length) return;
  playAt(state.queueIdx > 0 ? state.queueIdx - 1 : state.queue.length - 1, false);
}

async function toggleIsland(force = null) {
  state.island = force !== null ? force : !state.island;
  if (isDesktopTauri()) {
    await setDesktopIslandMode(state.island).catch(() => {});
    pushIslandSnapshot(true);
  } else {
    $("floatIsland").hidden = !state.island;
  }
}

async function openAbout() {
  $("aboutDlg").showModal();
  try {
    const d = await getDiagnostics();
    $("diagBox").innerHTML = `
      <span>Version</span><span>Glassnote v${d.version}</span>
      <span>Platform</span><span>${d.platform}</span>
      <span>YouTube</span><span>Pure-Rust Innertube (${d.yt_dlp_available ? `yt-dlp ${d.yt_dlp_version} backup` : "zero-setup"})</span>
      <span>Audius</span><span>${d.audius_endpoint}</span>
      <span>Lyrics</span><span>AMLL TTML + NetEase YRC + LRCLIB</span>
      <span>Cached Streams</span><span>${d.cached_streams}</span>
      <span>Library</span><span>${d.library_path}</span>`;
  } catch {
    $("diagBox").innerHTML = `<span>Status</span><span>Backend unreachable</span>`;
  }
}

function frame(now) {
  const dt = Math.min(0.05, Math.max(0.004, (now - state.lastVizNow) / 1000));
  state.lastVizNow = now;

  const energy = dsp.sampleEnergy();
  document.documentElement.style.setProperty("--bass", energy.beat.toFixed(3));
  shader.render(energy);

  const a = getAudio();
  const cur = a.currentTime || 0;
  const dur = a.duration || state.currentTrack?.duration_secs || 0;
  timeline.draw({
    progress: dur > 0 ? cur / dur : 0,
    freqData: dsp.freqData,
    playing: !a.paused,
    beat: energy.beat,
    timeSec: now / 1000,
    duration: dur,
  });

  if (state.mode !== "home") {
    viz.draw({
      now,
      dt,
      live: !a.paused,
      kick: energy.kick,
      freq: dsp.freqData,
      timeWave: dsp.timeData,
      sampleRate: dsp.ctx?.sampleRate || 48000,
      coverVisible: state.mode === "cover",
    });
  }

  lyrics.update(cur, energy);

  // Trigger DJ Crossfade before track end
  const xf = Number(state.library.preferences.crossfade_secs || 0);
  if (xf > 0 && !a.paused && dur > xf + 4 && dur - cur <= xf && state.repeat !== "one" && state.xfadeTriggeredFor !== state.currentTrack?.uid) {
    state.xfadeTriggeredFor = state.currentTrack?.uid;
    playNext(true);
  }

  if (state.abA != null && state.abB != null && cur >= state.abB) a.currentTime = state.abA;

  if ($("driveDlg").open) {
    $("dvClock").textContent = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    $("dvCur").textContent = fmtTime(cur);
    $("dvDur").textContent = fmtTime(dur);
    $("dvBar").style.width = dur > 0 ? `${(cur / dur) * 100}%` : "0%";
  }

  if (!a.paused) {
    pushIslandSnapshot();
    if (state.lastTick != null) {
      state.listenAcc += Math.max(0, (now - state.lastTick) / 1000);
      if (state.listenAcc >= 15) {
        const secs = Math.floor(state.listenAcc);
        state.listenAcc -= secs;
        recordListeningSeconds(secs).then((lib) => (state.library = lib)).catch(() => {});
      }
    }
    state.lastTick = now;
  } else state.lastTick = null;

  requestAnimationFrame(frame);
}

function attachDeckListeners(deckEl, key) {
  deckEl.onplay = () => {
    if (key !== activeDeckKey) return;
    document.body.classList.add("playing");
    $("dvPlay").textContent = "❚❚";
    $("fiPlay").textContent = "❚❚";
    pushIslandSnapshot(true);
  };
  deckEl.onpause = () => {
    if (key !== activeDeckKey) return;
    document.body.classList.remove("playing");
    $("dvPlay").textContent = "▶";
    $("fiPlay").textContent = "▶";
    pushIslandSnapshot(true);
  };
  deckEl.ontimeupdate = () => {
    if (key !== activeDeckKey || state.seeking) return;
    const cur = deckEl.currentTime || 0;
    const dur = deckEl.duration || state.currentTrack?.duration_secs || 0;
    $("curTime").textContent = fmtTime(cur);
    $("durTime").textContent = fmtTime(dur);
    if (dur > 0) $("seek").value = String(Math.round((cur / dur) * 1000));
  };
  deckEl.onended = () => {
    if (key !== activeDeckKey) return;
    if (state.repeat === "one") { deckEl.currentTime = 0; deckEl.play(); }
    else playNext(false);
  };
  deckEl.onerror = () => {
    if (key !== activeDeckKey) return;
    if (state.currentTrack) toast("Stream interrupted — retrying or try another source.");
  };
}

function bindEvents() {
  wireDesktopWindowControls($("winctl"), $("winMin"), $("winMax"), $("winClose"));
  renderEqControls();
  attachDeckListeners(decks.a, "a");
  attachDeckListeners(decks.b, "b");

  // Cursor 3D tilt parallax on .deck + directional Liquid Glass specular rim angle --la
  window.addEventListener("pointermove", (e) => {
    const nx = (e.clientX / window.innerWidth) * 2 - 1;
    const ny = (e.clientY / window.innerHeight) * 2 - 1;
    const deg = Math.round((Math.atan2(ny, nx) * 180) / Math.PI + 90);
    document.documentElement.style.setProperty("--mx", nx.toFixed(3));
    document.documentElement.style.setProperty("--my", ny.toFixed(3));
    document.documentElement.style.setProperty("--la", `${deg}deg`);
  }, { passive: true });

  $("toHome").onclick = () => setMode("home");
  $("homeNow").onclick = () => setMode("lyrics");
  $("nowCover").onclick = () => setMode(state.mode === "cover" ? "lyrics" : "cover");
  $("brand").onclick = openAbout;
  $("openAboutBtn").onclick = openAbout;
  $("aboutClose").onclick = () => $("aboutDlg").close();

  $("cta").onclick = () => { $("searchDlg").showModal(); renderRecentSearches(); $("searchInput").focus(); };
  $("openSearch").onclick = () => { $("searchDlg").showModal(); renderRecentSearches(); $("searchInput").focus(); };
  $("closeSearch").onclick = () => $("searchDlg").close();
  $("openLib").onclick = () => openLibrary("explore");
  $("closeLib").onclick = () => $("libDlg").close();
  $("cmdBtn").onclick = openCmdPalette;

  $("moodBtn").onclick = () => togglePopover("moodsPanel", renderMoodsPopover);
  $("settingsBtn").onclick = () => togglePopover("settingsPanel", renderSettingsPopover);
  $("eqBtn").onclick = () => togglePopover("eqPanel", renderEqControls);
  $("queueBtn").onclick = () => togglePopover("queuePanel", renderQueuePopover);
  $("nowMore").onclick = () => togglePopover("songMenu", renderSongMenu);
  $("extremeBtn").onclick = () => {
    state.library.preferences.extreme_lyrics = !state.library.preferences.extreme_lyrics;
    applyPreferences();
    persistPrefs();
    toast(state.library.preferences.extreme_lyrics ? "Extreme Lyrics Cuts: ON" : "Extreme Lyrics Cuts: OFF");
  };
  $("islandBtn").onclick = () => toggleIsland();
  $("fiExit").onclick = () => toggleIsland(false);
  $("fiPlay").onclick = () => { const a = getAudio(); state.currentTrack && (a.paused ? a.play() : a.pause()); };
  $("fsBtn").onclick = () => {
    if (!document.fullscreenElement) document.documentElement.requestFullscreen?.().catch(() => {});
    else document.exitFullscreen?.();
  };

  document.addEventListener("pointerdown", (e) => {
    if (e.target.closest(".popover") || e.target.closest("#moodBtn, #settingsBtn, #eqBtn, #queueBtn, #nowMore")) return;
    closePopovers();
  });

  // Search dialog input & live suggestions
  $("searchInput").oninput = (e) => {
    const val = e.target.value;
    clearTimeout(state.searchTimer);
    clearTimeout(state.suggTimer);
    state.searchTimer = setTimeout(() => runSearch(val), 280);
    if (!val.trim().startsWith("http")) {
      state.suggTimer = setTimeout(async () => {
        const suggs = await fetchSuggestions(val);
        $("suggChips").innerHTML = suggs.map((s) => `<button class="chip">${s.replace(/</g, "&lt;")}</button>`).join("");
        $("suggChips").querySelectorAll(".chip").forEach((c) => {
          c.onclick = () => { $("searchInput").value = c.textContent; runSearch(c.textContent); };
        });
      }, 200);
    }
  };
  document.querySelectorAll("#searchDlg [data-src]").forEach((p) => {
    p.onclick = () => {
      state.searchSource = p.dataset.src;
      document.querySelectorAll("#searchDlg [data-src]").forEach((x) => x.classList.toggle("is-active", x === p));
      runSearch($("searchInput").value);
    };
  });
  document.querySelectorAll("#libTabs [data-tab]").forEach((t) => {
    t.onclick = () => { state.openPlaylistId = null; openLibrary(t.dataset.tab); };
  });

  // Command palette input
  $("cmdInput").oninput = renderCmdPalette;
  $("cmdInput").onkeydown = (e) => {
    const rows = $("cmdList").querySelectorAll(".cmd-item");
    if (e.key === "ArrowDown") { e.preventDefault(); state.cmdIdx = Math.min(rows.length - 1, state.cmdIdx + 1); rows.forEach((r, i) => r.classList.toggle("is-selected", i === state.cmdIdx)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); state.cmdIdx = Math.max(0, state.cmdIdx - 1); rows.forEach((r, i) => r.classList.toggle("is-selected", i === state.cmdIdx)); }
    else if (e.key === "Enter" && state.cmdItems[state.cmdIdx]) { e.preventDefault(); $("cmdDlg").close(); state.cmdItems[state.cmdIdx].run(); }
  };

  // Transport
  $("playBtn").onclick = () => {
    const a = getAudio();
    if (state.currentTrack) (a.paused ? a.play().catch(() => {}) : a.pause());
    else $("openSearch").click();
  };
  $("prevBtn").onclick = playPrev;
  $("nextBtn").onclick = () => playNext(false);
  $("backBtn").onclick = () => { const a = getAudio(); a.currentTime = Math.max(0, a.currentTime - 10); };
  $("fwdBtn").onclick = () => { const a = getAudio(); a.currentTime = Math.min(a.duration || 9999, a.currentTime + 10); };
  $("shuffleBtn").onclick = () => { state.shuffle = !state.shuffle; $("shuffleBtn").classList.toggle("is-active", state.shuffle); };
  $("repeatBtn").onclick = () => {
    state.repeat = state.repeat === "off" ? "all" : state.repeat === "all" ? "one" : "off";
    $("repeatBtn").dataset.mode = state.repeat;
    $("repeatBtn").classList.toggle("is-active", state.repeat !== "off");
  };
  $("likeBtn").onclick = () => state.currentTrack && handleLike(state.currentTrack);

  // Sing / Karaoke bar
  $("singBtn").onclick = () => { $("singBar").hidden = !$("singBar").hidden; $("singBtn").classList.toggle("is-active", !$("singBar").hidden); };
  $("singClose").onclick = () => { $("singBar").hidden = true; $("singBtn").classList.remove("is-active"); };
  $("vocalSlider").oninput = (e) => {
    const val = Number(e.target.value);
    state.library.preferences.vocal_reduce_pct = val;
    $("vocalPct").textContent = `${100 - val}%`;
    dsp.updateState({ vocalReducePct: val });
    persistPrefs();
  };

  // EQ Controls
  $("eqSwitch").onclick = () => { state.library.preferences.eq_enabled = !state.library.preferences.eq_enabled; applyPreferences(); persistPrefs(); };
  $("boostSlider").oninput = (e) => {
    const val = Number(e.target.value);
    state.library.preferences.boost_pct = val;
    $("boostLbl").textContent = `${val}%`;
    dsp.updateState({ boostPct: val }); persistPrefs();
  };
  $("xfadeSlider").oninput = (e) => {
    const val = Number(e.target.value);
    state.library.preferences.crossfade_secs = val;
    $("xfadeLbl").textContent = val > 0 ? `${val}s` : "Off";
    persistPrefs();
  };
  [["clarityToggle", "clarity"], ["nightToggle", "night_mode"], ["crossfeedToggle", "crossfeed"], ["normalizeToggle", "normalize_volume"], ["scopeToggle", "oscilloscope"]].forEach(([id, k]) => {
    $(id).onchange = (e) => { state.library.preferences[k] = e.target.checked; applyPreferences(); persistPrefs(); };
  });

  // A-B Loop
  $("abA").onclick = () => { state.abA = getAudio().currentTime; $("abA").textContent = fmtTime(state.abA); updateAbRange(); };
  $("abB").onclick = () => { state.abB = getAudio().currentTime; $("abB").textContent = fmtTime(state.abB); updateAbRange(); };
  $("abX").onclick = () => { state.abA = null; state.abB = null; $("abBar").hidden = true; $("abRange").hidden = true; };
  const updateAbRange = () => {
    const dur = getAudio().duration || state.currentTrack?.duration_secs || 0;
    if (state.abA != null && state.abB != null && dur > 0 && state.abB > state.abA) {
      $("abRange").hidden = false;
      $("abRange").style.left = `${(state.abA / dur) * 100}%`;
      $("abRange").style.width = `${((state.abB - state.abA) / dur) * 100}%`;
    }
  };

  // Sync nudge
  const nudge = (ms) => {
    if (!state.currentTrack) return;
    const uid = state.currentTrack.uid;
    const next = (state.library.lyrics_offsets_ms[uid] || 0) + ms;
    state.library.lyrics_offsets_ms[uid] = next;
    lyrics.setOffsetMs(next);
    $("offReadout").textContent = `sync ${(next / 1000).toFixed(2)}`;
    saveLyricsOffset(uid, next).catch(() => {});
  };
  $("laterBtn").onclick = () => nudge(-200);
  $("soonerBtn").onclick = () => nudge(200);

  $("seek").oninput = () => (state.seeking = true);
  $("seek").onchange = (e) => {
    const a = getAudio();
    const dur = a.duration || state.currentTrack?.duration_secs || 0;
    if (dur > 0) a.currentTime = (Number(e.target.value) / 1000) * dur;
    state.seeking = false;
  };

  $("volSlider").oninput = (e) => {
    const v = Number(e.target.value);
    decks.a.volume = Math.min(1, v);
    decks.b.volume = Math.min(1, v);
    if (v > 1) {
      dsp.updateState({ boostPct: Math.round(v * 100) });
      $("boostLbl").textContent = `${Math.round(v * 100)}%`;
    } else {
      dsp.updateState({ boostPct: state.library.preferences.boost_pct || 100 });
    }
    if (v > 0) state.lastVol = v;
  };
  $("volBtn").onclick = () => {
    state.muted = !state.muted;
    const nv = state.muted ? 0 : state.lastVol;
    $("volSlider").value = String(nv);
    decks.a.volume = Math.min(1, nv);
    decks.b.volume = Math.min(1, nv);
  };

  // Drive & Story dialogs
  $("driveExit").onclick = () => $("driveDlg").close();
  $("dvPlay").onclick = () => { const a = getAudio(); state.currentTrack && (a.paused ? a.play() : a.pause()); };
  $("dvPrev").onclick = playPrev;
  $("dvNext").onclick = () => playNext(false);
  $("dvBack").onclick = () => { const a = getAudio(); a.currentTime = Math.max(0, a.currentTime - 10); };
  $("dvFwd").onclick = () => { const a = getAudio(); a.currentTime = Math.min(a.duration || 9999, a.currentTime + 10); };
  $("storyClose").onclick = () => $("storyDlg").close();
  $("storySave").onclick = () => {
    const a = document.createElement("a");
    a.download = `${(state.currentTrack?.title || "glassnote").replace(/\s+/g, "_")}_story.png`;
    a.href = $("storyCanvas").toDataURL("image/png");
    a.click();
  };

  // Listen for control commands coming back from native Tauri Island window
  if (window.__TAURI__?.event?.listen) {
    window.__TAURI__.event.listen("glassnote-island-cmd", (ev) => {
      const cmd = ev.payload;
      const a = getAudio();
      if (cmd === "toggle") state.currentTrack && (a.paused ? a.play() : a.pause());
      else if (cmd === "next") playNext(false);
      else if (cmd === "prev") playPrev();
      else if (cmd === "like" && state.currentTrack) handleLike(state.currentTrack);
      else if (cmd === "expand") toggleIsland(false);
    }).catch(() => {});
  }

  // Keyboard shortcuts
  window.addEventListener("keydown", (e) => {
    const typing = ["INPUT", "TEXTAREA"].includes(document.activeElement?.tagName);
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); openCmdPalette(); return; }
    if (e.ctrlKey && e.altKey && e.key.toLowerCase() === "i") { e.preventDefault(); toggleIsland(); return; }
    if (typing) return;
    if (e.key === "/") { e.preventDefault(); $("searchDlg").showModal(); renderRecentSearches(); $("searchInput").focus(); }
    else if (e.key === " ") { e.preventDefault(); const a = getAudio(); state.currentTrack && (a.paused ? a.play() : a.pause()); }
    else if (e.key.toLowerCase() === "m") {
      const idx = MOODS.findIndex((m) => m.name === state.library.preferences.mood_name);
      applyMoodByName(MOODS[(idx + 1) % MOODS.length].name);
      persistPrefs();
      toast(`Mood: ${state.library.preferences.mood_name}`);
    } else if (e.key.toLowerCase() === "l") openLibrary("explore");
    else if (e.key.toLowerCase() === "e") togglePopover("eqPanel", renderEqControls);
    else if (e.key.toLowerCase() === "q") togglePopover("queuePanel", renderQueuePopover);
    else if (e.key.toLowerCase() === "s") togglePopover("settingsPanel", renderSettingsPopover);
    else if (e.key.toLowerCase() === "f") $("fsBtn").click();
    else if (e.key.toLowerCase() === "x") $("volBtn").click();
    else if (e.key === "[") nudge(200);
    else if (e.key === "]") nudge(-200);
    else if (e.key === "ArrowRight") { const a = getAudio(); a.currentTime = Math.min(a.duration || 9999, a.currentTime + 5); }
    else if (e.key === "ArrowLeft") { const a = getAudio(); a.currentTime = Math.max(0, a.currentTime - 5); }
    else if (e.key === "Escape") closePopovers();
  });
}

async function boot() {
  bindEvents();
  requestAnimationFrame(frame);
  await initApi();
  try {
    state.library = await fetchLibrary();
  } catch {}
  applyPreferences();
  renderHomeChrome();
}

boot();
