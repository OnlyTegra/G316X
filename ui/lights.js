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
    activeMode: "static", // "static" | "rainbow"

    // Interaction guards so 50ms pushes don't fight the user
    isDraggingColor: false,
    isDraggingRgb: false,
    isDraggingSpeed: false,
    colorPickerFocused: false,
    lastLocalColorAt: 0,
    lastLocalSpeedAt: 0,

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
      btnModeStatic: null,
      btnModeRainbow: null,
      btnModeRainbowLabel: null,
      staticTitleText: null,
      rainbowTitleText: null,
      rainbowDesc: null,
      btnApplyRainbowLabel: null,
      speedLabel: null,
      staticControls: null,
      rainbowControls: null,
      colorInput: null,
      hexInput: null,
      hexLabelText: null,
      sliderR: null,
      sliderG: null,
      sliderB: null,
      valR: null,
      valG: null,
      valB: null,
      speedSlider: null,
      speedBadge: null,
      presetButtons: [],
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

  function sendRainbowToSelection() {
    cancelPendingColorSend();
    const targets = getSelectedTargets();
    if (targets.length === 0) {
      flashSelectionHint();
      return false;
    }
    sendIpc({
      type: "setModes",
      targets,
      mode: { type: "rainbow" },
    });
    return true;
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
  }

  function setActiveModeUI(mode) {
    ui.activeMode = mode === "rainbow" ? "rainbow" : "static";
    if (ui.els.btnModeStatic) {
      ui.els.btnModeStatic.classList.toggle("active", ui.activeMode === "static");
      ui.els.btnModeStatic.setAttribute("aria-pressed", String(ui.activeMode === "static"));
    }
    if (ui.els.btnModeRainbow) {
      ui.els.btnModeRainbow.classList.toggle("active", ui.activeMode === "rainbow");
      ui.els.btnModeRainbow.setAttribute("aria-pressed", String(ui.activeMode === "rainbow"));
    }
    if (ui.els.staticControls) {
      ui.els.staticControls.classList.toggle("is-dimmed", ui.activeMode !== "static");
    }
    if (ui.els.rainbowControls) {
      ui.els.rainbowControls.classList.toggle("is-active", ui.activeMode === "rainbow");
    }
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
    let rainbowCount = 0;
    let firstStaticRgb = null;

    ui.selected.forEach((k) => {
      const t = parseTargetKey(k);
      const m = getModeForTarget(state, t.kind, t.index);
      if (m && m.type === "rainbow") {
        rainbowCount++;
      } else if (m && m.type === "static") {
        staticCount++;
        if (!firstStaticRgb) {
          firstStaticRgb = [clampByte(m.r), clampByte(m.g), clampByte(m.b)];
        }
      }
    });

    if (!busyColor) {
      if (rainbowCount > 0 && staticCount === 0) {
        setActiveModeUI("rainbow");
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

    let modeText = "Static #000000";
    let isRb = false;
    let swatchHex = rgbToHex(liveColor[0], liveColor[1], liveColor[2]);

    if (mode && mode.type === "rainbow") {
      modeText = "Rainbow · " + swatchHex;
      isRb = true;
    } else if (mode && mode.type === "static") {
      swatchHex = rgbToHex(mode.r, mode.g, mode.b);
      modeText = "Static " + swatchHex;
    } else {
      modeText = "Static " + swatchHex;
    }

    ui.els.tooltipName.textContent =
      meta.name ||
      (kind === "key"
        ? t("lights.tooltip.keyFallback", { index: index })
        : t("lights.tooltip.zoneFallback", { index: index + 1 }));
    ui.els.tooltipId.textContent = formatHwId(meta.id);
    ui.els.tooltipModeText.textContent = modeText;

    if (ui.els.tooltipSwatch) {
      ui.els.tooltipSwatch.classList.toggle("rainbow-bg", isRb);
      ui.els.tooltipSwatch.style.backgroundColor = isRb ? "" : swatchHex;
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
      sendIpc({ type: "setAllRainbow" });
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

  function buildInspectorPanel() {
    const panel = elCreate("div", "inspector-panel");

    // Top row: hint + mode toggles
    const top = elCreate("div", "inspector-header");
    const hint = elCreate("div", "inspector-hint is-empty", t("lights.inspector.empty"));
    ui.els.inspectorHint = hint;

    const modeGroup = elCreate("div", "mode-toggle-group");
    const btnStatic = elCreate("button", "mode-toggle-btn active", t("lights.mode.static"));
    btnStatic.type = "button";
    btnStatic.setAttribute("aria-pressed", "true");
    btnStatic.addEventListener("click", () => {
      setActiveModeUI("static");
      ui.lastLocalColorAt = Date.now();
      sendStaticToSelection(ui.currentRgb.r, ui.currentRgb.g, ui.currentRgb.b, true);
    });

    const btnRainbow = elCreate("button", "mode-toggle-btn");
    btnRainbow.type = "button";
    btnRainbow.setAttribute("aria-pressed", "false");
    btnRainbow.appendChild(elCreate("span", "spectral-dot"));
    const btnModeRainbowLabel = elCreate("span", "", t("lights.mode.rainbow"));
    btnRainbow.appendChild(btnModeRainbowLabel);
    btnRainbow.addEventListener("click", () => {
      setActiveModeUI("rainbow");
      ui.lastLocalColorAt = Date.now();
      sendRainbowToSelection();
    });

    ui.els.btnModeStatic = btnStatic;
    ui.els.btnModeRainbow = btnRainbow;
    ui.els.btnModeRainbowLabel = btnModeRainbowLabel;
    modeGroup.appendChild(btnStatic);
    modeGroup.appendChild(btnRainbow);

    top.appendChild(hint);
    top.appendChild(modeGroup);
    panel.appendChild(top);

    // Body grid: Static Controls + Rainbow Controls
    const body = elCreate("div", "inspector-body");

    // --- Static controls ---
    const staticBox = elCreate("div", "static-controls");
    ui.els.staticControls = staticBox;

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

    // --- Rainbow controls ---
    const rainbowBox = elCreate("div", "rainbow-controls");
    ui.els.rainbowControls = rainbowBox;

    const rainbowTitle = elCreate("div", "inspector-section-title");
    rainbowTitle.appendChild(elCreate("span", "spectral-dot"));
    const rainbowTitleText = elCreate("span", "", t("lights.rainbow.title"));
    rainbowTitle.appendChild(rainbowTitleText);
    ui.els.rainbowTitleText = rainbowTitleText;
    rainbowBox.appendChild(rainbowTitle);

    const rainbowDesc = elCreate("p", "rainbow-desc", t("lights.rainbow.desc"));
    ui.els.rainbowDesc = rainbowDesc;
    rainbowBox.appendChild(rainbowDesc);

    const btnApplyRainbow = elCreate("button", "btn btn-apply-rainbow");
    btnApplyRainbow.type = "button";
    btnApplyRainbow.appendChild(elCreate("span", "spectral-dot"));
    const btnApplyRainbowLabel = elCreate("span", "", t("lights.rainbow.apply"));
    btnApplyRainbow.appendChild(btnApplyRainbowLabel);
    ui.els.btnApplyRainbowLabel = btnApplyRainbowLabel;
    btnApplyRainbow.addEventListener("click", () => {
      setActiveModeUI("rainbow");
      ui.lastLocalColorAt = Date.now();
      sendRainbowToSelection();
    });
    rainbowBox.appendChild(btnApplyRainbow);

    const speedWrap = elCreate("div", "speed-control");
    const speedHead = elCreate("div", "speed-header");
    const speedLbl = elCreate("span", "speed-label", t("lights.rainbow.speed"));
    ui.els.speedLabel = speedLbl;
    const speedBadge = elCreate("span", "speed-badge", "60 °/s");
    ui.els.speedBadge = speedBadge;
    speedHead.appendChild(speedLbl);
    speedHead.appendChild(speedBadge);

    const speedSlider = document.createElement("input");
    speedSlider.type = "range";
    speedSlider.min = "5";
    speedSlider.max = "360";
    speedSlider.step = "1";
    speedSlider.value = "60";
    speedSlider.className = "speed-range";
    speedSlider.setAttribute("aria-label", t("lights.rainbow.speedAria"));
    syncSliderFill(speedSlider);
    ui.els.speedSlider = speedSlider;

    speedSlider.addEventListener("pointerdown", () => {
      ui.isDraggingSpeed = true;
    });
    speedSlider.addEventListener("pointerup", () => {
      ui.isDraggingSpeed = false;
    });
    speedSlider.addEventListener("pointercancel", () => {
      ui.isDraggingSpeed = false;
    });
    speedSlider.addEventListener("blur", () => {
      ui.isDraggingSpeed = false;
    });
    speedSlider.addEventListener("input", () => {
      const val = Number(speedSlider.value);
      ui.lastLocalSpeedAt = Date.now();
      speedBadge.textContent = Math.round(val) + " °/s";
      syncSliderFill(speedSlider);
      sendRainbowSpeed(val, false);
    });
    speedSlider.addEventListener("change", () => {
      ui.isDraggingSpeed = false;
      const val = Number(speedSlider.value);
      ui.lastLocalSpeedAt = Date.now();
      speedBadge.textContent = Math.round(val) + " °/s";
      syncSliderFill(speedSlider);
      sendRainbowSpeed(val, true);
    });

    const speedBounds = elCreate("div", "range-bounds");
    speedBounds.appendChild(elCreate("span", "", "5 °/s"));
    speedBounds.appendChild(elCreate("span", "", "360 °/s"));

    speedWrap.appendChild(speedHead);
    speedWrap.appendChild(speedSlider);
    speedWrap.appendChild(speedBounds);
    rainbowBox.appendChild(speedWrap);

    body.appendChild(staticBox);
    body.appendChild(rainbowBox);
    panel.appendChild(body);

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
    if (ui.els.btnModeStatic) ui.els.btnModeStatic.textContent = t("lights.mode.static");
    if (ui.els.btnModeRainbowLabel) ui.els.btnModeRainbowLabel.textContent = t("lights.mode.rainbow");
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
    if (ui.els.rainbowTitleText) ui.els.rainbowTitleText.textContent = t("lights.rainbow.title");
    if (ui.els.rainbowDesc) ui.els.rainbowDesc.textContent = t("lights.rainbow.desc");
    if (ui.els.btnApplyRainbowLabel) ui.els.btnApplyRainbowLabel.textContent = t("lights.rainbow.apply");
    if (ui.els.speedLabel) ui.els.speedLabel.textContent = t("lights.rainbow.speed");
    if (ui.els.speedSlider) ui.els.speedSlider.setAttribute("aria-label", t("lights.rainbow.speedAria"));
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
      const isRainbow = Boolean(m && m.type === "rainbow");
      patchTargetVisual(entry, c, isRainbow, true);
    });

    // Patch all light bar zones in-place
    ui.barEls.forEach((entry, index) => {
      const m = barModes[index];
      const c = barColors[index] || [0, 0, 0];
      const isRainbow = Boolean(m && m.type === "rainbow");
      patchTargetVisual(entry, c, isRainbow, false);
    });

    // Patch rainbow speed readout/slider if not actively dragging
    if (
      typeof state.rainbowSpeed === "number" &&
      Number.isFinite(state.rainbowSpeed) &&
      !ui.isDraggingSpeed &&
      Date.now() - ui.lastLocalSpeedAt > 350
    ) {
      const rounded = Math.round(Math.max(5, Math.min(360, state.rainbowSpeed)));
      if (ui.els.speedSlider && ui.els.speedSlider.value !== String(rounded)) {
        ui.els.speedSlider.value = String(rounded);
        syncSliderFill(ui.els.speedSlider);
      }
      if (ui.els.speedBadge) {
        ui.els.speedBadge.textContent = rounded + " °/s";
      }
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
