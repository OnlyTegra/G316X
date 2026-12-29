/* Logitech G316 X 98 — Interactive Lights Workbench */
(function () {
  "use strict";

  var G = (window.G316X = window.G316X || {});

  var PRESETS = [
    { key: "lights.preset.cyan", hex: "#00B4E6" },
    { key: "lights.preset.white", hex: "#FFFFFF" },
    { key: "lights.preset.blue", hex: "#2563EB" },
    { key: "lights.preset.violet", hex: "#9333EA" },
    { key: "lights.preset.red", hex: "#EF4444" },
    { key: "lights.preset.green", hex: "#10B981" },
    { key: "lights.preset.amber", hex: "#F59E0B" },
    { key: "lights.preset.off", hex: "#000000" },
  ];

  var EFFECT_MODES = [
    "static",
    "rainbow",
    "rainbowFull",
    "starlight",
    "reactiveRipple",
    "breathing",
    "aurora",
    "heatmap",
    "scanner",
  ];

  var WAVE_DIRECTIONS = [
    { value: "left_to_right", glyph: "→" },
    { value: "right_to_left", glyph: "←" },
    { value: "top_to_bottom", glyph: "↓" },
    { value: "bottom_to_top", glyph: "↑" },
    { value: "center_out", glyph: "◎" },
    { value: "outside_in", glyph: "◉" },
  ];

  var EFFECT_ICONS = {
    static: [{ tag: "circle", cx: 8, cy: 8, r: 5 }],
    rainbow: [{ tag: "path", d: "M2 10c1.5-3 3-3 4.5 0s3 3 4.5 0 2.2-2.5 3-1" }],
    rainbowFull: [{ tag: "circle", cx: 8, cy: 8, r: 5 }, { tag: "path", d: "M8 3v10M3 8h10" }],
    starlight: [{ tag: "path", d: "M8 2.2 9.4 6.6 13.8 8 9.4 9.4 8 13.8 6.6 9.4 2.2 8 6.6 6.6z" }],
    reactiveRipple: [{ tag: "circle", cx: 8, cy: 8, r: 2 }, { tag: "circle", cx: 8, cy: 8, r: 5.5 }],
    breathing: [{ tag: "path", d: "M2 10.5Q5 4.5 8 10.5T14 10.5" }],
    aurora: [{ tag: "path", d: "M2 11c2-5 4 0 6-4s4 2 6-3M2 13c2-3 4 1 6-2s4 1 6-1" }],
    heatmap: [{ tag: "path", d: "M8 2.5a3 3 0 0 1 2 5.2V11a2 2 0 1 1-4 0V7.7a3 3 0 0 1 2-5.2z" }],
    scanner: [{ tag: "path", d: "M2.5 5v6M13.5 5v6M5.5 8h5" }],
  };

  var DEFAULT_PARAMS = {
    waveDirection: "left_to_right",
    waveWidth: 1.0,
    starlightBgMode: "static",
    starlightBgColor: [10, 14, 28],
    starlightStarMode: "static",
    starlightStarColor: [0, 180, 230],
    starlightCount: 12,
    starlightFadeMs: 1200,
    rippleColorMode: "rainbow",
    rippleColor: [0, 180, 230],
    rippleBgColor: [0, 0, 0],
    rippleFadeMs: 900,
    rippleSpeed: 14.0,
    breathingColorMode: "dual",
    breathingColorA: [0, 180, 230],
    breathingColorB: [37, 99, 235],
    breathingSpeed: 0.6,
    breathingBarSync: "sync",
    auroraPalette: "borealis",
    auroraColorA: [0, 230, 160],
    auroraColorB: [0, 180, 230],
    auroraColorC: [120, 80, 240],
    auroraSpeed: 1.0,
    auroraScale: 1.2,
    heatmapPalette: "thermal",
    heatmapColdColor: [12, 24, 60],
    heatmapHotColor: [255, 70, 30],
    heatmapDecaySecs: 4.0,
    heatmapSpread: 0.35,
    scannerMode: "bounce",
    scannerColor: [0, 180, 230],
    scannerBgColor: [0, 0, 0],
    scannerSpeed: 1.4,
    scannerWidth: 0.16,
  };

  var WASD_NAMES = { w: 1, a: 1, s: 1, d: 1 };
  var ARROW_NAMES = { up: 1, down: 1, left: 1, right: 1, "arrow up": 1, "arrow down": 1, "arrow left": 1, "arrow right": 1 };

  function t(key, params) { return window.G316X_I18N ? window.G316X_I18N.t(key, params) : key; }
  function sendIpc(cmd) { if (G.sendIpc) G.sendIpc(cmd); }
  function syncSliderFill(s) { if (G.syncSliderFill) G.syncSliderFill(s); }
  function rgbToHex(r, g, b) { return G.rgbToHex ? G.rgbToHex(r, g, b) : "#00B4E6"; }
  function hexToRgb(h) { return G.hexToRgb ? G.hexToRgb(h) : null; }
  function normArr(c, fb) { return G.normalizeRgbArray ? G.normalizeRgbArray(c, fb) : (fb || [0, 0, 0]); }
  function unpackRgb(p) { return G.unpackRgb ? G.unpackRgb(p) : [(p >>> 16) & 255, (p >>> 8) & 255, p & 255]; }
  function packRgb(r, g, b) { return G.packRgb ? G.packRgb(r, g, b) : (((r & 255) << 16) | ((g & 255) << 8) | (b & 255)) >>> 0; }
  function makeIcon(paths, size) { return G.createSvgIcon ? G.createSvgIcon(paths, size || 14, 1.75) : document.createTextNode(""); }
  function clampNum(v, min, max, fb) { var n = Number(v); return Number.isFinite(n) ? Math.max(min, Math.min(max, n)) : fb; }

  function el(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined && text !== null) node.textContent = text;
    return node;
  }

  function cloneParams(src) {
    var s = src && typeof src === "object" ? src : {};
    return {
      waveDirection: s.waveDirection || s.direction || DEFAULT_PARAMS.waveDirection,
      waveWidth: clampNum(s.waveWidth, 0.25, 4.0, DEFAULT_PARAMS.waveWidth),
      starlightBgMode: s.starlightBgMode || DEFAULT_PARAMS.starlightBgMode,
      starlightBgColor: normArr(s.starlightBgColor, DEFAULT_PARAMS.starlightBgColor),
      starlightStarMode: s.starlightStarMode || DEFAULT_PARAMS.starlightStarMode,
      starlightStarColor: normArr(s.starlightStarColor, DEFAULT_PARAMS.starlightStarColor),
      starlightCount: Math.round(clampNum(s.starlightCount, 1, 60, DEFAULT_PARAMS.starlightCount)),
      starlightFadeMs: Math.round(clampNum(s.starlightFadeMs, 200, 5000, DEFAULT_PARAMS.starlightFadeMs)),
      rippleColorMode: s.rippleColorMode || DEFAULT_PARAMS.rippleColorMode,
      rippleColor: normArr(s.rippleColor, DEFAULT_PARAMS.rippleColor),
      rippleBgColor: normArr(s.rippleBgColor, DEFAULT_PARAMS.rippleBgColor),
      rippleFadeMs: Math.round(clampNum(s.rippleFadeMs, 200, 4000, DEFAULT_PARAMS.rippleFadeMs)),
      rippleSpeed: clampNum(s.rippleSpeed, 3.0, 40.0, DEFAULT_PARAMS.rippleSpeed),
      breathingColorMode: s.breathingColorMode || DEFAULT_PARAMS.breathingColorMode,
      breathingColorA: normArr(s.breathingColorA, DEFAULT_PARAMS.breathingColorA),
      breathingColorB: normArr(s.breathingColorB, DEFAULT_PARAMS.breathingColorB),
      breathingSpeed: clampNum(s.breathingSpeed, 0.15, 3.0, DEFAULT_PARAMS.breathingSpeed),
      breathingBarSync: s.breathingBarSync || DEFAULT_PARAMS.breathingBarSync,
      auroraPalette: s.auroraPalette || DEFAULT_PARAMS.auroraPalette,
      auroraColorA: normArr(s.auroraColorA, DEFAULT_PARAMS.auroraColorA),
      auroraColorB: normArr(s.auroraColorB, DEFAULT_PARAMS.auroraColorB),
      auroraColorC: normArr(s.auroraColorC, DEFAULT_PARAMS.auroraColorC),
      auroraSpeed: clampNum(s.auroraSpeed, 0.1, 4.0, DEFAULT_PARAMS.auroraSpeed),
      auroraScale: clampNum(s.auroraScale, 0.5, 3.0, DEFAULT_PARAMS.auroraScale),
      heatmapPalette: s.heatmapPalette || DEFAULT_PARAMS.heatmapPalette,
      heatmapColdColor: normArr(s.heatmapColdColor, DEFAULT_PARAMS.heatmapColdColor),
      heatmapHotColor: normArr(s.heatmapHotColor, DEFAULT_PARAMS.heatmapHotColor),
      heatmapDecaySecs: clampNum(s.heatmapDecaySecs, 0.5, 15.0, DEFAULT_PARAMS.heatmapDecaySecs),
      heatmapSpread: clampNum(s.heatmapSpread, 0.0, 1.0, DEFAULT_PARAMS.heatmapSpread),
      scannerMode: s.scannerMode || DEFAULT_PARAMS.scannerMode,
      scannerColor: normArr(s.scannerColor, DEFAULT_PARAMS.scannerColor),
      scannerBgColor: normArr(s.scannerBgColor, DEFAULT_PARAMS.scannerBgColor),
      scannerSpeed: clampNum(s.scannerSpeed, 0.2, 4.0, DEFAULT_PARAMS.scannerSpeed),
      scannerWidth: clampNum(s.scannerWidth, 0.05, 0.5, DEFAULT_PARAMS.scannerWidth),
    };
  }

  function targetKey(kind, index) { return kind + ":" + index; }
  function parseTargetKey(k) {
    var i = k.indexOf(":");
    return { kind: k.slice(0, i), index: Number(k.slice(i + 1)) };
  }

  // Dirty-checking frame buffers
  var prevKeyColors = new Uint32Array(97);
  var prevBarColors = new Uint32Array(30);
  prevKeyColors.fill(0xffffffff);
  prevBarColors.fill(0xffffffff);

  var ui = {
    built: false,
    layoutSig: "",
    root: null,
    layout: null,
    lastState: null,
    i18nBound: false,
    escBound: false,
    zoneCount: 30,

    selected: new Set(),
    focusedNodeKey: null,

    activeMode: "static",
    currentRgb: [0, 180, 230],
    currentSpeed: 60,
    params: cloneParams(DEFAULT_PARAMS),

    isDraggingColor: false,
    isDraggingSpeed: false,
    isDraggingParams: false,
    lastLocalColorAt: 0,
    lastLocalSpeedAt: 0,
    lastLocalParamsAt: 0,

    keyEls: new Map(),
    barEls: new Map(),
    gridNodes: [], // Ordered flat list for roving tabindex & arrow nav

    marquee: {
      active: false,
      dragging: false,
      startX: 0,
      startY: 0,
      additive: false,
      baseSelection: new Set(),
      cachedRects: [],
      suppressNextClick: false,
    },

    els: {},
    syncers: {},
  };

  // Throttled IPC senders
  var pendingColorTimer = null;
  var pendingColorPayload = null;
  function sendStaticToSelection(r, g, b, immediate) {
    var targets = getSelectedTargets();
    if (targets.length === 0) { flashHint(); return; }
    var payload = { type: "setModes", targets: targets, mode: { type: "static", r: r, g: g, b: b } };
    if (immediate) {
      if (pendingColorTimer) { clearTimeout(pendingColorTimer); pendingColorTimer = null; }
      pendingColorPayload = null;
      sendIpc(payload);
    } else {
      pendingColorPayload = payload;
      if (!pendingColorTimer) {
        pendingColorTimer = setTimeout(function () {
          pendingColorTimer = null;
          if (pendingColorPayload) {
            var p = pendingColorPayload;
            pendingColorPayload = null;
            sendIpc(p);
          }
        }, 30);
      }
    }
  }

  var pendingSpeedTimer = null;
  var pendingSpeedVal = null;
  function sendRainbowSpeed(speed, immediate) {
    var clamped = Math.max(5, Math.min(360, Number(speed) || 60));
    ui.lastLocalSpeedAt = Date.now();
    if (immediate) {
      if (pendingSpeedTimer) { clearTimeout(pendingSpeedTimer); pendingSpeedTimer = null; }
      pendingSpeedVal = null;
      sendIpc({ type: "setRainbowSpeed", speed: clamped });
    } else {
      pendingSpeedVal = clamped;
      if (!pendingSpeedTimer) {
        pendingSpeedTimer = setTimeout(function () {
          pendingSpeedTimer = null;
          if (pendingSpeedVal !== null) {
            var s = pendingSpeedVal;
            pendingSpeedVal = null;
            sendIpc({ type: "setRainbowSpeed", speed: s });
          }
        }, 35);
      }
    }
  }

  var pendingParamsTimer = null;
  var pendingParamsPatch = null;
  function sendParams(patch, immediate) {
    ui.lastLocalParamsAt = Date.now();
    Object.keys(patch).forEach(function (k) { ui.params[k] = patch[k]; });
    if (immediate) {
      if (pendingParamsTimer) { clearTimeout(pendingParamsTimer); pendingParamsTimer = null; }
      var merged = Object.assign({}, pendingParamsPatch || {}, patch);
      pendingParamsPatch = null;
      sendIpc({ type: "setEffectParams", params: merged });
    } else {
      pendingParamsPatch = Object.assign({}, pendingParamsPatch || {}, patch);
      if (!pendingParamsTimer) {
        pendingParamsTimer = setTimeout(function () {
          pendingParamsTimer = null;
          if (pendingParamsPatch) {
            var p = pendingParamsPatch;
            pendingParamsPatch = null;
            sendIpc({ type: "setEffectParams", params: p });
          }
        }, 35);
      }
    }
  }

  function getSelectedTargets() {
    var list = [];
    ui.selected.forEach(function (k) { list.push(parseTargetKey(k)); });
    return list;
  }

  function makeModeDto(modeType) {
    if (modeType === "static") {
      return { type: "static", r: ui.currentRgb[0], g: ui.currentRgb[1], b: ui.currentRgb[2] };
    }
    return { type: modeType };
  }

  function applyActiveToSelection() {
    var targets = getSelectedTargets();
    if (targets.length === 0) { flashHint(); return; }
    ui.lastLocalColorAt = Date.now();
    sendIpc({ type: "setModes", targets: targets, mode: makeModeDto(ui.activeMode) });
  }

  function applyActiveToAll() {
    ui.lastLocalColorAt = Date.now();
    sendIpc({ type: "setAllMode", mode: makeModeDto(ui.activeMode) });
  }

  var hintTimer = null;
  function flashHint() {
    var h = ui.els.inspectorHint;
    if (!h) return;
    h.classList.add("is-flash");
    clearTimeout(hintTimer);
    hintTimer = setTimeout(function () { h.classList.remove("is-flash"); }, 700);
  }

  function updateSelectionUI() {
    ui.keyEls.forEach(function (entry, idx) {
      entry.root.classList.toggle("selected", ui.selected.has(targetKey("key", idx)));
    });
    ui.barEls.forEach(function (entry, idx) {
      entry.root.classList.toggle("selected", ui.selected.has(targetKey("lightBar", idx)));
    });

    var n = ui.selected.size;
    if (ui.els.selCount) {
      ui.els.selCount.textContent = n === 0
        ? t("lights.sel.none")
        : n === 1
          ? t("lights.sel.one")
          : t("lights.sel.many", { count: n });
      ui.els.selCount.classList.toggle("has-selection", n > 0);
    }

    if (ui.els.inspectorHint) {
      if (n === 0) {
        ui.els.inspectorHint.textContent = t("lights.inspector.empty");
        ui.els.inspectorHint.classList.add("is-empty");
      } else {
        var kc = 0, bc = 0;
        ui.selected.forEach(function (k) { if (k.startsWith("key:")) kc++; else bc++; });
        var parts = [];
        if (kc > 0) parts.push(kc === 1 ? t("lights.inspector.keyOne") : t("lights.inspector.keyMany", { count: kc }));
        if (bc > 0) parts.push(bc === 1 ? t("lights.inspector.zoneOne") : t("lights.inspector.zoneMany", { count: bc }));
        ui.els.inspectorHint.textContent = t("lights.inspector.editing", { targets: parts.join(" + ") });
        ui.els.inspectorHint.classList.remove("is-empty");
      }
    }

    if (ui.els.btnApplySel) ui.els.btnApplySel.disabled = n === 0;
  }

  function setActiveMode(modeType) {
    var next = EFFECT_MODES.indexOf(modeType) >= 0 ? modeType : "static";
    ui.activeMode = next;
    EFFECT_MODES.forEach(function (m) {
      var btn = ui.els.modeBtns[m];
      if (btn) {
        var active = m === next;
        btn.classList.toggle("active", active);
        btn.setAttribute("aria-pressed", String(active));
      }
      var panel = ui.els.panels[m];
      if (panel) panel.classList.toggle("is-hidden", m !== next);
    });
  }

  function syncInspectorFromSelection() {
    var state = ui.lastState;
    if (!state || ui.selected.size === 0) return;
    if (ui.isDraggingColor || Date.now() - ui.lastLocalColorAt < 400) return;

    var counts = {};
    var firstStatic = null;
    ui.selected.forEach(function (k) {
      var tk = parseTargetKey(k);
      var arr = tk.kind === "key" ? state.keyModes : state.barModes;
      var m = Array.isArray(arr) ? arr[tk.index] : null;
      if (!m || !m.type) return;
      counts[m.type] = (counts[m.type] || 0) + 1;
      if (m.type === "static" && !firstStatic) firstStatic = [m.r || 0, m.g || 0, m.b || 0];
    });

    var dominant = null;
    var best = 0;
    Object.keys(counts).forEach(function (tKey) {
      if (counts[tKey] > best) { best = counts[tKey]; dominant = tKey; }
    });
    if (dominant) setActiveMode(dominant);
    if (dominant === "static" && firstStatic) {
      setStaticRgbLocal(firstStatic[0], firstStatic[1], firstStatic[2], false, false);
    }
  }

  function setStaticRgbLocal(r, g, b, skipHex, skipPicker) {
    var rgb = normArr([r, g, b], [0, 0, 0]);
    ui.currentRgb = rgb;
    var hex = rgbToHex(rgb[0], rgb[1], rgb[2]);
    if (!skipPicker && ui.els.hsvPicker) ui.els.hsvPicker.setFromRgb(rgb, true);
    if (!skipHex && ui.els.hexInput && document.activeElement !== ui.els.hexInput) {
      ui.els.hexInput.value = hex;
      ui.els.hexInput.classList.remove("is-invalid");
    }
    if (ui.els.rgbInputs) {
      ui.els.rgbInputs.r.value = String(rgb[0]);
      ui.els.rgbInputs.g.value = String(rgb[1]);
      ui.els.rgbInputs.b.value = String(rgb[2]);
    }
    if (ui.els.swatchBtns) {
      ui.els.swatchBtns.forEach(function (btn) {
        btn.classList.toggle("active", btn.dataset.hex === hex);
      });
    }
  }

  // Dirty-checked color painter for physical matte PBT keycaps + diffuser lightbar
  function paintKeyColor(entry, packed) {
    var rgb = unpackRgb(packed);
    var r = rgb[0], g = rgb[1], b = rgb[2];
    var peak = Math.max(r, g, b);
    if (peak <= 8) {
      entry.root.classList.remove("is-lit");
      entry.root.style.removeProperty("--led-rgb");
    } else {
      entry.root.classList.add("is-lit");
      entry.root.style.setProperty("--led-rgb", r + ", " + g + ", " + b);
    }
  }

  function paintBarColor(entry, packed) {
    var rgb = unpackRgb(packed);
    var r = rgb[0], g = rgb[1], b = rgb[2];
    var peak = Math.max(r, g, b);
    if (peak <= 8) {
      entry.root.classList.remove("is-lit");
      entry.seg.style.backgroundColor = "";
    } else {
      entry.root.classList.add("is-lit");
      entry.seg.style.backgroundColor = "rgb(" + r + "," + g + "," + b + ")";
    }
  }

  // Selection presets
  function selectPreset(kind) {
    ui.selected.clear();
    if (kind === "keys") {
      ui.keyEls.forEach(function (_, idx) { ui.selected.add(targetKey("key", idx)); });
    } else if (kind === "bar") {
      ui.barEls.forEach(function (_, idx) { ui.selected.add(targetKey("lightBar", idx)); });
    } else if (kind === "all") {
      ui.keyEls.forEach(function (_, idx) { ui.selected.add(targetKey("key", idx)); });
      ui.barEls.forEach(function (_, idx) { ui.selected.add(targetKey("lightBar", idx)); });
    } else if (kind === "wasd") {
      ui.keyEls.forEach(function (entry, idx) {
        var lbl = String((entry.meta && entry.meta.shortLabel) || "").trim().toLowerCase();
        if (WASD_NAMES[lbl]) ui.selected.add(targetKey("key", idx));
      });
    } else if (kind === "arrows") {
      ui.keyEls.forEach(function (entry, idx) {
        var nm = String((entry.meta && entry.meta.name) || "").trim().toLowerCase();
        var lbl = String((entry.meta && entry.meta.shortLabel) || "").trim().toLowerCase();
        if (ARROW_NAMES[nm] || lbl === "↑" || lbl === "↓" || lbl === "←" || lbl === "→") {
          ui.selected.add(targetKey("key", idx));
        }
      });
    } else if (kind === "frow") {
      ui.keyEls.forEach(function (entry, idx) {
        var r = entry.meta && entry.meta.uiRect;
        var lbl = String((entry.meta && entry.meta.shortLabel) || "").trim().toUpperCase();
        if ((Array.isArray(r) && r[1] < 0.5) || /^F([1-9]|1[0-2])$/.test(lbl)) {
          ui.selected.add(targetKey("key", idx));
        }
      });
    } else if (kind === "numpad") {
      var gridW = (ui.layout && Number(ui.layout.gridWidth)) || 21.25;
      ui.keyEls.forEach(function (entry, idx) {
        var r = entry.meta && entry.meta.uiRect;
        var nm = String((entry.meta && entry.meta.name) || "").toLowerCase();
        if ((Array.isArray(r) && r[0] >= gridW * 0.78) || nm.indexOf("num ") === 0) {
          ui.selected.add(targetKey("key", idx));
        }
      });
    }
    updateSelectionUI();
    syncInspectorFromSelection();
  }

  // Roving tabindex focus manager
  function setFocusedNode(node) {
    if (!node) return;
    ui.gridNodes.forEach(function (n) { n.el.setAttribute("tabindex", n.el === node ? "0" : "-1"); });
    ui.focusedNodeKey = node.dataset.kind + ":" + node.dataset.index;
  }

  function moveGridFocus(currentEl, dir) {
    var rect = currentEl.getBoundingClientRect();
    var cx = rect.left + rect.width / 2;
    var cy = rect.top + rect.height / 2;
    var idx = ui.gridNodes.findIndex(function (n) { return n.el === currentEl; });
    if (idx < 0) return;

    if (dir === "home") { setFocusedNode(ui.gridNodes[0].el); ui.gridNodes[0].el.focus(); return; }
    if (dir === "end") {
      var last = ui.gridNodes[ui.gridNodes.length - 1].el;
      setFocusedNode(last); last.focus(); return;
    }

    var best = null;
    var bestScore = Infinity;
    for (var i = 0; i < ui.gridNodes.length; i++) {
      var cand = ui.gridNodes[i].el;
      if (cand === currentEl) continue;
      var cr = cand.getBoundingClientRect();
      var dx = (cr.left + cr.width / 2) - cx;
      var dy = (cr.top + cr.height / 2) - cy;
      var ok = false;
      var primary = 0, secondary = 0;
      if (dir === "right" && dx > 4 && Math.abs(dy) < rect.height * 0.9) { ok = true; primary = dx; secondary = Math.abs(dy); }
      else if (dir === "left" && dx < -4 && Math.abs(dy) < rect.height * 0.9) { ok = true; primary = -dx; secondary = Math.abs(dy); }
      else if (dir === "down" && dy > 4) { ok = true; primary = dy; secondary = Math.abs(dx) * 1.6; }
      else if (dir === "up" && dy < -4) { ok = true; primary = -dy; secondary = Math.abs(dx) * 1.6; }
      if (!ok) continue;
      var score = primary + secondary;
      if (score < bestScore) { bestScore = score; best = cand; }
    }
    if (!best) {
      if (dir === "right" && idx + 1 < ui.gridNodes.length) best = ui.gridNodes[idx + 1].el;
      else if (dir === "left" && idx - 1 >= 0) best = ui.gridNodes[idx - 1].el;
    }
    if (best) { setFocusedNode(best); best.focus(); }
  }

  function handleTargetClick(ev, kind, index) {
    if (ui.marquee.suppressNextClick) { ui.marquee.suppressNextClick = false; return; }
    var key = targetKey(kind, index);
    if (ev && (ev.ctrlKey || ev.metaKey || ev.shiftKey)) {
      if (ui.selected.has(key)) ui.selected.delete(key);
      else ui.selected.add(key);
    } else {
      ui.selected.clear();
      ui.selected.add(key);
    }
    updateSelectionUI();
    syncInspectorFromSelection();
  }

  // Marquee selection with cached bounding rects (ZERO layout thrashing during mousemove)
  function rectsIntersect(a, b) {
    return a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
  }

  function onMarqueeMove(ev) {
    if (!ui.marquee.active) return;
    if (!ui.marquee.dragging) {
      if (Math.hypot(ev.clientX - ui.marquee.startX, ev.clientY - ui.marquee.startY) < 5) return;
      ui.marquee.dragging = true;
    }
    ev.preventDefault();
    var shellRect = ui.marquee.shellRect;
    var box = ui.els.marqueeBox;
    var left = Math.max(shellRect.left, Math.min(ui.marquee.startX, ev.clientX));
    var top = Math.max(shellRect.top, Math.min(ui.marquee.startY, ev.clientY));
    var right = Math.min(shellRect.right, Math.max(ui.marquee.startX, ev.clientX));
    var bottom = Math.min(shellRect.bottom, Math.max(ui.marquee.startY, ev.clientY));

    box.style.display = "block";
    box.style.left = (left - shellRect.left) + "px";
    box.style.top = (top - shellRect.top) + "px";
    box.style.width = Math.max(0, right - left) + "px";
    box.style.height = Math.max(0, bottom - top) + "px";

    var selRect = { left: left, top: top, right: right, bottom: bottom };
    var next = ui.marquee.additive ? new Set(ui.marquee.baseSelection) : new Set();
    var cached = ui.marquee.cachedRects;
    for (var i = 0; i < cached.length; i++) {
      if (rectsIntersect(selRect, cached[i].rect)) next.add(cached[i].key);
    }
    ui.selected = next;
    updateSelectionUI();
  }

  function onMarqueeUp() {
    if (!ui.marquee.active) return;
    var wasDragging = ui.marquee.dragging;
    ui.marquee.active = false;
    ui.marquee.dragging = false;
    ui.marquee.cachedRects = [];
    document.removeEventListener("mousemove", onMarqueeMove);
    document.removeEventListener("mouseup", onMarqueeUp);
    window.removeEventListener("blur", onMarqueeUp);
    if (ui.els.marqueeBox) ui.els.marqueeBox.style.display = "none";
    if (wasDragging) {
      ui.marquee.suppressNextClick = true;
      setTimeout(function () { ui.marquee.suppressNextClick = false; }, 0);
      syncInspectorFromSelection();
    }
  }

  // Inspector control builders
  function buildSliderRow(opts) {
    var field = el("div", "param-field");
    var head = el("div", "param-head");
    var lbl = el("label", "param-label", t(opts.labelKey));
    var id = "param-" + opts.id;
    lbl.htmlFor = id;
    var badge = el("span", "param-val tabular-nums", opts.format(opts.value));
    head.appendChild(lbl);
    head.appendChild(badge);

    var slider = document.createElement("input");
    slider.type = "range";
    slider.id = id;
    slider.className = "range-slider";
    slider.min = String(opts.min);
    slider.max = String(opts.max);
    slider.step = String(opts.step);
    slider.value = String(opts.value);
    syncSliderFill(slider);

    slider.addEventListener("pointerdown", function () { ui.isDraggingParams = true; });
    slider.addEventListener("pointerup", function () { ui.isDraggingParams = false; });
    slider.addEventListener("pointercancel", function () { ui.isDraggingParams = false; });
    slider.addEventListener("input", function () {
      var val = opts.parse ? opts.parse(Number(slider.value)) : Number(slider.value);
      badge.textContent = opts.format(val);
      syncSliderFill(slider);
      opts.onChange(val, false);
    });
    slider.addEventListener("change", function () {
      ui.isDraggingParams = false;
      var val = opts.parse ? opts.parse(Number(slider.value)) : Number(slider.value);
      badge.textContent = opts.format(val);
      syncSliderFill(slider);
      opts.onChange(val, true);
    });

    field.appendChild(head);
    field.appendChild(slider);

    return {
      root: field,
      label: lbl,
      labelKey: opts.labelKey,
      setValue: function (v) {
        var str = String(opts.parse ? opts.parse(v) : v);
        if (slider.value !== str) {
          slider.value = str;
          syncSliderFill(slider);
        }
        badge.textContent = opts.format(v);
      },
    };
  }

  function buildSegmented(labelKey, options, currentVal, onChange) {
    var field = el("div", "param-field");
    var lbl = el("span", "param-label", t(labelKey));
    var seg = el("div", "segmented-control segmented-compact");
    seg.setAttribute("role", "group");
    var btns = {};
    options.forEach(function (opt) {
      var btn = el("button", "seg-btn", t(opt.labelKey));
      btn.type = "button";
      btn.dataset.value = opt.value;
      btn.dataset.i18nKey = opt.labelKey;
      var isAct = opt.value === currentVal;
      btn.classList.toggle("active", isAct);
      btn.setAttribute("aria-pressed", String(isAct));
      btn.addEventListener("click", function () {
        setValue(opt.value);
        onChange(opt.value);
      });
      btns[opt.value] = btn;
      seg.appendChild(btn);
    });

    function setValue(val) {
      Object.keys(btns).forEach(function (k) {
        var act = k === val;
        btns[k].classList.toggle("active", act);
        btns[k].setAttribute("aria-pressed", String(act));
      });
    }

    field.appendChild(lbl);
    field.appendChild(seg);
    return { root: field, label: lbl, labelKey: labelKey, btns: btns, setValue: setValue };
  }

  function buildColorSwatchRow(labelKey, paramKey, initialRgb) {
    var row = el("div", "param-color-row");
    var lbl = el("span", "param-label", t(labelKey));
    var btn = el("button", "color-swatch-btn");
    btn.type = "button";
    var chip = el("span", "swatch-chip-dot");
    var hexSpan = el("span", "mono swatch-chip-hex");
    btn.appendChild(chip);
    btn.appendChild(hexSpan);

    var cur = normArr(initialRgb, [0, 180, 230]);
    function setColor(arr) {
      cur = normArr(arr, cur);
      var hex = rgbToHex(cur[0], cur[1], cur[2]);
      chip.style.backgroundColor = hex;
      hexSpan.textContent = hex;
    }
    setColor(cur);

    btn.addEventListener("click", function () {
      if (!G.openColorPopover) return;
      G.openColorPopover(btn, cur, function (rgbArr, immediate) {
        setColor(rgbArr);
        var patch = {};
        patch[paramKey] = rgbArr;
        sendParams(patch, immediate);
      });
    });

    row.appendChild(lbl);
    row.appendChild(btn);
    return { root: row, label: lbl, labelKey: labelKey, setColor: setColor };
  }

  function buildToolbar() {
    var bar = el("div", "lights-toolbar");
    var left = el("div", "lights-toolbar-group");

    var presets = [
      { id: "keys", key: "lights.btn.allKeys" },
      { id: "bar", key: "lights.btn.lightBar" },
      { id: "wasd", key: "lights.btn.wasd" },
      { id: "arrows", key: "lights.btn.arrows" },
      { id: "frow", key: "lights.btn.frow" },
      { id: "numpad", key: "lights.btn.numpad" },
      { id: "all", key: "lights.btn.all" },
      { id: "clear", key: "lights.btn.clear" },
    ];
    ui.els.toolbarBtns = [];
    presets.forEach(function (p) {
      var btn = el("button", p.id === "clear" ? "btn btn-ghost btn-xs" : "btn btn-secondary btn-xs", t(p.key));
      btn.type = "button";
      btn.dataset.i18nKey = p.key;
      btn.addEventListener("click", function () { selectPreset(p.id); });
      ui.els.toolbarBtns.push(btn);
      left.appendChild(btn);
    });

    var countBadge = el("span", "selection-badge tabular-nums", t("lights.sel.none"));
    ui.els.selCount = countBadge;

    bar.appendChild(left);
    bar.appendChild(countBadge);
    return bar;
  }

  function buildHardwareDeck(layout) {
    var shell = el("div", "kb-deck");
    ui.els.kbShell = shell;
    ui.gridNodes = [];
    ui.keyEls.clear();
    ui.barEls.clear();

    // 1. TOP-ALIGNED 30-Zone Diffuser Lightbar (matches physical G316 X 98)
    var barWrap = el("div", "lightbar-wrap");
    var barHead = el("div", "lightbar-header");
    var barZones = Array.isArray(layout.lightBar) ? layout.lightBar : [];
    ui.zoneCount = barZones.length || 30;
    var barLabel = el("span", "lightbar-label", t("lights.bar.header", { count: ui.zoneCount }));
    ui.els.barLabel = barLabel;
    var barBadge = el("span", "hw-warn-badge", t("lights.bar.hidRequired"));
    barBadge.style.display = "none";
    ui.els.barBadge = barBadge;
    barHead.appendChild(barLabel);
    barHead.appendChild(barBadge);
    barWrap.appendChild(barHead);

    var barRow = el("div", "lightbar-row");
    barRow.style.gridTemplateColumns = "repeat(" + ui.zoneCount + ", minmax(0, 1fr))";
    var orderedZones = barZones.slice().sort(function (a, b) { return (a.zoneIndex || 0) - (b.zoneIndex || 0); });
    orderedZones.forEach(function (z) {
      var idx = z.zoneIndex;
      var btn = el("button", "lightbar-zone");
      btn.type = "button";
      btn.dataset.kind = "lightBar";
      btn.dataset.index = String(idx);
      btn.setAttribute("tabindex", ui.gridNodes.length === 0 ? "0" : "-1");
      btn.setAttribute("aria-label", z.name || t("lights.bar.zoneFallback", { index: idx + 1 }));
      var seg = el("span", "lightbar-seg");
      btn.appendChild(seg);
      btn.addEventListener("click", function (ev) {
        ev.stopPropagation();
        setFocusedNode(btn);
        handleTargetClick(ev, "lightBar", idx);
      });
      btn.addEventListener("keydown", function (ev) { handleGridKeydown(ev, btn); });
      barRow.appendChild(btn);
      ui.barEls.set(idx, { root: btn, seg: seg, meta: z });
      ui.gridNodes.push({ el: btn, kind: "lightBar", index: idx });
    });
    barWrap.appendChild(barRow);
    shell.appendChild(barWrap);

    // 2. 97-Key Matte PBT Keycap Matrix
    var gridW = Number(layout.gridWidth) > 0 ? Number(layout.gridWidth) : 21.25;
    var gridH = Number(layout.gridHeight) > 0 ? Number(layout.gridHeight) : 6.25;
    var canvas = el("div", "kb-canvas");
    canvas.style.aspectRatio = gridW + " / " + gridH;
    var keys = Array.isArray(layout.keys) ? layout.keys : [];
    keys.forEach(function (k) {
      var r = Array.isArray(k.uiRect) ? k.uiRect : [0, 0, 1, 1];
      var btn = el("button", "kb-key");
      btn.type = "button";
      btn.dataset.kind = "key";
      btn.dataset.index = String(k.index);
      btn.setAttribute("tabindex", ui.gridNodes.length === 0 ? "0" : "-1");
      btn.setAttribute("aria-label", k.name || k.shortLabel || t("lights.tooltip.keyFallback", { index: k.index }));
      btn.style.left = ((r[0] / gridW) * 100).toFixed(3) + "%";
      btn.style.top = ((r[1] / gridH) * 100).toFixed(3) + "%";
      btn.style.width = ((r[2] / gridW) * 100).toFixed(3) + "%";
      btn.style.height = ((r[3] / gridH) * 100).toFixed(3) + "%";

      var cap = el("span", "kb-key-cap");
      var lbl = el("span", "kb-key-label", k.shortLabel || "");
      cap.appendChild(lbl);
      btn.appendChild(cap);

      btn.addEventListener("click", function (ev) {
        ev.stopPropagation();
        setFocusedNode(btn);
        handleTargetClick(ev, "key", k.index);
      });
      btn.addEventListener("keydown", function (ev) { handleGridKeydown(ev, btn); });
      canvas.appendChild(btn);
      ui.keyEls.set(k.index, { root: btn, cap: cap, meta: k });
      ui.gridNodes.push({ el: btn, kind: "key", index: k.index });
    });
    shell.appendChild(canvas);

    var marqueeBox = el("div", "marquee-box");
    marqueeBox.style.display = "none";
    ui.els.marqueeBox = marqueeBox;
    shell.appendChild(marqueeBox);

    // Cache ALL 127 bounding rects once on mousedown
    shell.addEventListener("mousedown", function (ev) {
      if (ev.button !== 0) return;
      ui.marquee.active = true;
      ui.marquee.dragging = false;
      ui.marquee.startX = ev.clientX;
      ui.marquee.startY = ev.clientY;
      ui.marquee.additive = Boolean(ev.ctrlKey || ev.metaKey || ev.shiftKey);
      ui.marquee.baseSelection = new Set(ui.selected);
      ui.marquee.shellRect = shell.getBoundingClientRect();
      var cached = [];
      ui.keyEls.forEach(function (entry, idx) {
        cached.push({ key: targetKey("key", idx), rect: entry.root.getBoundingClientRect() });
      });
      ui.barEls.forEach(function (entry, idx) {
        cached.push({ key: targetKey("lightBar", idx), rect: entry.root.getBoundingClientRect() });
      });
      ui.marquee.cachedRects = cached;
      document.addEventListener("mousemove", onMarqueeMove);
      document.addEventListener("mouseup", onMarqueeUp);
      window.addEventListener("blur", onMarqueeUp);
    });

    shell.addEventListener("click", function (ev) {
      if (ui.marquee.suppressNextClick) { ui.marquee.suppressNextClick = false; return; }
      if (ev.target === shell || ev.target === canvas || ev.target === barWrap || ev.target === barRow) {
        if (!ev.ctrlKey && !ev.metaKey && !ev.shiftKey) {
          ui.selected.clear();
          updateSelectionUI();
        }
      }
    });

    return shell;
  }

  function handleGridKeydown(ev, btn) {
    if (ev.key === "ArrowRight") { ev.preventDefault(); moveGridFocus(btn, "right"); }
    else if (ev.key === "ArrowLeft") { ev.preventDefault(); moveGridFocus(btn, "left"); }
    else if (ev.key === "ArrowDown") { ev.preventDefault(); moveGridFocus(btn, "down"); }
    else if (ev.key === "ArrowUp") { ev.preventDefault(); moveGridFocus(btn, "up"); }
    else if (ev.key === "Home") { ev.preventDefault(); moveGridFocus(btn, "home"); }
    else if (ev.key === "End") { ev.preventDefault(); moveGridFocus(btn, "end"); }
  }

  function buildInspector() {
    var rail = el("aside", "inspector-rail");
    var head = el("div", "inspector-head");
    var hint = el("div", "inspector-hint is-empty", t("lights.inspector.empty"));
    ui.els.inspectorHint = hint;
    head.appendChild(hint);
    rail.appendChild(head);

    // 3x3 Effect Selector Grid
    var grid = el("div", "effect-grid-3x3");
    grid.setAttribute("role", "group");
    grid.setAttribute("aria-label", t("lights.inspector.effectsAria"));
    ui.els.effectGrid = grid;
    ui.els.modeBtns = {};
    ui.els.modeLabels = {};
    ui.els.panels = {};

    EFFECT_MODES.forEach(function (mType) {
      var btn = el("button", "effect-tile");
      btn.type = "button";
      btn.dataset.mode = mType;
      btn.setAttribute("aria-pressed", String(mType === ui.activeMode));
      btn.appendChild(makeIcon(EFFECT_ICONS[mType] || EFFECT_ICONS.static, 14));
      var lbl = el("span", "effect-tile-label", t("lights.mode." + mType));
      btn.appendChild(lbl);
      btn.addEventListener("click", function () {
        setActiveMode(mType);
      });
      ui.els.modeBtns[mType] = btn;
      ui.els.modeLabels[mType] = lbl;
      grid.appendChild(btn);
    });
    rail.appendChild(grid);

    // Scrollable Parameters Body
    var body = el("div", "inspector-body");
    var p = ui.params;

    // 1. STATIC (Inline Canvas HSV + HEX + RGB + Swatches)
    var pStatic = el("div", "effect-panel");
    var hsv = G.createHsvPicker
      ? G.createHsvPicker(ui.currentRgb, function (rgb, immediate) {
          ui.isDraggingColor = !immediate;
          ui.lastLocalColorAt = Date.now();
          setStaticRgbLocal(rgb.r, rgb.g, rgb.b, false, true);
          sendStaticToSelection(rgb.r, rgb.g, rgb.b, immediate);
        })
      : { root: el("div"), setFromRgb: function () {} };
    ui.els.hsvPicker = hsv;
    pStatic.appendChild(hsv.root);

    var hexRgbRow = el("div", "static-inputs-row");
    var hexWrap = el("div", "compact-field");
    var hexLbl = el("label", "compact-label", t("lights.static.hex"));
    hexLbl.htmlFor = "static-hex-input";
    var hexInput = document.createElement("input");
    hexInput.id = "static-hex-input";
    hexInput.type = "text";
    hexInput.className = "text-input mono";
    hexInput.maxLength = 7;
    hexInput.value = rgbToHex(ui.currentRgb[0], ui.currentRgb[1], ui.currentRgb[2]);
    hexInput.addEventListener("input", function () {
      var v = hexInput.value.trim();
      var rgb = hexToRgb(v.startsWith("#") ? v : "#" + v);
      if (rgb) {
        hexInput.classList.remove("is-invalid");
        ui.lastLocalColorAt = Date.now();
        setStaticRgbLocal(rgb.r, rgb.g, rgb.b, true, false);
        sendStaticToSelection(rgb.r, rgb.g, rgb.b, false);
      } else {
        hexInput.classList.add("is-invalid");
      }
    });
    hexWrap.appendChild(hexLbl);
    hexWrap.appendChild(hexInput);
    ui.els.hexInput = hexInput;
    hexRgbRow.appendChild(hexWrap);

    ui.els.rgbInputs = {};
    ["r", "g", "b"].forEach(function (ch, idx) {
      var wrap = el("div", "compact-field compact-field-num");
      var l = el("label", "compact-label", ch.toUpperCase());
      l.htmlFor = "static-rgb-" + ch;
      var inp = document.createElement("input");
      inp.id = "static-rgb-" + ch;
      inp.type = "number";
      inp.min = "0";
      inp.max = "255";
      inp.className = "num-input tabular-nums";
      inp.value = String(ui.currentRgb[idx]);
      inp.addEventListener("input", function () {
        var r = Math.max(0, Math.min(255, Number(ui.els.rgbInputs.r.value) || 0));
        var g = Math.max(0, Math.min(255, Number(ui.els.rgbInputs.g.value) || 0));
        var b = Math.max(0, Math.min(255, Number(ui.els.rgbInputs.b.value) || 0));
        ui.lastLocalColorAt = Date.now();
        setStaticRgbLocal(r, g, b, false, false);
        sendStaticToSelection(r, g, b, false);
      });
      wrap.appendChild(l);
      wrap.appendChild(inp);
      ui.els.rgbInputs[ch] = inp;
      hexRgbRow.appendChild(wrap);
    });
    pStatic.appendChild(hexRgbRow);

    var swGrid = el("div", "swatch-grid");
    ui.els.swatchBtns = [];
    PRESETS.forEach(function (pr) {
      var b = el("button", "swatch-preset-btn");
      b.type = "button";
      b.dataset.hex = pr.hex;
      b.title = t(pr.key);
      b.setAttribute("aria-label", t(pr.key));
      var dot = el("span", "swatch-preset-dot");
      dot.style.backgroundColor = pr.hex;
      b.appendChild(dot);
      b.addEventListener("click", function () {
        var rgb = hexToRgb(pr.hex);
        if (!rgb) return;
        ui.lastLocalColorAt = Date.now();
        setStaticRgbLocal(rgb.r, rgb.g, rgb.b, false, false);
        sendStaticToSelection(rgb.r, rgb.g, rgb.b, true);
      });
      ui.els.swatchBtns.push(b);
      swGrid.appendChild(b);
    });
    pStatic.appendChild(swGrid);
    ui.els.panels.static = pStatic;
    body.appendChild(pStatic);

    // 2. COLOR WAVE (rainbow)
    var pWave = el("div", "effect-panel is-hidden");
    var waveSpeed = buildSliderRow({
      id: "wave-speed", labelKey: "lights.param.speed",
      min: 5, max: 360, step: 1, value: ui.currentSpeed,
      format: function (v) { return Math.round(v) + " °/s"; },
      onChange: function (v, imm) {
        ui.currentSpeed = Math.round(v);
        if (ui.syncers.fullSpeed) ui.syncers.fullSpeed.setValue(v);
        sendRainbowSpeed(v, imm);
      },
    });
    var waveWidth = buildSliderRow({
      id: "wave-width", labelKey: "lights.param.waveWidth",
      min: 0.25, max: 4.0, step: 0.05, value: p.waveWidth,
      format: function (v) { return Number(v).toFixed(2) + "×"; },
      onChange: function (v, imm) { sendParams({ waveWidth: Math.round(v * 100) / 100 }, imm); },
    });
    var dirWrap = el("div", "param-field");
    var dirLbl = el("span", "param-label", t("lights.param.direction"));
    var dirGrid = el("div", "dir-glyph-grid");
    var dirBtns = {};
    WAVE_DIRECTIONS.forEach(function (d) {
      var btn = el("button", "dir-btn", d.glyph);
      btn.type = "button";
      btn.title = t("lights.dir." + d.value);
      btn.setAttribute("aria-label", t("lights.dir." + d.value));
      btn.classList.toggle("active", d.value === p.waveDirection);
      btn.setAttribute("aria-pressed", String(d.value === p.waveDirection));
      btn.addEventListener("click", function () {
        Object.keys(dirBtns).forEach(function (k) {
          var a = k === d.value;
          dirBtns[k].classList.toggle("active", a);
          dirBtns[k].setAttribute("aria-pressed", String(a));
        });
        sendParams({ waveDirection: d.value }, true);
      });
      dirBtns[d.value] = btn;
      dirGrid.appendChild(btn);
    });
    dirWrap.appendChild(dirLbl);
    dirWrap.appendChild(dirGrid);
    pWave.appendChild(waveSpeed.root);
    pWave.appendChild(waveWidth.root);
    pWave.appendChild(dirWrap);
    ui.syncers.waveSpeed = waveSpeed;
    ui.syncers.waveWidth = waveWidth;
    ui.syncers.dirBtns = dirBtns;
    ui.els.panels.rainbow = pWave;
    body.appendChild(pWave);

    // 3. RAINBOW FULL
    var pFull = el("div", "effect-panel is-hidden");
    var fullSpeed = buildSliderRow({
      id: "full-speed", labelKey: "lights.param.speed",
      min: 5, max: 360, step: 1, value: ui.currentSpeed,
      format: function (v) { return Math.round(v) + " °/s"; },
      onChange: function (v, imm) {
        ui.currentSpeed = Math.round(v);
        if (ui.syncers.waveSpeed) ui.syncers.waveSpeed.setValue(v);
        sendRainbowSpeed(v, imm);
      },
    });
    pFull.appendChild(fullSpeed.root);
    ui.syncers.fullSpeed = fullSpeed;
    ui.els.panels.rainbowFull = pFull;
    body.appendChild(pFull);

    // 4. STARLIGHT
    var pStar = el("div", "effect-panel is-hidden");
    var stBgColor = buildColorSwatchRow("lights.param.bgColor", "starlightBgColor", p.starlightBgColor);
    var stBgMode = buildSegmented("lights.param.bgMode", [
      { value: "static", labelKey: "lights.seg.static" },
      { value: "color_wave", labelKey: "lights.seg.wave" },
      { value: "rainbow_full", labelKey: "lights.seg.full" },
    ], p.starlightBgMode, function (v) {
      stBgColor.root.style.display = v === "static" ? "" : "none";
      sendParams({ starlightBgMode: v }, true);
    });
    stBgColor.root.style.display = p.starlightBgMode === "static" ? "" : "none";

    var stStarColor = buildColorSwatchRow("lights.param.starColor", "starlightStarColor", p.starlightStarColor);
    var stStarMode = buildSegmented("lights.param.starMode", [
      { value: "static", labelKey: "lights.seg.static" },
      { value: "color_wave", labelKey: "lights.seg.wave" },
      { value: "rainbow_full", labelKey: "lights.seg.full" },
    ], p.starlightStarMode, function (v) {
      stStarColor.root.style.display = v === "static" ? "" : "none";
      sendParams({ starlightStarMode: v }, true);
    });
    stStarColor.root.style.display = p.starlightStarMode === "static" ? "" : "none";

    var stCount = buildSliderRow({
      id: "star-count", labelKey: "lights.param.starCount",
      min: 1, max: 60, step: 1, value: p.starlightCount,
      format: function (v) { return String(Math.round(v)); },
      parse: Math.round,
      onChange: function (v, imm) { sendParams({ starlightCount: Math.round(v) }, imm); },
    });
    var stFade = buildSliderRow({
      id: "star-fade", labelKey: "lights.param.fade",
      min: 200, max: 5000, step: 50, value: p.starlightFadeMs,
      format: function (v) { return Math.round(v) + " ms"; },
      parse: Math.round,
      onChange: function (v, imm) { sendParams({ starlightFadeMs: Math.round(v) }, imm); },
    });
    pStar.appendChild(stBgMode.root); pStar.appendChild(stBgColor.root);
    pStar.appendChild(stStarMode.root); pStar.appendChild(stStarColor.root);
    pStar.appendChild(stCount.root); pStar.appendChild(stFade.root);
    ui.syncers.stBgMode = stBgMode; ui.syncers.stBgColor = stBgColor;
    ui.syncers.stStarMode = stStarMode; ui.syncers.stStarColor = stStarColor;
    ui.syncers.stCount = stCount; ui.syncers.stFade = stFade;
    ui.els.panels.starlight = pStar;
    body.appendChild(pStar);

    // 5. REACTIVE RIPPLE
    var pRipple = el("div", "effect-panel is-hidden");
    var rpColor = buildColorSwatchRow("lights.param.waveColor", "rippleColor", p.rippleColor);
    var rpBgColor = buildColorSwatchRow("lights.param.bgColor", "rippleBgColor", p.rippleBgColor);
    var rpMode = buildSegmented("lights.param.colorMode", [
      { value: "rainbow", labelKey: "lights.seg.rainbow" },
      { value: "static", labelKey: "lights.seg.static" },
    ], p.rippleColorMode, function (v) {
      rpColor.root.style.display = v === "static" ? "" : "none";
      sendParams({ rippleColorMode: v }, true);
    });
    rpColor.root.style.display = p.rippleColorMode === "static" ? "" : "none";
    var rpSpeed = buildSliderRow({
      id: "ripple-speed", labelKey: "lights.param.rippleSpeed",
      min: 3, max: 40, step: 0.5, value: p.rippleSpeed,
      format: function (v) { return Number(v).toFixed(1) + " u/s"; },
      onChange: function (v, imm) { sendParams({ rippleSpeed: v }, imm); },
    });
    var rpFade = buildSliderRow({
      id: "ripple-fade", labelKey: "lights.param.fade",
      min: 200, max: 4000, step: 50, value: p.rippleFadeMs,
      format: function (v) { return Math.round(v) + " ms"; },
      parse: Math.round,
      onChange: function (v, imm) { sendParams({ rippleFadeMs: Math.round(v) }, imm); },
    });
    pRipple.appendChild(rpMode.root); pRipple.appendChild(rpColor.root);
    pRipple.appendChild(rpBgColor.root); pRipple.appendChild(rpSpeed.root);
    pRipple.appendChild(rpFade.root);
    ui.syncers.rpMode = rpMode; ui.syncers.rpColor = rpColor;
    ui.syncers.rpBgColor = rpBgColor; ui.syncers.rpSpeed = rpSpeed; ui.syncers.rpFade = rpFade;
    ui.els.panels.reactiveRipple = pRipple;
    body.appendChild(pRipple);

    // 6. BREATHING
    var pBreath = el("div", "effect-panel is-hidden");
    var brColorA = buildColorSwatchRow("lights.param.colorA", "breathingColorA", p.breathingColorA);
    var brColorB = buildColorSwatchRow("lights.param.colorB", "breathingColorB", p.breathingColorB);
    var brMode = buildSegmented("lights.param.colorMode", [
      { value: "dual", labelKey: "lights.seg.dual" },
      { value: "spectrum", labelKey: "lights.seg.spectrum" },
    ], p.breathingColorMode, function (v) {
      brColorA.root.style.display = v === "dual" ? "" : "none";
      brColorB.root.style.display = v === "dual" ? "" : "none";
      sendParams({ breathingColorMode: v }, true);
    });
    brColorA.root.style.display = p.breathingColorMode === "dual" ? "" : "none";
    brColorB.root.style.display = p.breathingColorMode === "dual" ? "" : "none";
    var brSpeed = buildSliderRow({
      id: "breath-speed", labelKey: "lights.param.speed",
      min: 0.15, max: 3.0, step: 0.05, value: p.breathingSpeed,
      format: function (v) { return Number(v).toFixed(2) + " Hz"; },
      onChange: function (v, imm) { sendParams({ breathingSpeed: v }, imm); },
    });
    var brSync = buildSegmented("lights.param.barSync", [
      { value: "sync", labelKey: "lights.seg.sync" },
      { value: "invert", labelKey: "lights.seg.invert" },
      { value: "wave", labelKey: "lights.seg.wave" },
    ], p.breathingBarSync, function (v) { sendParams({ breathingBarSync: v }, true); });
    pBreath.appendChild(brMode.root); pBreath.appendChild(brColorA.root); pBreath.appendChild(brColorB.root);
    pBreath.appendChild(brSpeed.root); pBreath.appendChild(brSync.root);
    ui.syncers.brMode = brMode; ui.syncers.brColorA = brColorA; ui.syncers.brColorB = brColorB;
    ui.syncers.brSpeed = brSpeed; ui.syncers.brSync = brSync;
    ui.els.panels.breathing = pBreath;
    body.appendChild(pBreath);

    // 7. AURORA
    var pAurora = el("div", "effect-panel is-hidden");
    var auA = buildColorSwatchRow("lights.param.colorA", "auroraColorA", p.auroraColorA);
    var auB = buildColorSwatchRow("lights.param.colorB", "auroraColorB", p.auroraColorB);
    var auC = buildColorSwatchRow("lights.param.colorC", "auroraColorC", p.auroraColorC);
    var auPal = buildSegmented("lights.param.palette", [
      { value: "borealis", labelKey: "lights.seg.borealis" },
      { value: "sunset", labelKey: "lights.seg.sunset" },
      { value: "cyber", labelKey: "lights.seg.cyber" },
      { value: "custom", labelKey: "lights.seg.custom" },
    ], p.auroraPalette, function (v) {
      var show = v === "custom";
      auA.root.style.display = show ? "" : "none";
      auB.root.style.display = show ? "" : "none";
      auC.root.style.display = show ? "" : "none";
      sendParams({ auroraPalette: v }, true);
    });
    auA.root.style.display = p.auroraPalette === "custom" ? "" : "none";
    auB.root.style.display = p.auroraPalette === "custom" ? "" : "none";
    auC.root.style.display = p.auroraPalette === "custom" ? "" : "none";
    var auSpeed = buildSliderRow({
      id: "aurora-speed", labelKey: "lights.param.speed",
      min: 0.1, max: 4.0, step: 0.1, value: p.auroraSpeed,
      format: function (v) { return Number(v).toFixed(1) + "×"; },
      onChange: function (v, imm) { sendParams({ auroraSpeed: v }, imm); },
    });
    var auScale = buildSliderRow({
      id: "aurora-scale", labelKey: "lights.param.scale",
      min: 0.5, max: 3.0, step: 0.1, value: p.auroraScale,
      format: function (v) { return Number(v).toFixed(1) + "×"; },
      onChange: function (v, imm) { sendParams({ auroraScale: v }, imm); },
    });
    pAurora.appendChild(auPal.root); pAurora.appendChild(auA.root); pAurora.appendChild(auB.root); pAurora.appendChild(auC.root);
    pAurora.appendChild(auSpeed.root); pAurora.appendChild(auScale.root);
    ui.syncers.auPal = auPal; ui.syncers.auA = auA; ui.syncers.auB = auB; ui.syncers.auC = auC;
    ui.syncers.auSpeed = auSpeed; ui.syncers.auScale = auScale;
    ui.els.panels.aurora = pAurora;
    body.appendChild(pAurora);

    // 8. HEATMAP
    var pHeat = el("div", "effect-panel is-hidden");
    var hmCold = buildColorSwatchRow("lights.param.coldColor", "heatmapColdColor", p.heatmapColdColor);
    var hmHot = buildColorSwatchRow("lights.param.hotColor", "heatmapHotColor", p.heatmapHotColor);
    var hmPal = buildSegmented("lights.param.palette", [
      { value: "thermal", labelKey: "lights.seg.thermal" },
      { value: "plasma", labelKey: "lights.seg.plasma" },
      { value: "ice", labelKey: "lights.seg.ice" },
      { value: "custom", labelKey: "lights.seg.custom" },
    ], p.heatmapPalette, function (v) {
      var show = v === "custom";
      hmCold.root.style.display = show ? "" : "none";
      hmHot.root.style.display = show ? "" : "none";
      sendParams({ heatmapPalette: v }, true);
    });
    hmCold.root.style.display = p.heatmapPalette === "custom" ? "" : "none";
    hmHot.root.style.display = p.heatmapPalette === "custom" ? "" : "none";
    var hmDecay = buildSliderRow({
      id: "heat-decay", labelKey: "lights.param.decay",
      min: 0.5, max: 15.0, step: 0.5, value: p.heatmapDecaySecs,
      format: function (v) { return Number(v).toFixed(1) + " s"; },
      onChange: function (v, imm) { sendParams({ heatmapDecaySecs: v }, imm); },
    });
    var hmSpread = buildSliderRow({
      id: "heat-spread", labelKey: "lights.param.spread",
      min: 0.0, max: 1.0, step: 0.05, value: p.heatmapSpread,
      format: function (v) { return Math.round(v * 100) + "%"; },
      onChange: function (v, imm) { sendParams({ heatmapSpread: v }, imm); },
    });
    pHeat.appendChild(hmPal.root); pHeat.appendChild(hmCold.root); pHeat.appendChild(hmHot.root);
    pHeat.appendChild(hmDecay.root); pHeat.appendChild(hmSpread.root);
    ui.syncers.hmPal = hmPal; ui.syncers.hmCold = hmCold; ui.syncers.hmHot = hmHot;
    ui.syncers.hmDecay = hmDecay; ui.syncers.hmSpread = hmSpread;
    ui.els.panels.heatmap = pHeat;
    body.appendChild(pHeat);

    // 9. SCANNER
    var pScan = el("div", "effect-panel is-hidden");
    var scMode = buildSegmented("lights.param.scanMode", [
      { value: "bounce", labelKey: "lights.seg.bounce" },
      { value: "sweep", labelKey: "lights.seg.sweep" },
      { value: "dual", labelKey: "lights.seg.dualScan" },
    ], p.scannerMode, function (v) { sendParams({ scannerMode: v }, true); });
    var scColor = buildColorSwatchRow("lights.param.beamColor", "scannerColor", p.scannerColor);
    var scBg = buildColorSwatchRow("lights.param.bgColor", "scannerBgColor", p.scannerBgColor);
    var scSpeed = buildSliderRow({
      id: "scan-speed", labelKey: "lights.param.speed",
      min: 0.2, max: 4.0, step: 0.1, value: p.scannerSpeed,
      format: function (v) { return Number(v).toFixed(1) + "×"; },
      onChange: function (v, imm) { sendParams({ scannerSpeed: v }, imm); },
    });
    var scWidth = buildSliderRow({
      id: "scan-width", labelKey: "lights.param.beamWidth",
      min: 0.05, max: 0.5, step: 0.01, value: p.scannerWidth,
      format: function (v) { return Math.round(v * 100) + "%"; },
      onChange: function (v, imm) { sendParams({ scannerWidth: v }, imm); },
    });
    pScan.appendChild(scMode.root); pScan.appendChild(scColor.root); pScan.appendChild(scBg.root);
    pScan.appendChild(scSpeed.root); pScan.appendChild(scWidth.root);
    ui.syncers.scMode = scMode; ui.syncers.scColor = scColor; ui.syncers.scBg = scBg;
    ui.syncers.scSpeed = scSpeed; ui.syncers.scWidth = scWidth;
    ui.els.panels.scanner = pScan;
    body.appendChild(pScan);

    rail.appendChild(body);

    // Pinned Bottom Action Bar (side-by-side flex: 1 buttons)
    var footer = el("div", "inspector-footer");
    var btnSel = el("button", "btn btn-primary btn-sm inspector-action-btn", t("lights.inspector.applySel"));
    btnSel.type = "button";
    btnSel.disabled = ui.selected.size === 0;
    btnSel.addEventListener("click", applyActiveToSelection);
    var btnAll = el("button", "btn btn-secondary btn-sm inspector-action-btn", t("lights.inspector.applyAll"));
    btnAll.type = "button";
    btnAll.addEventListener("click", applyActiveToAll);
    ui.els.btnApplySel = btnSel;
    ui.els.btnApplyAll = btnAll;
    footer.appendChild(btnSel);
    footer.appendChild(btnAll);
    rail.appendChild(footer);

    setActiveMode(ui.activeMode);
    return rail;
  }

  function syncParamControls(raw) {
    var p = cloneParams(raw);
    ui.params = p;
    var s = ui.syncers;
    if (s.waveWidth) s.waveWidth.setValue(p.waveWidth);
    if (s.dirBtns) {
      Object.keys(s.dirBtns).forEach(function (k) {
        var a = k === p.waveDirection;
        s.dirBtns[k].classList.toggle("active", a);
        s.dirBtns[k].setAttribute("aria-pressed", String(a));
      });
    }
    if (s.stBgMode) { s.stBgMode.setValue(p.starlightBgMode); s.stBgColor.root.style.display = p.starlightBgMode === "static" ? "" : "none"; }
    if (s.stBgColor) s.stBgColor.setColor(p.starlightBgColor);
    if (s.stStarMode) { s.stStarMode.setValue(p.starlightStarMode); s.stStarColor.root.style.display = p.starlightStarMode === "static" ? "" : "none"; }
    if (s.stStarColor) s.stStarColor.setColor(p.starlightStarColor);
    if (s.stCount) s.stCount.setValue(p.starlightCount);
    if (s.stFade) s.stFade.setValue(p.starlightFadeMs);

    if (s.rpMode) { s.rpMode.setValue(p.rippleColorMode); s.rpColor.root.style.display = p.rippleColorMode === "static" ? "" : "none"; }
    if (s.rpColor) s.rpColor.setColor(p.rippleColor);
    if (s.rpBgColor) s.rpBgColor.setColor(p.rippleBgColor);
    if (s.rpSpeed) s.rpSpeed.setValue(p.rippleSpeed);
    if (s.rpFade) s.rpFade.setValue(p.rippleFadeMs);

    if (s.brMode) {
      s.brMode.setValue(p.breathingColorMode);
      s.brColorA.root.style.display = p.breathingColorMode === "dual" ? "" : "none";
      s.brColorB.root.style.display = p.breathingColorMode === "dual" ? "" : "none";
    }
    if (s.brColorA) s.brColorA.setColor(p.breathingColorA);
    if (s.brColorB) s.brColorB.setColor(p.breathingColorB);
    if (s.brSpeed) s.brSpeed.setValue(p.breathingSpeed);
    if (s.brSync) s.brSync.setValue(p.breathingBarSync);

    if (s.auPal) {
      s.auPal.setValue(p.auroraPalette);
      var showAu = p.auroraPalette === "custom";
      s.auA.root.style.display = showAu ? "" : "none";
      s.auB.root.style.display = showAu ? "" : "none";
      s.auC.root.style.display = showAu ? "" : "none";
    }
    if (s.auA) s.auA.setColor(p.auroraColorA);
    if (s.auB) s.auB.setColor(p.auroraColorB);
    if (s.auC) s.auC.setColor(p.auroraColorC);
    if (s.auSpeed) s.auSpeed.setValue(p.auroraSpeed);
    if (s.auScale) s.auScale.setValue(p.auroraScale);

    if (s.hmPal) {
      s.hmPal.setValue(p.heatmapPalette);
      var showHm = p.heatmapPalette === "custom";
      s.hmCold.root.style.display = showHm ? "" : "none";
      s.hmHot.root.style.display = showHm ? "" : "none";
    }
    if (s.hmCold) s.hmCold.setColor(p.heatmapColdColor);
    if (s.hmHot) s.hmHot.setColor(p.heatmapHotColor);
    if (s.hmDecay) s.hmDecay.setValue(p.heatmapDecaySecs);
    if (s.hmSpread) s.hmSpread.setValue(p.heatmapSpread);

    if (s.scMode) s.scMode.setValue(p.scannerMode);
    if (s.scColor) s.scColor.setColor(p.scannerColor);
    if (s.scBg) s.scBg.setColor(p.scannerBgColor);
    if (s.scSpeed) s.scSpeed.setValue(p.scannerSpeed);
    if (s.scWidth) s.scWidth.setValue(p.scannerWidth);
  }

  function applyTranslations() {
    if (!ui.built) return;
    if (ui.els.toolbarBtns) {
      ui.els.toolbarBtns.forEach(function (b) { if (b.dataset.i18nKey) b.textContent = t(b.dataset.i18nKey); });
    }
    if (ui.els.barLabel) ui.els.barLabel.textContent = t("lights.bar.header", { count: ui.zoneCount });
    if (ui.els.barBadge) ui.els.barBadge.textContent = t("lights.bar.hidRequired");
    if (ui.els.effectGrid) ui.els.effectGrid.setAttribute("aria-label", t("lights.inspector.effectsAria"));
    EFFECT_MODES.forEach(function (m) {
      if (ui.els.modeLabels[m]) ui.els.modeLabels[m].textContent = t("lights.mode." + m);
    });
    if (ui.els.btnApplySel) ui.els.btnApplySel.textContent = t("lights.inspector.applySel");
    if (ui.els.btnApplyAll) ui.els.btnApplyAll.textContent = t("lights.inspector.applyAll");
    updateSelectionUI();
  }

  function bindGlobalEscape() {
    if (ui.escBound) return;
    ui.escBound = true;
    document.addEventListener("keydown", function (ev) {
      if (ev.key !== "Escape") return;
      if (G.getActiveTab && G.getActiveTab() !== "lights") return;
      if (document.querySelector("dialog[open]")) return;
      if (ui.selected.size > 0) { ui.selected.clear(); updateSelectionUI(); }
    });
  }

  function buildSkeleton(container, layout) {
    container.textContent = "";
    bindGlobalEscape();
    prevKeyColors.fill(0xffffffff);
    prevBarColors.fill(0xffffffff);

    var workbench = el("div", "lights-workbench");
    var stage = el("div", "lights-stage");
    stage.appendChild(buildToolbar());
    stage.appendChild(buildHardwareDeck(layout));

    workbench.appendChild(stage);
    workbench.appendChild(buildInspector());
    container.appendChild(workbench);

    ui.root = workbench;
    ui.layout = layout;
    ui.built = true;
    ui.layoutSig = layout.gridWidth + "x" + layout.gridHeight + ":" + (layout.keys ? layout.keys.length : 0) + ":" + (layout.lightBar ? layout.lightBar.length : 0);

    if (!ui.i18nBound && window.G316X_I18N && window.G316X_I18N.onChange) {
      ui.i18nBound = true;
      window.G316X_I18N.onChange(applyTranslations);
    }
    updateSelectionUI();
  }

  G.applyLightsFrame = function (frame) {
    if (!ui.built || !frame) return;
    if (frame.keys) {
      for (var i = 0; i < Math.min(97, frame.keys.length); i++) {
        var next = frame.keys[i] >>> 0;
        if (prevKeyColors[i] !== next) {
          prevKeyColors[i] = next;
          var entry = ui.keyEls.get(i);
          if (entry) paintKeyColor(entry, next);
        }
      }
    }
    if (frame.bar) {
      for (var j = 0; j < Math.min(30, frame.bar.length); j++) {
        var nextB = frame.bar[j] >>> 0;
        if (prevBarColors[j] !== nextB) {
          prevBarColors[j] = nextB;
          var bEntry = ui.barEls.get(j);
          if (bEntry) paintBarColor(bEntry, nextB);
        }
      }
    }
  };

  G.renderLights = function (state, layout) {
    var container = document.getElementById("tab-lights");
    if (!container) return;
    var effLayout = layout || ui.layout;
    if (!effLayout) return;

    var sig = effLayout.gridWidth + "x" + effLayout.gridHeight + ":" + (effLayout.keys ? effLayout.keys.length : 0) + ":" + (effLayout.lightBar ? effLayout.lightBar.length : 0);
    if (!ui.built || !container.contains(ui.root) || ui.layoutSig !== sig) {
      buildSkeleton(container, effLayout);
    }

    ui.lastState = state;
    if (!state) return;

    // Lightbar hardware capability badge
    var conn = state.connection || {};
    if (ui.els.barBadge) {
      ui.els.barBadge.style.display = conn.lightbarSupported === false ? "" : "none";
    }

    // Fallback frame paint from AppStatePayload
    if (Array.isArray(state.keyColors) && state.keyColors.length > 0) {
      for (var i = 0; i < Math.min(97, state.keyColors.length); i++) {
        var kc = state.keyColors[i];
        if (!Array.isArray(kc) || kc.length < 3) continue;
        var kp = packRgb(kc[0], kc[1], kc[2]);
        if (prevKeyColors[i] !== kp) {
          prevKeyColors[i] = kp;
          var ke = ui.keyEls.get(i);
          if (ke) paintKeyColor(ke, kp);
        }
      }
    }
    if (Array.isArray(state.barColors) && state.barColors.length > 0) {
      for (var j = 0; j < Math.min(30, state.barColors.length); j++) {
        var bc = state.barColors[j];
        if (!Array.isArray(bc) || bc.length < 3) continue;
        var bp = packRgb(bc[0], bc[1], bc[2]);
        if (prevBarColors[j] !== bp) {
          prevBarColors[j] = bp;
          var be = ui.barEls.get(j);
          if (be) paintBarColor(be, bp);
        }
      }
    }

    // Sync rainbow speed
    if (typeof state.rainbowSpeed === "number" && !ui.isDraggingParams && Date.now() - ui.lastLocalSpeedAt > 350) {
      ui.currentSpeed = Math.round(state.rainbowSpeed);
      if (ui.syncers.waveSpeed) ui.syncers.waveSpeed.setValue(ui.currentSpeed);
      if (ui.syncers.fullSpeed) ui.syncers.fullSpeed.setValue(ui.currentSpeed);
    }

    // Sync effect params
    if (state.effectParams && !ui.isDraggingParams && Date.now() - ui.lastLocalParamsAt > 400) {
      syncParamControls(state.effectParams);
    }

    syncInspectorFromSelection();
  };
})();
