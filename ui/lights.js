/* Logitech G316 X 98 - Interactive Lights Tab */
(function () {
  "use strict";

  const G = (window.G316X = window.G316X || {});

  const PRESETS = [
    { key: "lights.preset.logitechCyan", hex: "#00C8FF" },
    { key: "lights.preset.white", hex: "#FFFFFF" },
    { key: "lights.preset.electricBlue", hex: "#2563EB" },
    { key: "lights.preset.neonPurple", hex: "#A855F7" },
    { key: "lights.preset.crimsonRed", hex: "#EF4444" },
    { key: "lights.preset.emeraldGreen", hex: "#10B981" },
    { key: "lights.preset.sunsetAmber", hex: "#F59E0B" },
    { key: "lights.preset.off", hex: "#000000" },
  ];

  const EFFECT_MODES = ["static", "rainbow", "rainbowFull", "starlight", "reactiveRipple"];
  const WAVE_DIRECTIONS = [
    "left_to_right",
    "right_to_left",
    "top_to_bottom",
    "bottom_to_top",
    "center_out",
    "outside_in",
  ];
  const STARLIGHT_LAYER_MODES = ["static", "color_wave", "rainbow_full"];
  const RIPPLE_COLOR_MODES = ["rainbow", "static"];

  const DEFAULT_EFFECT_PARAMS = {
    direction: "left_to_right",
    waveWidth: 1.0,
    starlightBgMode: "static",
    starlightBgColor: { r: 10, g: 14, b: 28 },
    starlightStarMode: "static",
    starlightStarColor: { r: 0, g: 184, b: 240 },
    starlightCount: 12,
    starlightFadeMs: 1200,
    rippleColorMode: "rainbow",
    rippleColor: { r: 0, g: 184, b: 240 },
    rippleFadeMs: 900,
    rippleSpeed: 14.0,
  };

  function isDynamicMode(mode) {
    if (!mode || typeof mode !== "object") return false;
    return (
      mode.type === "rainbow" ||
      mode.type === "rainbowFull" ||
      mode.type === "starlight" ||
      mode.type === "reactiveRipple"
    );
  }

  function modeLabel(modeType) {
    switch (modeType) {
      case "rainbow":
        return t("lights.mode.rainbow");
      case "rainbowFull":
        return t("lights.mode.rainbowFull");
      case "starlight":
        return t("lights.mode.starlight");
      case "reactiveRipple":
        return t("lights.mode.reactiveRipple");
      default:
        return t("lights.mode.static");
    }
  }

  function clampNum(v, min, max, fallback) {
    const n = Number(v);
    if (!Number.isFinite(n)) return fallback;
    return Math.max(min, Math.min(max, n));
  }

  function normalizeColorObj(c, fallback) {
    if (!c || typeof c !== "object") {
      return { r: fallback.r, g: fallback.g, b: fallback.b };
    }
    return { r: clampByte(c.r), g: clampByte(c.g), b: clampByte(c.b) };
  }

  function cloneEffectParams(p) {
    const src = p && typeof p === "object" ? p : {};
    return {
      direction: WAVE_DIRECTIONS.includes(src.direction)
        ? src.direction
        : DEFAULT_EFFECT_PARAMS.direction,
      waveWidth: clampNum(src.waveWidth, 0.25, 4.0, DEFAULT_EFFECT_PARAMS.waveWidth),
      starlightBgMode: STARLIGHT_LAYER_MODES.includes(src.starlightBgMode)
        ? src.starlightBgMode
        : DEFAULT_EFFECT_PARAMS.starlightBgMode,
      starlightBgColor: normalizeColorObj(
        src.starlightBgColor,
        DEFAULT_EFFECT_PARAMS.starlightBgColor
      ),
      starlightStarMode: STARLIGHT_LAYER_MODES.includes(src.starlightStarMode)
        ? src.starlightStarMode
        : DEFAULT_EFFECT_PARAMS.starlightStarMode,
      starlightStarColor: normalizeColorObj(
        src.starlightStarColor,
        DEFAULT_EFFECT_PARAMS.starlightStarColor
      ),
      starlightCount: Math.round(
        clampNum(src.starlightCount, 1, 60, DEFAULT_EFFECT_PARAMS.starlightCount)
      ),
      starlightFadeMs: Math.round(
        clampNum(src.starlightFadeMs, 200, 5000, DEFAULT_EFFECT_PARAMS.starlightFadeMs)
      ),
      rippleColorMode: RIPPLE_COLOR_MODES.includes(src.rippleColorMode)
        ? src.rippleColorMode
        : DEFAULT_EFFECT_PARAMS.rippleColorMode,
      rippleColor: normalizeColorObj(src.rippleColor, DEFAULT_EFFECT_PARAMS.rippleColor),
      rippleFadeMs: Math.round(
        clampNum(src.rippleFadeMs, 200, 4000, DEFAULT_EFFECT_PARAMS.rippleFadeMs)
      ),
      rippleSpeed: clampNum(src.rippleSpeed, 3.0, 40.0, DEFAULT_EFFECT_PARAMS.rippleSpeed),
    };
  }

  function t(key, params) {
    if (window.G316X_I18N && typeof window.G316X_I18N.t === "function") {
      return window.G316X_I18N.t(key, params);
    }
    return key;
  }

  function sendIpc(cmd) {
    if (typeof G.sendIpc === "function") {
      G.sendIpc(cmd);
    }
  }

  function syncSliderFill(slider) {
    if (typeof G.syncSliderFill === "function") {
      G.syncSliderFill(slider);
    }
  }

  function clampByte(v) {
    const n = Math.round(Number(v));
    if (!Number.isFinite(n)) return 0;
    return Math.max(0, Math.min(255, n));
  }

  function rgbToHex(r, g, b) {
    if (typeof G.rgbToHex === "function") {
      return G.rgbToHex(r, g, b);
    }
    const toHex = (n) => clampByte(n).toString(16).toUpperCase().padStart(2, "0");
    return "#" + toHex(r) + toHex(g) + toHex(b);
  }

  function hexToRgb(hex) {
    if (typeof G.hexToRgb === "function") {
      return G.hexToRgb(hex);
    }
    if (typeof hex !== "string") return null;
    const m = hex.trim().match(/^#?([0-9a-fA-F]{6})$/);
    if (!m) return null;
    const n = parseInt(m[1], 16);
    return {
      r: (n >> 16) & 255,
      g: (n >> 8) & 255,
      b: n & 255,
    };
  }

  function formatHwId(id) {
    const n = Number(id);
    if (!Number.isFinite(n)) return "0x00";
    return "0x" + Math.max(0, Math.floor(n)).toString(16).toUpperCase().padStart(2, "0");
  }

  function targetKey(kind, index) {
    return kind + ":" + index;
  }

  function parseTargetKey(k) {
    const sep = k.indexOf(":");
    return {
      kind: k.slice(0, sep),
      index: Number(k.slice(sep + 1)),
    };
  }

  function isModifierHeld(ev) {
    return Boolean(ev && (ev.ctrlKey || ev.metaKey || ev.shiftKey));
  }

  function makeIcon(paths, size, strokeWidth) {
    if (typeof G.createSvgIcon === "function") {
      return G.createSvgIcon(paths, size || 14, strokeWidth || 1.7);
    }
    return document.createTextNode("");
  }

  const ICON_PALETTE = [
    { tag: "circle", cx: 8, cy: 8, r: 6 },
    { tag: "circle", cx: 6, cy: 6.5, r: 1, fill: "currentColor", stroke: "none" },
    { tag: "circle", cx: 10, cy: 6.5, r: 1, fill: "currentColor", stroke: "none" },
    { tag: "circle", cx: 8, cy: 10.5, r: 1, fill: "currentColor", stroke: "none" },
  ];

  // Persistent module state (survives 50ms updates)
  const ui = {
    built: false,
    layoutSig: "",
    root: null,
    layout: null,
    lastState: null,
    escBound: false,
    i18nBound: false,
    zoneCount: 30,

    // Selection: Set of "key:0" / "lightBar:0"
    selected: new Set(),

    // Local inspector state
    currentRgb: { r: 0, g: 200, b: 255 },
    activeMode: "static", // "static" | "rainbow" | "rainbowFull" | "starlight" | "reactiveRipple"
    effectParams: cloneEffectParams(DEFAULT_EFFECT_PARAMS),
    currentSpeed: 60,

    // Interaction guards so 50ms pushes don't fight the user
    isDraggingColor: false,
    isDraggingRgb: false,
    isDraggingSpeed: false,
    isDraggingParams: false,
    colorPickerFocused: false,
    lastLocalColorAt: 0,
    lastLocalSpeedAt: 0,
    lastLocalParamsAt: 0,

    // Hover tracking for live tooltip updates
    hoveredTarget: null, // { kind, index, meta, el }

    // Marquee state
    marquee: {
      active: false,
      dragging: false,
      startX: 0,
      startY: 0,
      additive: false,
      baseSelection: new Set(),
      suppressNextClick: false,
    },

    // DOM refs
    els: {
      selectionPill: null,
      btnKeys: null,
      btnBar: null,
      btnAll: null,
      btnNone: null,
      toolbarHint: null,
      btnRainbowAll: null,
      btnRainbowAllLabel: null,
      kbShell: null,
      kbCanvas: null,
      lightBarRow: null,
      lightBarHeaderLabel: null,
      lightBarScaleEnd: null,
      marqueeBox: null,
      tooltip: null,
      tooltipName: null,
      tooltipId: null,
      tooltipSwatch: null,
      tooltipModeText: null,
      inspectorHint: null,
      modeGrid: null,
      modeButtons: {},
      modeLabels: {},
      modePreviews: {},
      panels: {},
      staticTitleText: null,
      staticControls: null,
      colorInput: null,
      hexInput: null,
      hexLabelText: null,
      sliderR: null,
      sliderG: null,
      sliderB: null,
      valR: null,
      valG: null,
      valB: null,
      presetButtons: [],
      // Color Wave
      waveTitleText: null,
      waveDesc: null,
      waveDirLabel: null,
      waveDirSelect: null,
      waveWidthLabel: null,
      waveWidthSlider: null,
      waveWidthBadge: null,
      waveSpeedLabel: null,
      waveSpeedSlider: null,
      waveSpeedBadge: null,
      waveApplySelLabel: null,
      waveApplyAllLabel: null,
      // Rainbow Full
      fullTitleText: null,
      fullDesc: null,
      fullSpeedLabel: null,
      fullSpeedSlider: null,
      fullSpeedBadge: null,
      fullApplySelLabel: null,
      fullApplyAllLabel: null,
      // Starlight
      starTitleText: null,
      starDesc: null,
      starBgModeLabel: null,
      starBgModeSelect: null,
      starBgColorInput: null,
      starStarModeLabel: null,
      starStarModeSelect: null,
      starStarColorInput: null,
      starCountLabel: null,
      starCountSlider: null,
      starCountBadge: null,
      starFadeLabel: null,
      starFadeSlider: null,
      starFadeBadge: null,
      starApplySelLabel: null,
      starApplyAllLabel: null,
      // Reactive Ripple
      rippleTitleText: null,
      rippleDesc: null,
      rippleColorModeLabel: null,
      rippleColorModeSelect: null,
      rippleColorInput: null,
      rippleFadeLabel: null,
      rippleFadeSlider: null,
      rippleFadeBadge: null,
      rippleSpeedLabel: null,
      rippleSpeedSlider: null,
      rippleSpeedBadge: null,
      rippleApplySelLabel: null,
      rippleApplyAllLabel: null,
    },

    // Lookup maps for O(1) patching
    keyEls: new Map(), // index -> { root, cap, dot, meta }
    barEls: new Map(), // zoneIndex -> { root, seg, dot, meta }
  };

  function getSelectedTargets() {
    const targets = [];
    ui.selected.forEach((k) => {
      targets.push(parseTargetKey(k));
    });
    return targets;
  }

  // Lightweight throttled senders so dragging sliders stays silky without flooding IPC
  let pendingColorTimer = null;
  let pendingColorPayload = null;

  function cancelPendingColorSend() {
    if (pendingColorTimer) {
      clearTimeout(pendingColorTimer);
      pendingColorTimer = null;
    }
    pendingColorPayload = null;
  }

  function flushColorSend() {
    pendingColorTimer = null;
    if (!pendingColorPayload) return;
    const payload = pendingColorPayload;
    pendingColorPayload = null;
    sendIpc(payload);
  }

  function sendStaticToSelection(r, g, b, immediate) {
    const targets = getSelectedTargets();
    if (targets.length === 0) {
      flashSelectionHint();
      return false;
    }
    const payload = {
      type: "setModes",
      targets,
      mode: {
        type: "static",
        r: clampByte(r),
        g: clampByte(g),
        b: clampByte(b),
      },
    };
    if (immediate) {
      cancelPendingColorSend();
      sendIpc(payload);
    } else {
      pendingColorPayload = payload;
      if (!pendingColorTimer) {
        pendingColorTimer = setTimeout(flushColorSend, 30);
      }
    }
    return true;
  }

  function sendModeToSelection(modeType) {
    cancelPendingColorSend();
    const targets = getSelectedTargets();
    if (targets.length === 0) {
      flashSelectionHint();
      return false;
    }
    const mode =
      modeType === "static"
        ? {
            type: "static",
            r: clampByte(ui.currentRgb.r),
            g: clampByte(ui.currentRgb.g),
            b: clampByte(ui.currentRgb.b),
          }
        : { type: modeType };
    sendIpc({
      type: "setModes",
      targets,
      mode,
    });
    return true;
  }

  function sendModeToAll(modeType) {
    cancelPendingColorSend();
    const mode =
      modeType === "static"
        ? {
            type: "static",
            r: clampByte(ui.currentRgb.r),
            g: clampByte(ui.currentRgb.g),
            b: clampByte(ui.currentRgb.b),
          }
        : { type: modeType };
    sendIpc({
      type: "setAllMode",
      mode,
    });
    return true;
  }

  let pendingParamsTimer = null;
  let pendingParamsPatch = null;

  function flushEffectParamsSend() {
    pendingParamsTimer = null;
    if (!pendingParamsPatch) return;
    const params = pendingParamsPatch;
    pendingParamsPatch = null;
    sendIpc({ type: "setEffectParams", params });
  }

  function sendEffectParams(partial, immediate) {
    if (!partial || typeof partial !== "object") return;
    ui.lastLocalParamsAt = Date.now();
    Object.keys(partial).forEach((k) => {
      ui.effectParams[k] = partial[k];
    });
    if (immediate) {
      if (pendingParamsTimer) {
        clearTimeout(pendingParamsTimer);
        pendingParamsTimer = null;
      }
      const merged = Object.assign({}, pendingParamsPatch || {}, partial);
      pendingParamsPatch = null;
      sendIpc({ type: "setEffectParams", params: merged });
    } else {
      pendingParamsPatch = Object.assign({}, pendingParamsPatch || {}, partial);
      if (!pendingParamsTimer) {
        pendingParamsTimer = setTimeout(flushEffectParamsSend, 30);
      }
    }
  }

  let pendingSpeedTimer = null;
  let pendingSpeedValue = null;

  function flushSpeedSend() {
    pendingSpeedTimer = null;
    if (pendingSpeedValue === null) return;
    const speed = pendingSpeedValue;
    pendingSpeedValue = null;
    sendIpc({ type: "setRainbowSpeed", speed });
  }

  function sendRainbowSpeed(speed, immediate) {
    const clamped = Math.max(5, Math.min(360, Number(speed) || 5));
    if (immediate) {
      if (pendingSpeedTimer) {
        clearTimeout(pendingSpeedTimer);
        pendingSpeedTimer = null;
        pendingSpeedValue = null;
      }
      sendIpc({ type: "setRainbowSpeed", speed: clamped });
    } else {
      pendingSpeedValue = clamped;
      if (!pendingSpeedTimer) {
        pendingSpeedTimer = setTimeout(flushSpeedSend, 30);
      }
    }
  }

  let hintFlashTimer = null;
  function flashSelectionHint() {
    const el = ui.els.inspectorHint;
    if (!el) return;
    el.classList.remove("hint-pulse");
    void el.offsetWidth;
    el.classList.add("hint-pulse");
    clearTimeout(hintFlashTimer);
    hintFlashTimer = setTimeout(() => {
      el.classList.remove("hint-pulse");
    }, 880);
  }

  function elCreate(tag, className, text) {
    const el = document.createElement(tag);
    if (className) el.className = className;
    if (text !== undefined && text !== null) el.textContent = text;
    return el;
  }

  function updateSelectionPill() {
    const pill = ui.els.selectionPill;
    if (!pill) return;
    const n = ui.selected.size;
    if (n === 0) {
      pill.textContent = t("lights.sel.none");
      pill.classList.remove("has-selection");
    } else if (n === 1) {
      pill.textContent = t("lights.sel.one");
      pill.classList.add("has-selection");
    } else {
      pill.textContent = t("lights.sel.many", { count: n });
      pill.classList.add("has-selection");
    }

    if (ui.els.inspectorHint) {
      if (n === 0) {
        ui.els.inspectorHint.textContent = t("lights.inspector.empty");
        ui.els.inspectorHint.classList.add("is-empty");
      } else {
        let keyCount = 0;
        let barCount = 0;
        ui.selected.forEach((k) => {
          if (k.startsWith("key:")) keyCount++;
          else barCount++;
        });
        const parts = [];
        if (keyCount > 0) {
          parts.push(
            keyCount === 1
              ? t("lights.inspector.keyOne")
              : t("lights.inspector.keyMany", { count: keyCount })
          );
        }
        if (barCount > 0) {
          parts.push(
            barCount === 1
              ? t("lights.inspector.zoneOne")
              : t("lights.inspector.zoneMany", { count: barCount })
          );
        }
        ui.els.inspectorHint.textContent = t("lights.inspector.active", {
          targets: parts.join(" + "),
        });
        ui.els.inspectorHint.classList.remove("is-empty");
      }
    }
  }

  function applySelectionClasses() {
    ui.keyEls.forEach((entry, index) => {
      entry.root.classList.toggle("selected", ui.selected.has(targetKey("key", index)));
    });
    ui.barEls.forEach((entry, index) => {
      entry.root.classList.toggle("selected", ui.selected.has(targetKey("lightBar", index)));
    });
    updateSelectionPill();
    syncInspectorFromSelection();
  }

  function getModeForTarget(state, kind, index) {
    if (!state) return null;
    if (kind === "key") {
      return Array.isArray(state.keyModes) ? state.keyModes[index] : null;
    }
    return Array.isArray(state.barModes) ? state.barModes[index] : null;
  }

  function getColorForTarget(state, kind, index) {
    if (!state) return [0, 0, 0];
    const arr = kind === "key" ? state.keyColors : state.barColors;
    const c = Array.isArray(arr) ? arr[index] : null;
    if (Array.isArray(c) && c.length >= 3) {
      return [clampByte(c[0]), clampByte(c[1]), clampByte(c[2])];
    }
    return [0, 0, 0];
  }

  function setLocalRgbControls(r, g, b, skipHex, skipColorInput, skipSliders) {
    const cr = clampByte(r);
    const cg = clampByte(g);
    const cb = clampByte(b);
    ui.currentRgb = { r: cr, g: cg, b: cb };
    const hex = rgbToHex(cr, cg, cb);

    if (!skipColorInput && ui.els.colorInput && ui.els.colorInput.value.toUpperCase() !== hex) {
      ui.els.colorInput.value = hex;
    }
    if (!skipHex && ui.els.hexInput && document.activeElement !== ui.els.hexInput) {
      ui.els.hexInput.value = hex;
      ui.els.hexInput.classList.remove("is-invalid");
    }
    if (!skipSliders) {
      if (ui.els.sliderR) ui.els.sliderR.value = String(cr);
      if (ui.els.sliderG) ui.els.sliderG.value = String(cg);
      if (ui.els.sliderB) ui.els.sliderB.value = String(cb);
    }
    syncSliderFill(ui.els.sliderR);
    syncSliderFill(ui.els.sliderG);
    syncSliderFill(ui.els.sliderB);

    if (ui.els.valR) ui.els.valR.textContent = String(cr);
    if (ui.els.valG) ui.els.valG.textContent = String(cg);
    if (ui.els.valB) ui.els.valB.textContent = String(cb);

    ui.els.presetButtons.forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.hex === hex);
    });

    if (ui.els.modeGrid) {
      ui.els.modeGrid.style.setProperty("--preview-static-color", hex);
      const isDark = cr === 0 && cg === 0 && cb === 0;
      if (ui.els.modePreviews.static) {
        ui.els.modePreviews.static.classList.toggle("is-off", isDark);
      }
    }
  }

  function syncEffectPreviewVars() {
    const grid = ui.els.modeGrid;
    if (!grid) return;
    const ep = ui.effectParams;
    const staticHex = rgbToHex(ui.currentRgb.r, ui.currentRgb.g, ui.currentRgb.b);
    const starBgHex = rgbToHex(
      ep.starlightBgColor.r,
      ep.starlightBgColor.g,
      ep.starlightBgColor.b
    );
    const starHex = rgbToHex(
      ep.starlightStarColor.r,
      ep.starlightStarColor.g,
      ep.starlightStarColor.b
    );
    const rippleHex = rgbToHex(
      ep.rippleColor.r,
      ep.rippleColor.g,
      ep.rippleColor.b
    );

    grid.style.setProperty("--preview-static-color", staticHex);
    grid.style.setProperty("--preview-star-bg", starBgHex);
    grid.style.setProperty("--preview-star-color", starHex);
    grid.style.setProperty("--preview-ripple-color", rippleHex);
    grid.dataset.direction = ep.direction;
    grid.dataset.starMode = ep.starlightStarMode;
    grid.dataset.starBgMode = ep.starlightBgMode;
    grid.dataset.rippleMode = ep.rippleColorMode;

    if (ui.els.modePreviews.static) {
      const isDark = ui.currentRgb.r === 0 && ui.currentRgb.g === 0 && ui.currentRgb.b === 0;
      ui.els.modePreviews.static.classList.toggle("is-off", isDark);
    }
    if (ui.els.modePreviews.rainbow) {
      ui.els.modePreviews.rainbow.dataset.direction = ep.direction;
    }
    if (ui.els.modePreviews.starlight) {
      ui.els.modePreviews.starlight.dataset.starMode = ep.starlightStarMode;
      ui.els.modePreviews.starlight.dataset.starBgMode = ep.starlightBgMode;
    }
    if (ui.els.modePreviews.reactiveRipple) {
      ui.els.modePreviews.reactiveRipple.dataset.rippleMode = ep.rippleColorMode;
    }
  }

  function setActiveModeUI(mode) {
    const next = EFFECT_MODES.includes(mode) ? mode : "static";
    ui.activeMode = next;
    EFFECT_MODES.forEach((m) => {
      const btn = ui.els.modeButtons[m];
      if (btn) {
        const isActive = m === next;
        btn.classList.toggle("active", isActive);
        btn.setAttribute("aria-pressed", String(isActive));
      }
      const panel = ui.els.panels[m];
      if (panel) {
        panel.classList.toggle("is-hidden", m !== next);
      }
    });
  }

  function syncSpeedControls(speed) {
    const rounded = Math.round(Math.max(5, Math.min(360, Number(speed) || 5)));
    ui.currentSpeed = rounded;
    const pairs = [
      { slider: ui.els.waveSpeedSlider, badge: ui.els.waveSpeedBadge },
      { slider: ui.els.fullSpeedSlider, badge: ui.els.fullSpeedBadge },
    ];
    pairs.forEach(({ slider, badge }) => {
      if (slider && slider.value !== String(rounded)) {
        slider.value = String(rounded);
        syncSliderFill(slider);
      }
      if (badge) {
        badge.textContent = rounded + " °/s";
      }
    });
  }

  function syncEffectParamControls(params) {
    const p = cloneEffectParams(params);
    ui.effectParams = p;

    if (ui.els.waveDirSelect && ui.els.waveDirSelect.value !== p.direction) {
      ui.els.waveDirSelect.value = p.direction;
    }
    if (ui.els.waveWidthSlider) {
      const wStr = p.waveWidth.toFixed(2);
      if (ui.els.waveWidthSlider.value !== wStr) {
        ui.els.waveWidthSlider.value = wStr;
        syncSliderFill(ui.els.waveWidthSlider);
      }
    }
    if (ui.els.waveWidthBadge) {
      ui.els.waveWidthBadge.textContent = p.waveWidth.toFixed(2) + "×";
    }

    if (ui.els.starBgModeSelect && ui.els.starBgModeSelect.value !== p.starlightBgMode) {
      ui.els.starBgModeSelect.value = p.starlightBgMode;
    }
    if (ui.els.starBgColorInput) {
      const bgHex = rgbToHex(
        p.starlightBgColor.r,
        p.starlightBgColor.g,
        p.starlightBgColor.b
      );
      if (ui.els.starBgColorInput.value.toUpperCase() !== bgHex) {
        ui.els.starBgColorInput.value = bgHex;
      }
      ui.els.starBgColorInput.classList.toggle("is-hidden", p.starlightBgMode !== "static");
    }

    if (ui.els.starStarModeSelect && ui.els.starStarModeSelect.value !== p.starlightStarMode) {
      ui.els.starStarModeSelect.value = p.starlightStarMode;
    }
    if (ui.els.starStarColorInput) {
      const starHex = rgbToHex(
        p.starlightStarColor.r,
        p.starlightStarColor.g,
        p.starlightStarColor.b
      );
      if (ui.els.starStarColorInput.value.toUpperCase() !== starHex) {
        ui.els.starStarColorInput.value = starHex;
      }
      ui.els.starStarColorInput.classList.toggle("is-hidden", p.starlightStarMode !== "static");
    }

    if (ui.els.starCountSlider) {
      const cStr = String(p.starlightCount);
      if (ui.els.starCountSlider.value !== cStr) {
        ui.els.starCountSlider.value = cStr;
        syncSliderFill(ui.els.starCountSlider);
      }
    }
    if (ui.els.starCountBadge) {
      ui.els.starCountBadge.textContent = String(p.starlightCount);
    }

    if (ui.els.starFadeSlider) {
      const fStr = String(p.starlightFadeMs);
      if (ui.els.starFadeSlider.value !== fStr) {
        ui.els.starFadeSlider.value = fStr;
        syncSliderFill(ui.els.starFadeSlider);
      }
    }
    if (ui.els.starFadeBadge) {
      ui.els.starFadeBadge.textContent = p.starlightFadeMs + " ms";
    }

    if (ui.els.rippleColorModeSelect && ui.els.rippleColorModeSelect.value !== p.rippleColorMode) {
      ui.els.rippleColorModeSelect.value = p.rippleColorMode;
    }
    if (ui.els.rippleColorInput) {
      const rHex = rgbToHex(p.rippleColor.r, p.rippleColor.g, p.rippleColor.b);
      if (ui.els.rippleColorInput.value.toUpperCase() !== rHex) {
        ui.els.rippleColorInput.value = rHex;
      }
      ui.els.rippleColorInput.classList.toggle("is-hidden", p.rippleColorMode !== "static");
    }

    if (ui.els.rippleFadeSlider) {
      const rfStr = String(p.rippleFadeMs);
      if (ui.els.rippleFadeSlider.value !== rfStr) {
        ui.els.rippleFadeSlider.value = rfStr;
        syncSliderFill(ui.els.rippleFadeSlider);
      }
    }
    if (ui.els.rippleFadeBadge) {
      ui.els.rippleFadeBadge.textContent = p.rippleFadeMs + " ms";
    }

    if (ui.els.rippleSpeedSlider) {
      const rsStr = p.rippleSpeed.toFixed(1);
      if (ui.els.rippleSpeedSlider.value !== rsStr) {
        ui.els.rippleSpeedSlider.value = rsStr;
        syncSliderFill(ui.els.rippleSpeedSlider);
      }
    }
    if (ui.els.rippleSpeedBadge) {
      ui.els.rippleSpeedBadge.textContent = p.rippleSpeed.toFixed(1) + " u/s";
    }

    syncEffectPreviewVars();
  }

  function syncInspectorFromSelection() {
    const state = ui.lastState;
    if (!state || ui.selected.size === 0) return;

    const now = Date.now();
    const busyColor =
      ui.isDraggingColor ||
      ui.isDraggingRgb ||
      ui.colorPickerFocused ||
      now - ui.lastLocalColorAt < 450;

    let staticCount = 0;
    const dynamicCounts = {};
    let dynamicTotal = 0;
    let firstStaticRgb = null;

    ui.selected.forEach((k) => {
      const target = parseTargetKey(k);
      const m = getModeForTarget(state, target.kind, target.index);
      if (isDynamicMode(m)) {
        dynamicTotal++;
        dynamicCounts[m.type] = (dynamicCounts[m.type] || 0) + 1;
      } else if (m && m.type === "static") {
        staticCount++;
        if (!firstStaticRgb) {
          firstStaticRgb = [clampByte(m.r), clampByte(m.g), clampByte(m.b)];
        }
      }
    });

    if (!busyColor) {
      if (dynamicTotal > 0 && staticCount === 0) {
        let dominant = "rainbow";
        let maxCount = 0;
        Object.keys(dynamicCounts).forEach((mType) => {
          if (dynamicCounts[mType] > maxCount) {
            maxCount = dynamicCounts[mType];
            dominant = mType;
          }
        });
        setActiveModeUI(dominant);
      } else if (staticCount > 0) {
        setActiveModeUI("static");
        if (firstStaticRgb) {
          setLocalRgbControls(firstStaticRgb[0], firstStaticRgb[1], firstStaticRgb[2]);
        }
      }
    }
  }

  function updateTooltipContent(hovered) {
    if (!hovered || !ui.els.tooltip) return;
    const { kind, index, meta } = hovered;
    const mode = getModeForTarget(ui.lastState, kind, index);
    const liveColor = getColorForTarget(ui.lastState, kind, index);

    let swatchHex = rgbToHex(liveColor[0], liveColor[1], liveColor[2]);
    let isDyn = false;
    let modeText = modeLabel("static") + " " + swatchHex;

    if (isDynamicMode(mode)) {
      modeText = modeLabel(mode.type) + " · " + swatchHex;
      isDyn = true;
    } else if (mode && mode.type === "static") {
      swatchHex = rgbToHex(mode.r, mode.g, mode.b);
      modeText = modeLabel("static") + " " + swatchHex;
    }

    ui.els.tooltipName.textContent =
      meta.name ||
      (kind === "key"
        ? t("lights.tooltip.keyFallback", { index: index })
        : t("lights.tooltip.zoneFallback", { index: index + 1 }));
    ui.els.tooltipId.textContent = formatHwId(meta.id);
    ui.els.tooltipModeText.textContent = modeText;

    if (ui.els.tooltipSwatch) {
      ui.els.tooltipSwatch.classList.toggle("rainbow-bg", isDyn);
      ui.els.tooltipSwatch.style.backgroundColor = isDyn ? "" : swatchHex;
    }
  }

  function positionTooltip(clientX, clientY) {
    const tip = ui.els.tooltip;
    if (!tip) return;

    const offset = 14;
    const pad = 8;
    const vw = window.innerWidth || document.documentElement.clientWidth || 1280;
    const vh = window.innerHeight || document.documentElement.clientHeight || 720;

    let x = clientX + offset;
    let y = clientY + offset;

    const tipW = tip.offsetWidth || 180;
    const tipH = tip.offsetHeight || 56;
    if (x + tipW > vw - pad) {
      x = clientX - tipW - offset;
    }
    if (y + tipH > vh - pad) {
      y = clientY - tipH - offset;
    }
    x = Math.max(pad, Math.min(vw - tipW - pad, x));
    y = Math.max(pad, Math.min(vh - tipH - pad, y));

    tip.style.left = x + "px";
    tip.style.top = y + "px";
  }

  function showTooltip(hovered, clientX, clientY) {
    ui.hoveredTarget = hovered;
    if (!ui.els.tooltip) return;
    updateTooltipContent(hovered);
    ui.els.tooltip.style.display = "block";
    ui.els.tooltip.classList.add("visible");
    positionTooltip(clientX, clientY);
  }

  function hideTooltip() {
    ui.hoveredTarget = null;
    if (!ui.els.tooltip) return;
    ui.els.tooltip.classList.remove("visible");
    ui.els.tooltip.style.display = "none";
  }

  function patchTargetVisual(entry, rgb, isRainbow, isKey) {
    const r = clampByte(rgb[0]);
    const g = clampByte(rgb[1]);
    const b = clampByte(rgb[2]);
    const isOff = !isRainbow && r === 0 && g === 0 && b === 0;
    const hex = rgbToHex(r, g, b);
    const visual = isKey ? entry.cap : entry.seg;

    entry.root.classList.toggle("is-rainbow", isRainbow);
    entry.root.classList.toggle("is-off", isOff);

    if (entry.dot) {
      entry.dot.style.display = isRainbow ? "block" : "none";
    }

    visual.style.setProperty("--rgb", r + ", " + g + ", " + b);
    visual.style.setProperty("--led-color", hex);

    if (isOff) {
      if (isKey) {
        visual.style.background = "#14171f";
        visual.style.borderColor = "rgba(148, 163, 184, 0.20)";
        visual.style.boxShadow = "inset 0 1px 0 rgba(255, 255, 255, 0.06)";
        visual.style.color = "rgba(161, 172, 189, 0.72)";
        visual.style.textShadow = "0 1px 2px rgba(0, 0, 0, 0.85)";
      } else {
        visual.style.background = "#14171f";
        visual.style.borderColor = "rgba(148, 163, 184, 0.18)";
        visual.style.boxShadow = "none";
      }
    } else {
      const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
      if (isKey) {
        visual.style.background = "rgba(" + r + ", " + g + ", " + b + ", 0.30)";
        visual.style.borderColor = "rgba(" + r + ", " + g + ", " + b + ", 0.88)";
        visual.style.boxShadow = "0 0 8px rgba(" + r + ", " + g + ", " + b + ", 0.34)";
        visual.style.color = lum > 0.32 ? "#ffffff" : "#f1f5f9";
        visual.style.textShadow = "0 1px 2px rgba(0, 0, 0, 0.92)";
      } else {
        visual.style.background = "rgb(" + r + ", " + g + ", " + b + ")";
        visual.style.borderColor = "rgba(" + r + ", " + g + ", " + b + ", 0.92)";
        visual.style.boxShadow = "0 0 9px rgba(" + r + ", " + g + ", " + b + ", 0.58)";
      }
    }
  }

  function handleTargetClick(ev, kind, index) {
    if (ui.marquee.suppressNextClick) {
      ui.marquee.suppressNextClick = false;
      return;
    }
    const key = targetKey(kind, index);
    if (isModifierHeld(ev)) {
      if (ui.selected.has(key)) {
        ui.selected.delete(key);
      } else {
        ui.selected.add(key);
      }
    } else {
      ui.selected.clear();
      ui.selected.add(key);
    }
    applySelectionClasses();
  }

  function rectsIntersect(a, b) {
    return a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
  }

  function onMarqueeMove(ev) {
    if (!ui.marquee.active) return;

    const dx = ev.clientX - ui.marquee.startX;
    const dy = ev.clientY - ui.marquee.startY;
    if (!ui.marquee.dragging) {
      if (Math.hypot(dx, dy) < 5) return;
      ui.marquee.dragging = true;
      hideTooltip();
    }

    ev.preventDefault();
    const shell = ui.els.kbShell;
    const box = ui.els.marqueeBox;
    if (!shell || !box) return;

    const shellRect = shell.getBoundingClientRect();
    const left = Math.min(ui.marquee.startX, ev.clientX);
    const right = Math.max(ui.marquee.startX, ev.clientX);
    const top = Math.min(ui.marquee.startY, ev.clientY);
    const bottom = Math.max(ui.marquee.startY, ev.clientY);

    const clampedLeft = Math.max(shellRect.left, left);
    const clampedTop = Math.max(shellRect.top, top);
    const clampedRight = Math.min(shellRect.right, right);
    const clampedBottom = Math.min(shellRect.bottom, bottom);

    box.style.display = "block";
    box.style.left = clampedLeft - shellRect.left + "px";
    box.style.top = clampedTop - shellRect.top + "px";
    box.style.width = Math.max(0, clampedRight - clampedLeft) + "px";
    box.style.height = Math.max(0, clampedBottom - clampedTop) + "px";

    const selRect = {
      left: clampedLeft,
      top: clampedTop,
      right: clampedRight,
      bottom: clampedBottom,
    };

    const next = ui.marquee.additive ? new Set(ui.marquee.baseSelection) : new Set();

    ui.keyEls.forEach((entry, index) => {
      if (rectsIntersect(selRect, entry.root.getBoundingClientRect())) {
        next.add(targetKey("key", index));
      }
    });
    ui.barEls.forEach((entry, index) => {
      if (rectsIntersect(selRect, entry.root.getBoundingClientRect())) {
        next.add(targetKey("lightBar", index));
      }
    });

    ui.selected = next;
    applySelectionClasses();
  }

  function onMarqueeUp() {
    if (!ui.marquee.active) return;
    const wasDragging = ui.marquee.dragging;
    ui.marquee.active = false;
    ui.marquee.dragging = false;
    document.removeEventListener("mousemove", onMarqueeMove);
    document.removeEventListener("mouseup", onMarqueeUp);
    window.removeEventListener("blur", onMarqueeUp);

    if (ui.els.marqueeBox) {
      ui.els.marqueeBox.style.display = "none";
    }
    if (ui.els.kbShell) {
      ui.els.kbShell.classList.remove("is-marquee-dragging");
    }

    if (wasDragging) {
      ui.marquee.suppressNextClick = true;
      setTimeout(() => {
        ui.marquee.suppressNextClick = false;
      }, 0);
    }
  }

  function bindGlobalEscape() {
    if (ui.escBound) return;
    ui.escBound = true;
    document.addEventListener("keydown", (ev) => {
      if (ev.key !== "Escape") return;
      if (typeof G.getActiveTab === "function" && G.getActiveTab() !== "lights") return;
      if (document.querySelector("dialog[open]")) return;
      const t = ev.target;
      if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT")) return;
      if (ui.selected.size > 0) {
        ui.selected.clear();
        applySelectionClasses();
      }
    });
  }

  function buildToolbar() {
    const toolbar = elCreate("div", "lights-toolbar");

    const left = elCreate("div", "lights-toolbar-left");
    const pill = elCreate("span", "selection-pill", t("lights.sel.none"));
    ui.els.selectionPill = pill;
    left.appendChild(pill);

    const actions = elCreate("div", "lights-quick-actions");

    const btnKeys = elCreate("button", "btn btn-sm", t("lights.btn.allKeys"));
    btnKeys.type = "button";
    btnKeys.addEventListener("click", () => {
      ui.selected.clear();
      ui.keyEls.forEach((_, index) => ui.selected.add(targetKey("key", index)));
      applySelectionClasses();
    });
    ui.els.btnKeys = btnKeys;

    const btnBar = elCreate("button", "btn btn-sm", t("lights.btn.lightBar"));
    btnBar.type = "button";
    btnBar.addEventListener("click", () => {
      ui.selected.clear();
      ui.barEls.forEach((_, index) => ui.selected.add(targetKey("lightBar", index)));
      applySelectionClasses();
    });
    ui.els.btnBar = btnBar;

    const btnAll = elCreate("button", "btn btn-sm", t("lights.btn.selectAll"));
    btnAll.type = "button";
    btnAll.addEventListener("click", () => {
      ui.selected.clear();
      ui.keyEls.forEach((_, index) => ui.selected.add(targetKey("key", index)));
      ui.barEls.forEach((_, index) => ui.selected.add(targetKey("lightBar", index)));
      applySelectionClasses();
    });
    ui.els.btnAll = btnAll;

    const btnNone = elCreate("button", "btn btn-ghost btn-sm", t("lights.btn.deselect"));
    btnNone.type = "button";
    btnNone.addEventListener("click", () => {
      ui.selected.clear();
      applySelectionClasses();
    });
    ui.els.btnNone = btnNone;

    actions.appendChild(btnKeys);
    actions.appendChild(btnBar);
    actions.appendChild(btnAll);
    actions.appendChild(btnNone);
    left.appendChild(actions);

    const right = elCreate("div", "lights-toolbar-right");
    const hint = elCreate("span", "lights-shortcut-hint", t("lights.toolbar.hint"));
    ui.els.toolbarHint = hint;
    right.appendChild(hint);

    const btnRainbowAll = elCreate("button", "btn btn-rainbow btn-sm");
    btnRainbowAll.type = "button";
    btnRainbowAll.title = t("lights.btn.allRainbowTitle");
    btnRainbowAll.appendChild(elCreate("span", "spectral-dot"));
    const btnRainbowAllLabel = elCreate("span", "", t("lights.btn.allRainbow"));
    btnRainbowAll.appendChild(btnRainbowAllLabel);
    btnRainbowAll.addEventListener("click", () => {
      cancelPendingColorSend();
      ui.lastLocalColorAt = Date.now();
      setActiveModeUI("rainbow");
      sendIpc({ type: "setAllMode", mode: { type: "rainbow" } });
    });
    ui.els.btnRainbowAll = btnRainbowAll;
    ui.els.btnRainbowAllLabel = btnRainbowAllLabel;
    right.appendChild(btnRainbowAll);

    toolbar.appendChild(left);
    toolbar.appendChild(right);
    return toolbar;
  }

  function buildKeyboardShell(layout) {
    const shell = elCreate("div", "kb-shell");
    shell.style.position = "relative";
    shell.style.userSelect = "none";
    shell.style.webkitUserSelect = "none";
    ui.els.kbShell = shell;

    const gridW = Number(layout.gridWidth) > 0 ? Number(layout.gridWidth) : 19;
    const gridH = Number(layout.gridHeight) > 0 ? Number(layout.gridHeight) : 6.5;

    const canvas = elCreate("div", "kb-canvas");
    canvas.style.position = "relative";
    canvas.style.width = "100%";
    canvas.style.aspectRatio = gridW + " / " + gridH;
    ui.els.kbCanvas = canvas;

    ui.keyEls.clear();
    const keys = Array.isArray(layout.keys) ? layout.keys : [];
    keys.forEach((k) => {
      const rect = Array.isArray(k.uiRect) ? k.uiRect : [0, 0, 1, 1];
      const [x, y, w, h] = rect;

      const btn = elCreate("button", "kb-key");
      btn.type = "button";
      btn.dataset.kind = "key";
      btn.dataset.index = String(k.index);
      btn.dataset.id = String(k.id);
      btn.setAttribute("aria-label", k.name || k.shortLabel || "Key " + k.index);
      btn.style.position = "absolute";
      btn.style.left = (x / gridW) * 100 + "%";
      btn.style.top = (y / gridH) * 100 + "%";
      btn.style.width = (w / gridW) * 100 + "%";
      btn.style.height = (h / gridH) * 100 + "%";
      btn.style.padding = "2px";
      btn.style.boxSizing = "border-box";
      btn.style.background = "transparent";
      btn.style.border = "none";

      const cap = elCreate("span", "kb-key-cap");
      const label = elCreate("span", "kb-key-label", k.shortLabel || "");
      cap.appendChild(label);

      const dot = elCreate("span", "kb-rainbow-dot");
      dot.style.display = "none";
      cap.appendChild(dot);

      btn.appendChild(cap);

      const entry = { root: btn, cap, dot, meta: k };
      ui.keyEls.set(k.index, entry);

      btn.addEventListener("click", (ev) => {
        ev.stopPropagation();
        handleTargetClick(ev, "key", k.index);
      });
      btn.addEventListener("mouseenter", (ev) => {
        showTooltip({ kind: "key", index: k.index, meta: k, el: btn }, ev.clientX, ev.clientY);
      });
      btn.addEventListener("mousemove", (ev) => {
        if (ui.hoveredTarget && ui.hoveredTarget.kind === "key" && ui.hoveredTarget.index === k.index) {
          positionTooltip(ev.clientX, ev.clientY);
        }
      });
      btn.addEventListener("mouseleave", () => {
        if (ui.hoveredTarget && ui.hoveredTarget.kind === "key" && ui.hoveredTarget.index === k.index) {
          hideTooltip();
        }
      });

      canvas.appendChild(btn);
    });

    shell.appendChild(canvas);

    // 30-zone front light bar
    const barWrap = elCreate("div", "light-bar-wrap");
    const barZones = Array.isArray(layout.lightBar) ? layout.lightBar : [];
    const zoneCount = barZones.length || 30;
    ui.zoneCount = zoneCount;

    const barHeader = elCreate("div", "light-bar-header");
    const barHeaderLabel = elCreate(
      "span",
      "light-bar-label",
      t("lights.bar.header", { count: zoneCount })
    );
    ui.els.lightBarHeaderLabel = barHeaderLabel;
    barHeader.appendChild(barHeaderLabel);
    barWrap.appendChild(barHeader);

    const barRow = elCreate("div", "light-bar-row");
    barRow.style.display = "grid";
    barRow.style.gridTemplateColumns = "repeat(" + zoneCount + ", minmax(0, 1fr))";
    ui.els.lightBarRow = barRow;

    ui.barEls.clear();
    barZones.forEach((zone) => {
      const idx = zone.zoneIndex;
      const zLabel = "Z" + (idx + 1);
      const zMeta = {
        id: zone.id,
        name: zone.name || t("lights.bar.zoneFallback", { label: zLabel }),
        zoneIndex: idx,
      };

      const btn = elCreate("button", "light-bar-zone");
      btn.type = "button";
      btn.dataset.kind = "lightBar";
      btn.dataset.index = String(idx);
      btn.dataset.id = String(zone.id);
      btn.title = zLabel + " — " + zMeta.name;
      btn.setAttribute("aria-label", zMeta.name);

      const seg = elCreate("span", "light-bar-seg");
      const dot = elCreate("span", "zone-rainbow-dot");
      dot.style.display = "none";
      seg.appendChild(dot);
      btn.appendChild(seg);

      const entry = { root: btn, seg, dot, meta: zMeta };
      ui.barEls.set(idx, entry);

      btn.addEventListener("click", (ev) => {
        ev.stopPropagation();
        handleTargetClick(ev, "lightBar", idx);
      });
      btn.addEventListener("mouseenter", (ev) => {
        showTooltip({ kind: "lightBar", index: idx, meta: zMeta, el: btn }, ev.clientX, ev.clientY);
      });
      btn.addEventListener("mousemove", (ev) => {
        if (ui.hoveredTarget && ui.hoveredTarget.kind === "lightBar" && ui.hoveredTarget.index === idx) {
          positionTooltip(ev.clientX, ev.clientY);
        }
      });
      btn.addEventListener("mouseleave", () => {
        if (ui.hoveredTarget && ui.hoveredTarget.kind === "lightBar" && ui.hoveredTarget.index === idx) {
          hideTooltip();
        }
      });

      barRow.appendChild(btn);
    });

    barWrap.appendChild(barRow);

    const scale = elCreate("div", "light-bar-scale");
    scale.appendChild(elCreate("span", "", "Z1"));
    scale.appendChild(elCreate("span", "", "Z" + Math.ceil(zoneCount / 2)));
    const scaleEnd = elCreate("span", "", "Z" + zoneCount);
    ui.els.lightBarScaleEnd = scaleEnd;
    scale.appendChild(scaleEnd);
    barWrap.appendChild(scale);

    shell.appendChild(barWrap);

    // Rubber-band marquee box
    const marqueeBox = elCreate("div", "marquee-box");
    marqueeBox.style.position = "absolute";
    marqueeBox.style.pointerEvents = "none";
    marqueeBox.style.display = "none";
    ui.els.marqueeBox = marqueeBox;
    shell.appendChild(marqueeBox);

    // Hover tooltip (viewport-fixed to avoid clipping)
    const tooltip = elCreate("div", "kb-tooltip");
    tooltip.style.position = "fixed";
    tooltip.style.pointerEvents = "none";
    tooltip.style.display = "none";

    const tipTop = elCreate("div", "kb-tooltip-top");
    const tipName = elCreate("span", "kb-tooltip-name");
    const tipId = elCreate("span", "kb-tooltip-id");
    tipTop.appendChild(tipName);
    tipTop.appendChild(document.createTextNode(" "));
    tipTop.appendChild(tipId);

    const tipMode = elCreate("div", "kb-tooltip-mode");
    const tipSwatch = elCreate("span", "kb-tooltip-swatch");
    const tipModeText = elCreate("span", "");
    tipMode.appendChild(tipSwatch);
    tipMode.appendChild(tipModeText);

    tooltip.appendChild(tipTop);
    tooltip.appendChild(tipMode);

    ui.els.tooltip = tooltip;
    ui.els.tooltipName = tipName;
    ui.els.tooltipId = tipId;
    ui.els.tooltipSwatch = tipSwatch;
    ui.els.tooltipModeText = tipModeText;
    shell.appendChild(tooltip);

    // Marquee start & background clear
    shell.addEventListener("mousedown", (ev) => {
      if (ev.button !== 0) return;
      ui.marquee.active = true;
      ui.marquee.dragging = false;
      ui.marquee.startX = ev.clientX;
      ui.marquee.startY = ev.clientY;
      ui.marquee.additive = isModifierHeld(ev);
      ui.marquee.baseSelection = new Set(ui.selected);
      shell.classList.add("is-marquee-dragging");
      document.addEventListener("mousemove", onMarqueeMove);
      document.addEventListener("mouseup", onMarqueeUp);
      window.addEventListener("blur", onMarqueeUp);
    });

    shell.addEventListener("click", (ev) => {
      if (ui.marquee.suppressNextClick) {
        ui.marquee.suppressNextClick = false;
        return;
      }
      if (ev.target === shell || ev.target === canvas || ev.target === barWrap || ev.target === barRow) {
        if (!isModifierHeld(ev)) {
          ui.selected.clear();
          applySelectionClasses();
        }
      }
    });

    shell.addEventListener("mouseleave", () => {
      hideTooltip();
    });

    return shell;
  }

  function buildSpeedField(ariaKey) {
    const field = elCreate("div", "effect-field");
    const head = elCreate("div", "effect-field-head");
    const label = elCreate("span", "effect-field-label", t("lights.rainbow.speed"));
    const badge = elCreate("span", "speed-badge", ui.currentSpeed + " °/s");
    head.appendChild(label);
    head.appendChild(badge);

    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = "5";
    slider.max = "360";
    slider.step = "1";
    slider.value = String(ui.currentSpeed);
    slider.className = "speed-range";
    slider.setAttribute("aria-label", t(ariaKey));
    syncSliderFill(slider);

    slider.addEventListener("pointerdown", () => {
      ui.isDraggingSpeed = true;
    });
    slider.addEventListener("pointerup", () => {
      ui.isDraggingSpeed = false;
    });
    slider.addEventListener("pointercancel", () => {
      ui.isDraggingSpeed = false;
    });
    slider.addEventListener("blur", () => {
      ui.isDraggingSpeed = false;
    });
    slider.addEventListener("input", () => {
      const val = Number(slider.value);
      ui.lastLocalSpeedAt = Date.now();
      syncSpeedControls(val);
      sendRainbowSpeed(val, false);
    });
    slider.addEventListener("change", () => {
      ui.isDraggingSpeed = false;
      const val = Number(slider.value);
      ui.lastLocalSpeedAt = Date.now();
      syncSpeedControls(val);
      sendRainbowSpeed(val, true);
    });

    const bounds = elCreate("div", "range-bounds");
    bounds.appendChild(elCreate("span", "", "5 °/s"));
    bounds.appendChild(elCreate("span", "", "360 °/s"));

    field.appendChild(head);
    field.appendChild(slider);
    field.appendChild(bounds);
    return { field, label, badge, slider };
  }

  function buildParamSliderField(opts) {
    const field = elCreate("div", "effect-field");
    const head = elCreate("div", "effect-field-head");
    const label = elCreate("span", "effect-field-label", t(opts.labelKey));
    const badge = elCreate("span", "speed-badge", opts.format(opts.value));
    head.appendChild(label);
    head.appendChild(badge);

    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = String(opts.min);
    slider.max = String(opts.max);
    slider.step = String(opts.step);
    slider.value = String(opts.value);
    slider.className = "speed-range";
    slider.setAttribute("aria-label", t(opts.ariaKey));
    syncSliderFill(slider);

    const emit = (immediate) => {
      const raw = Number(slider.value);
      const val = opts.parse ? opts.parse(raw) : raw;
      badge.textContent = opts.format(val);
      syncSliderFill(slider);
      const patch = {};
      patch[opts.paramKey] = val;
      sendEffectParams(patch, immediate);
    };

    slider.addEventListener("pointerdown", () => {
      ui.isDraggingParams = true;
    });
    slider.addEventListener("pointerup", () => {
      ui.isDraggingParams = false;
    });
    slider.addEventListener("pointercancel", () => {
      ui.isDraggingParams = false;
    });
    slider.addEventListener("blur", () => {
      ui.isDraggingParams = false;
    });
    slider.addEventListener("input", () => {
      emit(false);
    });
    slider.addEventListener("change", () => {
      ui.isDraggingParams = false;
      emit(true);
    });

    const bounds = elCreate("div", "range-bounds");
    bounds.appendChild(elCreate("span", "", opts.format(opts.min)));
    bounds.appendChild(elCreate("span", "", opts.format(opts.max)));

    field.appendChild(head);
    field.appendChild(slider);
    field.appendChild(bounds);
    return { field, label, badge, slider };
  }

  function buildEffectActions(modeType) {
    const row = elCreate("div", "effect-actions");

    const btnSel = elCreate("button", "btn btn-apply-rainbow");
    btnSel.type = "button";
    btnSel.appendChild(elCreate("span", "spectral-dot"));
    const selLabel = elCreate("span", "", t("lights.effect.applySelection"));
    btnSel.appendChild(selLabel);
    btnSel.addEventListener("click", () => {
      setActiveModeUI(modeType);
      ui.lastLocalColorAt = Date.now();
      sendModeToSelection(modeType);
    });

    const btnAll = elCreate("button", "btn btn-secondary");
    btnAll.type = "button";
    const allLabel = elCreate("span", "", t("lights.effect.applyAll"));
    btnAll.appendChild(allLabel);
    btnAll.addEventListener("click", () => {
      setActiveModeUI(modeType);
      ui.lastLocalColorAt = Date.now();
      sendModeToAll(modeType);
    });

    row.appendChild(btnSel);
    row.appendChild(btnAll);
    return { row, selLabel, allLabel };
  }

  function buildInlineColorInput(paramKey, initialColor, ariaKey) {
    const input = document.createElement("input");
    input.type = "color";
    input.className = "effect-inline-color";
    input.value = rgbToHex(initialColor.r, initialColor.g, initialColor.b);
    input.setAttribute("aria-label", t(ariaKey));

    const emit = (immediate) => {
      const rgb = hexToRgb(input.value);
      if (!rgb) return;
      const patch = {};
      patch[paramKey] = { r: rgb.r, g: rgb.g, b: rgb.b };
      sendEffectParams(patch, immediate);
      syncEffectPreviewVars();
    };

    input.addEventListener("pointerdown", () => {
      ui.isDraggingParams = true;
    });
    input.addEventListener("focus", () => {
      ui.colorPickerFocused = true;
    });
    input.addEventListener("blur", () => {
      ui.colorPickerFocused = false;
      ui.isDraggingParams = false;
    });
    input.addEventListener("input", () => {
      ui.isDraggingParams = true;
      emit(false);
    });
    input.addEventListener("change", () => {
      ui.isDraggingParams = false;
      emit(true);
    });

    return input;
  }

  function populateSelectOptions(select, options) {
    options.forEach((opt) => {
      const optionEl = document.createElement("option");
      optionEl.value = opt.value;
      optionEl.textContent = t(opt.key);
      optionEl.dataset.i18nKey = opt.key;
      select.appendChild(optionEl);
    });
  }

  function updateSelectOptionTranslations(select) {
    if (!select) return;
    for (let i = 0; i < select.options.length; i++) {
      const opt = select.options[i];
      if (opt.dataset && opt.dataset.i18nKey) {
        opt.textContent = t(opt.dataset.i18nKey);
      }
    }
  }

  const ICON_CHECK = [
    { tag: "polyline", points: "3.5,8.5 6.8,11.6 12.5,4.8" },
  ];

  function buildEffectPreview(modeType) {
    const preview = elCreate("div", "effect-card-preview");
    preview.dataset.preview = modeType;
    preview.setAttribute("aria-hidden", "true");

    if (modeType === "static") {
      preview.appendChild(elCreate("span", "effect-static-fill"));
    } else if (modeType === "rainbow") {
      const layer = elCreate("span", "effect-wave-layer");
      const ringA = elCreate("span", "effect-wave-ring effect-wave-ring-a");
      const ringB = elCreate("span", "effect-wave-ring effect-wave-ring-b");
      preview.appendChild(layer);
      preview.appendChild(ringA);
      preview.appendChild(ringB);
    } else if (modeType === "rainbowFull") {
      preview.appendChild(elCreate("span", "effect-full-layer"));
    } else if (modeType === "starlight") {
      preview.appendChild(elCreate("span", "effect-star-bg"));
      for (let i = 1; i <= 6; i++) {
        preview.appendChild(elCreate("span", "effect-star effect-star-" + i));
      }
    } else if (modeType === "reactiveRipple") {
      preview.appendChild(elCreate("span", "effect-ripple-ring effect-ripple-ring-1"));
      preview.appendChild(elCreate("span", "effect-ripple-ring effect-ripple-ring-2"));
    }

    return preview;
  }

  function buildInspectorPanel() {
    const panel = elCreate("div", "inspector-panel");
    const ep = ui.effectParams;

    // Top row: selection context hint
    const top = elCreate("div", "inspector-header");
    const hint = elCreate("div", "inspector-hint is-empty", t("lights.inspector.empty"));
    ui.els.inspectorHint = hint;
    top.appendChild(hint);
    panel.appendChild(top);

    // 5-card visual effect gallery
    const modeGroup = elCreate("div", "effect-style-grid");
    modeGroup.setAttribute("role", "group");
    ui.els.modeGrid = modeGroup;
    ui.els.modeButtons = {};
    ui.els.modeLabels = {};
    ui.els.modePreviews = {};
    ui.els.panels = {};

    EFFECT_MODES.forEach((mType) => {
      const isActive = mType === ui.activeMode;
      const btn = elCreate("button", "effect-card" + (isActive ? " active" : ""));
      btn.type = "button";
      btn.dataset.mode = mType;
      btn.setAttribute("aria-pressed", String(isActive));

      const preview = buildEffectPreview(mType);
      ui.els.modePreviews[mType] = preview;

      const footer = elCreate("span", "effect-card-footer");
      const lbl = elCreate("span", "effect-card-label", modeLabel(mType));
      const check = elCreate("span", "effect-card-check");
      check.setAttribute("aria-hidden", "true");
      check.appendChild(makeIcon(ICON_CHECK, 10, 2.6));
      footer.appendChild(lbl);
      footer.appendChild(check);

      btn.appendChild(preview);
      btn.appendChild(footer);

      btn.addEventListener("click", () => {
        setActiveModeUI(mType);
        if (ui.selected.size > 0) {
          ui.lastLocalColorAt = Date.now();
          sendModeToSelection(mType);
        }
      });

      ui.els.modeButtons[mType] = btn;
      ui.els.modeLabels[mType] = lbl;
      modeGroup.appendChild(btn);
    });

    panel.appendChild(modeGroup);
    syncEffectPreviewVars();

    // Body: contextual panel only (one visible at a time)
    const body = elCreate("div", "inspector-body");

    // --- 1. Static panel ---
    const staticBox = elCreate("div", "static-controls");
    ui.els.staticControls = staticBox;
    ui.els.panels.static = staticBox;

    const staticTitle = elCreate("div", "inspector-section-title");
    staticTitle.appendChild(makeIcon(ICON_PALETTE, 13, 1.7));
    const staticTitleText = elCreate("span", "", t("lights.static.title"));
    staticTitle.appendChild(staticTitleText);
    ui.els.staticTitleText = staticTitleText;
    staticBox.appendChild(staticTitle);

    const pickerRow = elCreate("div", "color-picker-row");

    const colorInput = document.createElement("input");
    colorInput.type = "color";
    colorInput.className = "color-picker-native";
    colorInput.value = rgbToHex(ui.currentRgb.r, ui.currentRgb.g, ui.currentRgb.b);
    colorInput.setAttribute("aria-label", t("lights.static.pickerAria"));
    ui.els.colorInput = colorInput;

    colorInput.addEventListener("focus", () => {
      ui.colorPickerFocused = true;
    });
    colorInput.addEventListener("blur", () => {
      ui.colorPickerFocused = false;
      ui.isDraggingColor = false;
    });
    colorInput.addEventListener("pointerdown", () => {
      ui.isDraggingColor = true;
    });
    colorInput.addEventListener("input", () => {
      ui.isDraggingColor = true;
      ui.lastLocalColorAt = Date.now();
      const rgb = hexToRgb(colorInput.value);
      if (!rgb) return;
      setActiveModeUI("static");
      setLocalRgbControls(rgb.r, rgb.g, rgb.b, false, true, false);
      sendStaticToSelection(rgb.r, rgb.g, rgb.b, false);
    });
    colorInput.addEventListener("change", () => {
      ui.isDraggingColor = false;
      ui.lastLocalColorAt = Date.now();
      const rgb = hexToRgb(colorInput.value);
      if (!rgb) return;
      setActiveModeUI("static");
      setLocalRgbControls(rgb.r, rgb.g, rgb.b, false, true, false);
      sendStaticToSelection(rgb.r, rgb.g, rgb.b, true);
    });

    const hexWrap = elCreate("div", "hex-input-wrap");
    const hexLabel = elCreate("label", "hex-input-label");
    const hexLabelText = document.createTextNode(t("lights.static.hex"));
    hexLabel.appendChild(hexLabelText);
    ui.els.hexLabelText = hexLabelText;
    const hexInput = document.createElement("input");
    hexInput.type = "text";
    hexInput.className = "hex-input";
    hexInput.maxLength = 7;
    hexInput.spellcheck = false;
    hexInput.value = rgbToHex(ui.currentRgb.r, ui.currentRgb.g, ui.currentRgb.b);
    hexInput.placeholder = "#RRGGBB";
    hexLabel.appendChild(hexInput);
    hexWrap.appendChild(hexLabel);
    ui.els.hexInput = hexInput;

    hexInput.addEventListener("input", () => {
      const val = hexInput.value.trim();
      const normalized = val.startsWith("#") ? val : "#" + val;
      const rgb = hexToRgb(normalized);
      if (rgb) {
        hexInput.classList.remove("is-invalid");
        ui.lastLocalColorAt = Date.now();
        setActiveModeUI("static");
        setLocalRgbControls(rgb.r, rgb.g, rgb.b, true, false, false);
        sendStaticToSelection(rgb.r, rgb.g, rgb.b, false);
      } else {
        hexInput.classList.toggle("is-invalid", val.length > 1);
      }
    });
    hexInput.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter") {
        const rgb = hexToRgb(hexInput.value);
        if (rgb) {
          hexInput.classList.remove("is-invalid");
          hexInput.value = rgbToHex(rgb.r, rgb.g, rgb.b);
          ui.lastLocalColorAt = Date.now();
          setActiveModeUI("static");
          setLocalRgbControls(rgb.r, rgb.g, rgb.b, true, false, false);
          sendStaticToSelection(rgb.r, rgb.g, rgb.b, true);
        }
        hexInput.blur();
      }
    });
    hexInput.addEventListener("blur", () => {
      const rgb = hexToRgb(hexInput.value);
      if (rgb) {
        hexInput.value = rgbToHex(rgb.r, rgb.g, rgb.b);
        hexInput.classList.remove("is-invalid");
      } else {
        hexInput.value = rgbToHex(ui.currentRgb.r, ui.currentRgb.g, ui.currentRgb.b);
        hexInput.classList.remove("is-invalid");
      }
    });

    pickerRow.appendChild(colorInput);
    pickerRow.appendChild(hexWrap);
    staticBox.appendChild(pickerRow);

    // RGB Sliders
    const slidersWrap = elCreate("div", "rgb-sliders");
    const channels = [
      { key: "r", label: "R", cls: "slider-r" },
      { key: "g", label: "G", cls: "slider-g" },
      { key: "b", label: "B", cls: "slider-b" },
    ];
    channels.forEach((ch) => {
      const row = elCreate("div", "rgb-slider-row " + ch.cls);
      const lbl = elCreate("span", "rgb-channel", ch.label);
      const slider = document.createElement("input");
      slider.type = "range";
      slider.min = "0";
      slider.max = "255";
      slider.step = "1";
      slider.value = String(ui.currentRgb[ch.key]);
      slider.className = "rgb-range";
      slider.setAttribute("aria-label", t("lights.static.channelAria", { ch: ch.label }));
      syncSliderFill(slider);

      const val = elCreate("span", "rgb-value", String(ui.currentRgb[ch.key]));

      const applyFromSliders = (immediate) => {
        const r = Number(ui.els.sliderR.value);
        const g = Number(ui.els.sliderG.value);
        const b = Number(ui.els.sliderB.value);
        ui.lastLocalColorAt = Date.now();
        setActiveModeUI("static");
        setLocalRgbControls(r, g, b, false, false, true);
        sendStaticToSelection(r, g, b, immediate);
      };

      slider.addEventListener("pointerdown", () => {
        ui.isDraggingRgb = true;
      });
      slider.addEventListener("pointerup", () => {
        ui.isDraggingRgb = false;
      });
      slider.addEventListener("pointercancel", () => {
        ui.isDraggingRgb = false;
      });
      slider.addEventListener("blur", () => {
        ui.isDraggingRgb = false;
      });
      slider.addEventListener("input", () => {
        applyFromSliders(false);
      });
      slider.addEventListener("change", () => {
        ui.isDraggingRgb = false;
        applyFromSliders(true);
      });

      if (ch.key === "r") {
        ui.els.sliderR = slider;
        ui.els.valR = val;
      } else if (ch.key === "g") {
        ui.els.sliderG = slider;
        ui.els.valG = val;
      } else {
        ui.els.sliderB = slider;
        ui.els.valB = val;
      }

      row.appendChild(lbl);
      row.appendChild(slider);
      row.appendChild(val);
      slidersWrap.appendChild(row);
    });
    staticBox.appendChild(slidersWrap);

    // 8 Curated Presets
    const presetsWrap = elCreate("div", "color-presets");
    ui.els.presetButtons = [];
    PRESETS.forEach((p) => {
      const label = t(p.key);
      const btn = elCreate("button", "preset-swatch");
      btn.type = "button";
      btn.dataset.hex = p.hex.toUpperCase();
      btn.dataset.i18nKey = p.key;
      btn.title = label + " (" + p.hex + ")";
      btn.setAttribute("aria-label", label);

      const dot = elCreate("span", "preset-dot");
      dot.style.backgroundColor = p.hex;
      const name = elCreate("span", "preset-name", label);
      btn.appendChild(dot);
      btn.appendChild(name);
      btn._nameEl = name;

      btn.addEventListener("click", () => {
        const rgb = hexToRgb(p.hex);
        if (!rgb) return;
        ui.lastLocalColorAt = Date.now();
        setActiveModeUI("static");
        setLocalRgbControls(rgb.r, rgb.g, rgb.b);
        sendStaticToSelection(rgb.r, rgb.g, rgb.b, true);
      });

      ui.els.presetButtons.push(btn);
      presetsWrap.appendChild(btn);
    });
    staticBox.appendChild(presetsWrap);
    body.appendChild(staticBox);

    // --- 2. Color Wave (rainbow) panel ---
    const waveBox = elCreate("div", "effect-panel is-hidden");
    ui.els.panels.rainbow = waveBox;

    const waveTitle = elCreate("div", "inspector-section-title");
    waveTitle.appendChild(elCreate("span", "spectral-dot"));
    const waveTitleText = elCreate("span", "", t("lights.rainbow.title"));
    waveTitle.appendChild(waveTitleText);
    ui.els.waveTitleText = waveTitleText;
    waveBox.appendChild(waveTitle);

    const waveDesc = elCreate("p", "rainbow-desc", t("lights.rainbow.desc"));
    ui.els.waveDesc = waveDesc;
    waveBox.appendChild(waveDesc);

    const waveGrid = elCreate("div", "effect-grid");

    // Direction select
    const waveDirField = elCreate("div", "effect-field");
    const waveDirLabel = elCreate("label", "effect-field-label", t("lights.wave.direction"));
    const waveDirSelect = document.createElement("select");
    waveDirSelect.className = "effect-select";
    populateSelectOptions(
      waveDirSelect,
      WAVE_DIRECTIONS.map((d) => ({ value: d, key: "lights.wave.dir." + d }))
    );
    waveDirSelect.value = ep.direction;
    waveDirSelect.addEventListener("change", () => {
      sendEffectParams({ direction: waveDirSelect.value }, true);
      syncEffectPreviewVars();
    });
    waveDirField.appendChild(waveDirLabel);
    waveDirField.appendChild(waveDirSelect);
    ui.els.waveDirLabel = waveDirLabel;
    ui.els.waveDirSelect = waveDirSelect;
    waveGrid.appendChild(waveDirField);

    // Wave width slider
    const waveWidthCtrl = buildParamSliderField({
      paramKey: "waveWidth",
      labelKey: "lights.wave.width",
      ariaKey: "lights.wave.widthAria",
      min: 0.25,
      max: 4.0,
      step: 0.05,
      value: ep.waveWidth,
      format: (v) => Number(v).toFixed(2) + "×",
      parse: (v) => Math.round(v * 100) / 100,
    });
    ui.els.waveWidthLabel = waveWidthCtrl.label;
    ui.els.waveWidthSlider = waveWidthCtrl.slider;
    ui.els.waveWidthBadge = waveWidthCtrl.badge;
    waveGrid.appendChild(waveWidthCtrl.field);

    // Global speed slider
    const waveSpeedCtrl = buildSpeedField("lights.rainbow.speedAria");
    ui.els.waveSpeedLabel = waveSpeedCtrl.label;
    ui.els.waveSpeedSlider = waveSpeedCtrl.slider;
    ui.els.waveSpeedBadge = waveSpeedCtrl.badge;
    waveGrid.appendChild(waveSpeedCtrl.field);

    waveBox.appendChild(waveGrid);
    const waveActions = buildEffectActions("rainbow");
    ui.els.waveApplySelLabel = waveActions.selLabel;
    ui.els.waveApplyAllLabel = waveActions.allLabel;
    waveBox.appendChild(waveActions.row);
    body.appendChild(waveBox);

    // --- 3. Rainbow Full panel ---
    const fullBox = elCreate("div", "effect-panel is-hidden");
    ui.els.panels.rainbowFull = fullBox;

    const fullTitle = elCreate("div", "inspector-section-title");
    fullTitle.appendChild(elCreate("span", "spectral-dot"));
    const fullTitleText = elCreate("span", "", t("lights.rainbowFull.title"));
    fullTitle.appendChild(fullTitleText);
    ui.els.fullTitleText = fullTitleText;
    fullBox.appendChild(fullTitle);

    const fullDesc = elCreate("p", "rainbow-desc", t("lights.rainbowFull.desc"));
    ui.els.fullDesc = fullDesc;
    fullBox.appendChild(fullDesc);

    const fullSpeedCtrl = buildSpeedField("lights.rainbow.speedAria");
    ui.els.fullSpeedLabel = fullSpeedCtrl.label;
    ui.els.fullSpeedSlider = fullSpeedCtrl.slider;
    ui.els.fullSpeedBadge = fullSpeedCtrl.badge;
    fullBox.appendChild(fullSpeedCtrl.field);

    const fullActions = buildEffectActions("rainbowFull");
    ui.els.fullApplySelLabel = fullActions.selLabel;
    ui.els.fullApplyAllLabel = fullActions.allLabel;
    fullBox.appendChild(fullActions.row);
    body.appendChild(fullBox);

    // --- 4. Starlight panel ---
    const starBox = elCreate("div", "effect-panel is-hidden");
    ui.els.panels.starlight = starBox;

    const starTitle = elCreate("div", "inspector-section-title");
    starTitle.appendChild(elCreate("span", "spectral-dot"));
    const starTitleText = elCreate("span", "", t("lights.starlight.title"));
    starTitle.appendChild(starTitleText);
    ui.els.starTitleText = starTitleText;
    starBox.appendChild(starTitle);

    const starDesc = elCreate("p", "rainbow-desc", t("lights.starlight.desc"));
    ui.els.starDesc = starDesc;
    starBox.appendChild(starDesc);

    const starGrid = elCreate("div", "effect-grid");

    // Background mode + conditional color
    const bgField = elCreate("div", "effect-field");
    const bgLabel = elCreate("label", "effect-field-label", t("lights.starlight.bgMode"));
    const bgRow = elCreate("div", "effect-field-row");
    const bgSelect = document.createElement("select");
    bgSelect.className = "effect-select";
    populateSelectOptions(
      bgSelect,
      STARLIGHT_LAYER_MODES.map((m) => ({ value: m, key: "lights.starlight.layerMode." + m }))
    );
    bgSelect.value = ep.starlightBgMode;
    const bgColorInput = buildInlineColorInput(
      "starlightBgColor",
      ep.starlightBgColor,
      "lights.starlight.bgColorAria"
    );
    bgColorInput.classList.toggle("is-hidden", ep.starlightBgMode !== "static");
    bgSelect.addEventListener("change", () => {
      const next = bgSelect.value;
      bgColorInput.classList.toggle("is-hidden", next !== "static");
      sendEffectParams({ starlightBgMode: next }, true);
      syncEffectPreviewVars();
    });
    bgRow.appendChild(bgSelect);
    bgRow.appendChild(bgColorInput);
    bgField.appendChild(bgLabel);
    bgField.appendChild(bgRow);
    ui.els.starBgModeLabel = bgLabel;
    ui.els.starBgModeSelect = bgSelect;
    ui.els.starBgColorInput = bgColorInput;
    starGrid.appendChild(bgField);

    // Star mode + conditional color
    const stField = elCreate("div", "effect-field");
    const stLabel = elCreate("label", "effect-field-label", t("lights.starlight.starMode"));
    const stRow = elCreate("div", "effect-field-row");
    const stSelect = document.createElement("select");
    stSelect.className = "effect-select";
    populateSelectOptions(
      stSelect,
      STARLIGHT_LAYER_MODES.map((m) => ({ value: m, key: "lights.starlight.layerMode." + m }))
    );
    stSelect.value = ep.starlightStarMode;
    const stColorInput = buildInlineColorInput(
      "starlightStarColor",
      ep.starlightStarColor,
      "lights.starlight.starColorAria"
    );
    stColorInput.classList.toggle("is-hidden", ep.starlightStarMode !== "static");
    stSelect.addEventListener("change", () => {
      const next = stSelect.value;
      stColorInput.classList.toggle("is-hidden", next !== "static");
      sendEffectParams({ starlightStarMode: next }, true);
      syncEffectPreviewVars();
    });
    stRow.appendChild(stSelect);
    stRow.appendChild(stColorInput);
    stField.appendChild(stLabel);
    stField.appendChild(stRow);
    ui.els.starStarModeLabel = stLabel;
    ui.els.starStarModeSelect = stSelect;
    ui.els.starStarColorInput = stColorInput;
    starGrid.appendChild(stField);

    // Random keys count slider
    const starCountCtrl = buildParamSliderField({
      paramKey: "starlightCount",
      labelKey: "lights.starlight.count",
      ariaKey: "lights.starlight.countAria",
      min: 1,
      max: 60,
      step: 1,
      value: ep.starlightCount,
      format: (v) => String(Math.round(v)),
      parse: (v) => Math.round(v),
    });
    ui.els.starCountLabel = starCountCtrl.label;
    ui.els.starCountSlider = starCountCtrl.slider;
    ui.els.starCountBadge = starCountCtrl.badge;
    starGrid.appendChild(starCountCtrl.field);

    // Starlight fade duration slider
    const starFadeCtrl = buildParamSliderField({
      paramKey: "starlightFadeMs",
      labelKey: "lights.starlight.fade",
      ariaKey: "lights.starlight.fadeAria",
      min: 200,
      max: 5000,
      step: 50,
      value: ep.starlightFadeMs,
      format: (v) => Math.round(v) + " ms",
      parse: (v) => Math.round(v),
    });
    ui.els.starFadeLabel = starFadeCtrl.label;
    ui.els.starFadeSlider = starFadeCtrl.slider;
    ui.els.starFadeBadge = starFadeCtrl.badge;
    starGrid.appendChild(starFadeCtrl.field);

    starBox.appendChild(starGrid);
    const starActions = buildEffectActions("starlight");
    ui.els.starApplySelLabel = starActions.selLabel;
    ui.els.starApplyAllLabel = starActions.allLabel;
    starBox.appendChild(starActions.row);
    body.appendChild(starBox);

    // --- 5. Reactive Ripple panel ---
    const rippleBox = elCreate("div", "effect-panel is-hidden");
    ui.els.panels.reactiveRipple = rippleBox;

    const rippleTitle = elCreate("div", "inspector-section-title");
    rippleTitle.appendChild(elCreate("span", "spectral-dot"));
    const rippleTitleText = elCreate("span", "", t("lights.ripple.title"));
    rippleTitle.appendChild(rippleTitleText);
    ui.els.rippleTitleText = rippleTitleText;
    rippleBox.appendChild(rippleTitle);

    const rippleDesc = elCreate("p", "rainbow-desc", t("lights.ripple.desc"));
    ui.els.rippleDesc = rippleDesc;
    rippleBox.appendChild(rippleDesc);

    const rippleGrid = elCreate("div", "effect-grid");

    // Ripple color mode + conditional color
    const rpField = elCreate("div", "effect-field");
    const rpLabel = elCreate("label", "effect-field-label", t("lights.ripple.colorMode"));
    const rpRow = elCreate("div", "effect-field-row");
    const rpSelect = document.createElement("select");
    rpSelect.className = "effect-select";
    populateSelectOptions(
      rpSelect,
      RIPPLE_COLOR_MODES.map((m) => ({ value: m, key: "lights.ripple.colorMode." + m }))
    );
    rpSelect.value = ep.rippleColorMode;
    const rpColorInput = buildInlineColorInput(
      "rippleColor",
      ep.rippleColor,
      "lights.ripple.colorAria"
    );
    rpColorInput.classList.toggle("is-hidden", ep.rippleColorMode !== "static");
    rpSelect.addEventListener("change", () => {
      const next = rpSelect.value;
      rpColorInput.classList.toggle("is-hidden", next !== "static");
      sendEffectParams({ rippleColorMode: next }, true);
      syncEffectPreviewVars();
    });
    rpRow.appendChild(rpSelect);
    rpRow.appendChild(rpColorInput);
    rpField.appendChild(rpLabel);
    rpField.appendChild(rpRow);
    ui.els.rippleColorModeLabel = rpLabel;
    ui.els.rippleColorModeSelect = rpSelect;
    ui.els.rippleColorInput = rpColorInput;
    rippleGrid.appendChild(rpField);

    // Ripple fade duration slider
    const rippleFadeCtrl = buildParamSliderField({
      paramKey: "rippleFadeMs",
      labelKey: "lights.ripple.fade",
      ariaKey: "lights.ripple.fadeAria",
      min: 200,
      max: 4000,
      step: 50,
      value: ep.rippleFadeMs,
      format: (v) => Math.round(v) + " ms",
      parse: (v) => Math.round(v),
    });
    ui.els.rippleFadeLabel = rippleFadeCtrl.label;
    ui.els.rippleFadeSlider = rippleFadeCtrl.slider;
    ui.els.rippleFadeBadge = rippleFadeCtrl.badge;
    rippleGrid.appendChild(rippleFadeCtrl.field);

    // Ripple wave speed slider
    const rippleSpeedCtrl = buildParamSliderField({
      paramKey: "rippleSpeed",
      labelKey: "lights.ripple.speed",
      ariaKey: "lights.ripple.speedAria",
      min: 3.0,
      max: 40.0,
      step: 0.5,
      value: ep.rippleSpeed,
      format: (v) => Number(v).toFixed(1) + " u/s",
      parse: (v) => Math.round(v * 2) / 2,
    });
    ui.els.rippleSpeedLabel = rippleSpeedCtrl.label;
    ui.els.rippleSpeedSlider = rippleSpeedCtrl.slider;
    ui.els.rippleSpeedBadge = rippleSpeedCtrl.badge;
    rippleGrid.appendChild(rippleSpeedCtrl.field);

    rippleBox.appendChild(rippleGrid);
    const rippleActions = buildEffectActions("reactiveRipple");
    ui.els.rippleApplySelLabel = rippleActions.selLabel;
    ui.els.rippleApplyAllLabel = rippleActions.allLabel;
    rippleBox.appendChild(rippleActions.row);
    body.appendChild(rippleBox);

    panel.appendChild(body);
    setActiveModeUI(ui.activeMode);
    return panel;
  }

  function applyLightsTranslations() {
    if (!ui.built) return;
    if (ui.els.btnKeys) ui.els.btnKeys.textContent = t("lights.btn.allKeys");
    if (ui.els.btnBar) ui.els.btnBar.textContent = t("lights.btn.lightBar");
    if (ui.els.btnAll) ui.els.btnAll.textContent = t("lights.btn.selectAll");
    if (ui.els.btnNone) ui.els.btnNone.textContent = t("lights.btn.deselect");
    if (ui.els.toolbarHint) ui.els.toolbarHint.textContent = t("lights.toolbar.hint");
    if (ui.els.btnRainbowAll) ui.els.btnRainbowAll.title = t("lights.btn.allRainbowTitle");
    if (ui.els.btnRainbowAllLabel) ui.els.btnRainbowAllLabel.textContent = t("lights.btn.allRainbow");
    if (ui.els.lightBarHeaderLabel) {
      ui.els.lightBarHeaderLabel.textContent = t("lights.bar.header", { count: ui.zoneCount });
    }
    EFFECT_MODES.forEach((mType) => {
      if (ui.els.modeLabels[mType]) {
        ui.els.modeLabels[mType].textContent = modeLabel(mType);
      }
    });
    // Static
    if (ui.els.staticTitleText) ui.els.staticTitleText.textContent = t("lights.static.title");
    if (ui.els.colorInput) ui.els.colorInput.setAttribute("aria-label", t("lights.static.pickerAria"));
    if (ui.els.hexLabelText) ui.els.hexLabelText.nodeValue = t("lights.static.hex");
    if (ui.els.sliderR) ui.els.sliderR.setAttribute("aria-label", t("lights.static.channelAria", { ch: "R" }));
    if (ui.els.sliderG) ui.els.sliderG.setAttribute("aria-label", t("lights.static.channelAria", { ch: "G" }));
    if (ui.els.sliderB) ui.els.sliderB.setAttribute("aria-label", t("lights.static.channelAria", { ch: "B" }));
    ui.els.presetButtons.forEach((btn) => {
      const key = btn.dataset.i18nKey;
      if (!key) return;
      const label = t(key);
      btn.title = label + " (" + btn.dataset.hex + ")";
      btn.setAttribute("aria-label", label);
      if (btn._nameEl) btn._nameEl.textContent = label;
    });
    // Color Wave
    if (ui.els.waveTitleText) ui.els.waveTitleText.textContent = t("lights.rainbow.title");
    if (ui.els.waveDesc) ui.els.waveDesc.textContent = t("lights.rainbow.desc");
    if (ui.els.waveDirLabel) ui.els.waveDirLabel.textContent = t("lights.wave.direction");
    updateSelectOptionTranslations(ui.els.waveDirSelect);
    if (ui.els.waveWidthLabel) ui.els.waveWidthLabel.textContent = t("lights.wave.width");
    if (ui.els.waveWidthSlider) ui.els.waveWidthSlider.setAttribute("aria-label", t("lights.wave.widthAria"));
    if (ui.els.waveSpeedLabel) ui.els.waveSpeedLabel.textContent = t("lights.rainbow.speed");
    if (ui.els.waveSpeedSlider) ui.els.waveSpeedSlider.setAttribute("aria-label", t("lights.rainbow.speedAria"));
    if (ui.els.waveApplySelLabel) ui.els.waveApplySelLabel.textContent = t("lights.effect.applySelection");
    if (ui.els.waveApplyAllLabel) ui.els.waveApplyAllLabel.textContent = t("lights.effect.applyAll");
    // Rainbow Full
    if (ui.els.fullTitleText) ui.els.fullTitleText.textContent = t("lights.rainbowFull.title");
    if (ui.els.fullDesc) ui.els.fullDesc.textContent = t("lights.rainbowFull.desc");
    if (ui.els.fullSpeedLabel) ui.els.fullSpeedLabel.textContent = t("lights.rainbow.speed");
    if (ui.els.fullSpeedSlider) ui.els.fullSpeedSlider.setAttribute("aria-label", t("lights.rainbow.speedAria"));
    if (ui.els.fullApplySelLabel) ui.els.fullApplySelLabel.textContent = t("lights.effect.applySelection");
    if (ui.els.fullApplyAllLabel) ui.els.fullApplyAllLabel.textContent = t("lights.effect.applyAll");
    // Starlight
    if (ui.els.starTitleText) ui.els.starTitleText.textContent = t("lights.starlight.title");
    if (ui.els.starDesc) ui.els.starDesc.textContent = t("lights.starlight.desc");
    if (ui.els.starBgModeLabel) ui.els.starBgModeLabel.textContent = t("lights.starlight.bgMode");
    updateSelectOptionTranslations(ui.els.starBgModeSelect);
    if (ui.els.starBgColorInput) ui.els.starBgColorInput.setAttribute("aria-label", t("lights.starlight.bgColorAria"));
    if (ui.els.starStarModeLabel) ui.els.starStarModeLabel.textContent = t("lights.starlight.starMode");
    updateSelectOptionTranslations(ui.els.starStarModeSelect);
    if (ui.els.starStarColorInput) ui.els.starStarColorInput.setAttribute("aria-label", t("lights.starlight.starColorAria"));
    if (ui.els.starCountLabel) ui.els.starCountLabel.textContent = t("lights.starlight.count");
    if (ui.els.starCountSlider) ui.els.starCountSlider.setAttribute("aria-label", t("lights.starlight.countAria"));
    if (ui.els.starFadeLabel) ui.els.starFadeLabel.textContent = t("lights.starlight.fade");
    if (ui.els.starFadeSlider) ui.els.starFadeSlider.setAttribute("aria-label", t("lights.starlight.fadeAria"));
    if (ui.els.starApplySelLabel) ui.els.starApplySelLabel.textContent = t("lights.effect.applySelection");
    if (ui.els.starApplyAllLabel) ui.els.starApplyAllLabel.textContent = t("lights.effect.applyAll");
    // Reactive Ripple
    if (ui.els.rippleTitleText) ui.els.rippleTitleText.textContent = t("lights.ripple.title");
    if (ui.els.rippleDesc) ui.els.rippleDesc.textContent = t("lights.ripple.desc");
    if (ui.els.rippleColorModeLabel) ui.els.rippleColorModeLabel.textContent = t("lights.ripple.colorMode");
    updateSelectOptionTranslations(ui.els.rippleColorModeSelect);
    if (ui.els.rippleColorInput) ui.els.rippleColorInput.setAttribute("aria-label", t("lights.ripple.colorAria"));
    if (ui.els.rippleFadeLabel) ui.els.rippleFadeLabel.textContent = t("lights.ripple.fade");
    if (ui.els.rippleFadeSlider) ui.els.rippleFadeSlider.setAttribute("aria-label", t("lights.ripple.fadeAria"));
    if (ui.els.rippleSpeedLabel) ui.els.rippleSpeedLabel.textContent = t("lights.ripple.speed");
    if (ui.els.rippleSpeedSlider) ui.els.rippleSpeedSlider.setAttribute("aria-label", t("lights.ripple.speedAria"));
    if (ui.els.rippleApplySelLabel) ui.els.rippleApplySelLabel.textContent = t("lights.effect.applySelection");
    if (ui.els.rippleApplyAllLabel) ui.els.rippleApplyAllLabel.textContent = t("lights.effect.applyAll");

    updateSelectionPill();
    if (ui.hoveredTarget) {
      updateTooltipContent(ui.hoveredTarget);
    }
  }

  function buildSkeleton(container, layout) {
    container.innerHTML = "";
    bindGlobalEscape();

    const view = elCreate("div", "lights-view");
    view.appendChild(buildToolbar());
    view.appendChild(buildKeyboardShell(layout));
    view.appendChild(buildInspectorPanel());
    container.appendChild(view);

    ui.root = view;
    ui.layout = layout;
    ui.built = true;
    ui.layoutSig =
      layout.gridWidth +
      "x" +
      layout.gridHeight +
      ":" +
      (layout.keys ? layout.keys.length : 0) +
      ":" +
      (layout.lightBar ? layout.lightBar.length : 0);

    setLocalRgbControls(ui.currentRgb.r, ui.currentRgb.g, ui.currentRgb.b);
    updateSelectionPill();

    if (!ui.i18nBound && window.G316X_I18N && typeof window.G316X_I18N.onChange === "function") {
      ui.i18nBound = true;
      window.G316X_I18N.onChange(applyLightsTranslations);
    }
  }

  function patchState(state) {
    ui.lastState = state;
    if (!state) return;

    const keyModes = Array.isArray(state.keyModes) ? state.keyModes : [];
    const keyColors = Array.isArray(state.keyColors) ? state.keyColors : [];
    const barModes = Array.isArray(state.barModes) ? state.barModes : [];
    const barColors = Array.isArray(state.barColors) ? state.barColors : [];

    // Patch all keys in-place
    ui.keyEls.forEach((entry, index) => {
      const m = keyModes[index];
      const c = keyColors[index] || [0, 0, 0];
      const isDyn = isDynamicMode(m);
      patchTargetVisual(entry, c, isDyn, true);
    });

    // Patch all light bar zones in-place
    ui.barEls.forEach((entry, index) => {
      const m = barModes[index];
      const c = barColors[index] || [0, 0, 0];
      const isDyn = isDynamicMode(m);
      patchTargetVisual(entry, c, isDyn, false);
    });

    // Patch rainbow speed readout/sliders if not actively dragging
    if (
      typeof state.rainbowSpeed === "number" &&
      Number.isFinite(state.rainbowSpeed) &&
      !ui.isDraggingSpeed &&
      Date.now() - ui.lastLocalSpeedAt > 350
    ) {
      syncSpeedControls(state.rainbowSpeed);
    }

    // Patch effect params if not actively interacting
    if (
      state.effectParams &&
      typeof state.effectParams === "object" &&
      !ui.isDraggingParams &&
      !ui.colorPickerFocused &&
      Date.now() - ui.lastLocalParamsAt > 450
    ) {
      syncEffectParamControls(state.effectParams);
    }

    // Keep tooltip fresh during rainbow animation
    if (ui.hoveredTarget) {
      updateTooltipContent(ui.hoveredTarget);
    }

    // Sync inspector softly when user isn't dragging/editing
    syncInspectorFromSelection();
  }

  G.renderLights = function (state, layout) {
    const container = document.getElementById("tab-lights");
    if (!container) return;

    const effectiveLayout = layout || ui.layout;
    if (!effectiveLayout) return;

    const nextSig =
      effectiveLayout.gridWidth +
      "x" +
      effectiveLayout.gridHeight +
      ":" +
      (effectiveLayout.keys ? effectiveLayout.keys.length : 0) +
      ":" +
      (effectiveLayout.lightBar ? effectiveLayout.lightBar.length : 0);

    if (!ui.built || !container.contains(ui.root) || ui.layoutSig !== nextSig) {
      buildSkeleton(container, effectiveLayout);
      applySelectionClasses();
    }

    patchState(state);
  };
})();
